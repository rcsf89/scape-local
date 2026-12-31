//! Native P911 transport. No handles are opened by module initialization or the
//! tests below. Device discovery is deliberately separate from consent to I/O.
//!
//! Protocol observations independently mapped from the public Adjust Pro bundle
//! main.893cac2bcbcde67a.js and cross-checked against the author's hardware
//! findings at https://github.com/losnoco/ajuste/blob/master/FINDINGS.md.
//! These are external observations, not local physical validation.
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};

const VID: u16 = 0x36bc;
const DONGLE: u16 = 0x0001;
const WIRED: u16 = 0x2001;
const REPORT_ID: u8 = 0x02;
const REPORT_LEN: usize = 64; // ID + 63-byte payload, wired and radio descriptor
const DEADLINE: Duration = Duration::from_secs(2);

// An explicit, non-default compile-time feature produces the separate
// experimental hardware candidate. No setting, CLI switch or profile can
// change this gate. Unit tests refuse physical I/O even with the feature.
pub(crate) const LIVE_BUILD_ENABLED: bool = cfg!(all(feature = "live-hardware", not(test)));

fn ensure_live_build() -> Result<(), String> {
    if cfg!(test) || !LIVE_BUILD_ENABLED {
        return Err("A comunicação física está bloqueada nesta compilação de simulação.".into());
    }
    Ok(())
}

#[derive(Clone)]
pub struct Candidate {
    pub label: String,
    /// Opaque Windows interface path. May hold a device identifier; never log.
    pub path: String,
    pub vid: u16,
    pub pid: u16,
}

pub struct LivePermit { _private: () }
impl LivePermit {
    /// UI calls ONLY on deliberate confirmation of a live connection. Not Clone.
    pub fn explicit_confirmation(confirmed: bool) -> Result<Self, String> {
        if !confirmed { return Err("Ligação real não autorizada.".into()); }
        ensure_live_build()?;
        Ok(Self{_private: ()})
    }
}

fn approved_id(v: u16, p: u16) -> bool {
    v == VID && matches!(p, DONGLE | WIRED)
}
fn slot(n: u8) -> bool { (1..=3).contains(&n) }
// Adjust Pro's balancedModalContent (bundle 5329683) explicitly reserves
// Scape physical profile 1 as the locked factory sound. The local editor
// and inert simulation can keep three slots, but never mutate physical 1.
fn writable_eq_slot(n:u8)->bool { matches!(n,2|3) }
fn rate(n: u8) -> bool { matches!(n, 1 | 2 | 4) }
fn finite_f32(bytes: &[u8], low: f32, high: f32) -> bool {
    let n = f32::from_le_bytes(bytes.try_into().expect("fixed four-byte field"));
    n.is_finite() && n >= low && n <= high
}

/// Validate a complete settings write; the only supported filters and flat
/// marker are those the editor can decode. An active block after an inactive
/// one has no corresponding editable band and must not be sent.
fn validate_eq_write(p: &[u8]) -> bool {
    if p.len() != 63 || !slot(p[2] >> 4) || (p[2] & 15) != 7 || p[3] != 1 {
        return false;
    }
    let mut inactive = false;
    for b in p[3..].chunks_exact(12) {
        let freq = u16::from_le_bytes([b[2], b[3]]);
        if b[0] > 1 || b[1] > 2
            || !(20..=22000).contains(&freq)
            || !finite_f32(&b[4..8], -10.0, 10.0)
            || !finite_f32(&b[8..12], 0.5, 10.0)
            || (b[0] == 0 && freq > 20000) {
            return false;
        }
        if b[0] == 0 { inactive = true; }
        else if inactive { return false; }
    }
    // Same 60-byte settings data as readback. This validates the precise
    // 22 kHz flat marker, normal frequency bounds and no mixed flat bands.
    let mut as_read = [0u8; 63];
    as_read.copy_from_slice(p);
    as_read[1] = 0x04;
    crate::eq::parse_settings(&as_read, p[2] >> 4).is_ok()
}

/// Finite coefficients alone do not ensure a stable biquad. The normalized
/// denominator is 1 + a1*z^-1 + a2*z^-2; its second-order Jury inequalities
/// must hold for the actual f32 values which would go over the wire.
fn validate_coeff_write(p: &[u8]) -> bool {
    if p.len() != 25 || !p[5..].chunks_exact(4).all(|b| finite_f32(b, -128.0, 128.0)) {
        return false;
    }
    let a1 = f64::from(f32::from_le_bytes(p[17..21].try_into().unwrap()));
    let a2 = f64::from(f32::from_le_bytes(p[21..25].try_into().unwrap()));
    a2.abs() < 1.0 && 1.0 + a1 + a2 > 0.0 && 1.0 - a1 + a2 > 0.0
}

/// Fail closed for unknown families, unsupported firmware/streaming commands,
/// identity reads not used by the app, and malformed payloads. This is purely
/// in-memory validation; it does not open a device even in a real build.
pub(crate) fn validate_payload(p: &[u8], pid: u16, expect_reply: bool) -> Result<(), String> {
    if !approved_id(VID,pid) {
        return Err("Identidade P911 não permitida.".into());
    }
    if p.len() < 2 || p.len() > REPORT_LEN - 1 {
        return Err("Comprimento de comando inválido.".into());
    }
    let valid = match (p[0], p[1]) {
        // Device state, firmware/edition; serial and Bluetooth identity excluded.
        (0x11, 0x21 | 0x01 | 0x04) => pid == DONGLE && p.len() == 2,
        (0xf1, 0x21 | 0x01 | 0x04 | 0x14) => p.len() == 2,
        // Sidetone ops 0/1 toggle, 2/3 incremental. No repeated relative writes.
        (0xf1, 0x34) => p.len() == 4 && match p[2] {
            0 | 1 => p[3] == p[2],
            2 | 3 => (1..=50).contains(&p[3]),
            _ => false,
        },
        (0xf1, 0x36) => p.len() == 3 && p[2] <= 1,
        // Frame-based RGB only, one hardware effect slot.
        (0xa4, 0x01) => p.len() == 6 && p[2] == 1 && {
            let bytes = usize::from(u16::from_le_bytes([p[4],p[5]]));
            (84..=8192).contains(&bytes) && (bytes-48) % 36 == 0
        },
        (0xa4, 0x02) => p.len() >= 4 && (1..=60).contains(&p[2])
            && p.len() >= 3 + usize::from(p[2])
            && p[3 + usize::from(p[2])..].iter().all(|b| *b == 0),
        (0xa4, 0x03) => p.len() == 2,
        (0xa4, 0x04) => p.len() == 3 && p[2] <= 1,
        (0xa4, 0x05) => p.len() == 5 && p[2] == 1 && u16::from_be_bytes([p[3],p[4]]) <= 8192,
        // PEQ settings. Five points; allow only the exact flat marker at 22 kHz.
        (0xa7, 0x01) => validate_eq_write(p),
        (0xa7, 0x02) => p.len() == 25 && slot(p[2]) && rate(p[3]) && p[4] <= 4
            && validate_coeff_write(p),
        // Live or save; erase and factory reset explicitly outside this transport.
        (0xa7, 0x03) => p.len() >= 10 && slot(p[2]) && matches!(p[3], 1 | 2)
            && p[4..8].iter().all(|b| *b == 0) && usize::from(p[8]) == p.len()-9
            && p[9..].iter().all(|b| b.is_ascii_graphic()),
        (0xa7, 0x04) => p.len() == 4 && (1..=5).contains(&p[2]) && p[3] <= 1,
        (0xa7, 0x05) => p.len() == 5 && (1..=5).contains(&p[2]) && rate(p[3]) && p[4] <= 4,
        (0xa7, 0x07) => p.len() == 3 && slot(p[2]),
        // Hidden/unvalidated mic EQ, WDL switching, firmware, reboot, streaming,
        // hub fan commands and all other operations are rejected.
        _ => false,
    };
    if !valid { return Err("Comando P911 não permitido ou dados inválidos.".into()); }
    if expect_reply == (p[0] == 0xa7 && p[1] == 0x07) {
        return Err("Modo de confirmação incompatível com o comando.".into());
    }
    Ok(())
}

/// A tighter physical allowlist than validate_payload (which also checks
/// inert local simulation plans). Every admitted real command expects an ACK
/// or data reply, except documented EQ selection (A7/07) with optional ACK
/// and mandatory immediate F1 status readback. RGB and persistent EQ saves
/// require a separately armed canonical plan. Factory EQ slot 1, erase,
/// unverified EQ switching (A7/06), firmware/reset and streaming stay blocked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PhysicalCommand { Query, RgbToggle, RgbPrepare, RgbChunk, RgbCommit, MicStep, EqSettings, EqCoefficient, EqCommit, EqSelect }

fn classify_live_payload(p: &[u8], pid: u16, expect_reply: bool, confirmed_mutation: bool)
    -> Result<PhysicalCommand, String> {
    validate_payload(p, pid, expect_reply)?;
    let command = match (p[0], p[1]) {
        (0x11 | 0xf1, 0x21) => PhysicalCommand::Query,
        (0xa4, 0x05) if p[3..5] == [0, 0] => PhysicalCommand::Query,
        (0xa7, 0x04 | 0x05) => PhysicalCommand::Query,
        (0xa4, 0x01) => PhysicalCommand::RgbPrepare,
        (0xa4, 0x02) => PhysicalCommand::RgbChunk,
        (0xa4, 0x03) => PhysicalCommand::RgbCommit,
        (0xa4, 0x04) => PhysicalCommand::RgbToggle,
        (0xf1, 0x34 | 0x36) => PhysicalCommand::MicStep,
        (0xa7, 0x01) if writable_eq_slot(p[2]>>4) => PhysicalCommand::EqSettings,
        (0xa7, 0x02) if writable_eq_slot(p[2]) => PhysicalCommand::EqCoefficient,
        (0xa7, 0x03) if writable_eq_slot(p[2]) && matches!(p[3],1|2) => PhysicalCommand::EqCommit,
        (0xa7, 0x07) if writable_eq_slot(p[2]) => PhysicalCommand::EqSelect,
        _ => return Err("Comando excluído do candidato de hardware.".into()),
    };
    if (command==PhysicalCommand::EqSelect)==expect_reply
        || confirmed_mutation != (command != PhysicalCommand::Query) {
        return Err("Consulta ou alteração física fora da autorização explícita.".into());
    }
    Ok(command)
}

/// Official Adjust Pro 1.0.12 (bundle bytes 117150..118685): headset state,
/// byte 40 = WDL opt-in, byte 33 = owner selection. Only a documented false
/// result permits physical RGB changes; never change either Windows or WDL.
fn dynamic_lighting_owner(headset_reply: &[u8]) -> Option<bool> {
    if !headset_reply.starts_with(&[0xf1,0x21,0]) { return None; }
    match (headset_reply.get(40).copied(),headset_reply.get(33).copied()) {
        (Some(0),_) => Some(false), // documented opt-out
        (Some(1),Some(0)) => Some(true),
        (Some(1),Some(1)) => Some(false),
        _ => None,
    }
}

/// Independent structural bound for frame-based LavaLampEffect (official
/// bundle bytes 74164..~77900; EffectBase::renderEffect at 63202). The
/// 12-LED variant has 15 keyframes (14 segments, ending at the first keyframe).
/// With step=ceil(last_timestamp/(duration*20)) and rounded segment lengths,
/// total frames are at most duration*20 + 14/2. Even at duration 10 this is
/// <=207 frames / 7500 bytes. A submitted frame must also stay within the
/// brightness-scaled palette's channel bounds, including the half-light keys.
/// This validates the wire structure, not physical LED emission.
fn validate_lava_frame_data(desired:&crate::rgb::LightingSettings,data:&[u8])->bool {
    use crate::rgb::{Effect,FractalTheme};
    if desired.effect!=Effect::LavaLamp || desired.colors.len()!=6
        || desired.speed>100 || desired.brightness>100 || data.len()<84 { return false; }
    let duration=11-usize::from(desired.speed.clamp(10,100))/10;
    let frames=usize::from(data[2]);
    let metadata_id=FractalTheme::matching(desired).map_or(64,FractalTheme::official_id);
    if frames==0 || frames>duration*20+7 || data.len()!=48+36*frames
        || data[0..2]!=[0xa5,0x5a] || data[3]!=0xff || data[4]!=20
        || usize::from(data[5])!=duration || data[6]!=metadata_id
        || data[7]!=6 || data[8]!=desired.speed || data[27]!=desired.brightness
        || !data[28..48].iter().all(|v|*v==0) { return false; }
    let mut max_rgb=[0u8;3];
    for (i,color) in desired.colors.iter().enumerate() {
        let raw=[color.r,color.g,color.b];
        if data[9+3*i..12+3*i]!=raw { return false; }
        for channel in 0..3 {
            let scaled=((u16::from(raw[channel])*u16::from(desired.brightness)+50)/100) as u8;
            max_rgb[channel]=max_rgb[channel].max(scaled);
        }
    }
    data[48..].chunks_exact(3).all(|pixel|
        pixel[0]<=max_rgb[0] && pixel[1]<=max_rgb[1] && pixel[2]<=max_rgb[2])
}

/// Validate the complete canonical frame-based plan BEFORE opening upload
/// slot 1. In particular this is not a generic raw A4 write capability.
/// Independently recomputing the data and the packet plan requires the same
/// seeded LavaLamp result each time; a volatile/random-on-each-call renderer
/// cannot pass the byte-for-byte chunk checks below.
fn canonical_rgb_plan(desired: &crate::rgb::LightingSettings,pid:u16) -> Result<Vec<Vec<u8>>,String> {
    desired.validate()?;
    let data=desired.encode_device_data()?;
    let plan=desired.encode_device_save()?;
    let len=data.len();
    let chunks=data.chunks(60);
    let fail=|| "Plano de gravação RGB não canónico.".to_string();
    if !(84..=8192).contains(&len) || len != 48+usize::from(data[2])*36
        || data[0..2] != [0xa5,0x5a] || data[3] != 0xff || data[4] != 20
        || !matches!(data[7],0|1|2|6|7|8) || data[7]!=desired.effect.mode()
        || plan.len()!=chunks.len()+3 { return Err(fail()); }
    if data[7]==6 && !validate_lava_frame_data(desired,&data) {
        return Err(fail());
    }
    let [lo,hi]=(len as u16).to_le_bytes();
    let sum=data.iter().copied().fold(0u8,u8::wrapping_add);
    if plan[0] != [0xa4,0x01,1,sum,lo,hi]
        || plan[plan.len()-2] != [0xa4,0x03]
        || plan[plan.len()-1] != [0xa4,0x04,1] { return Err(fail()); }
    for (packet,chunk) in plan[1..plan.len()-2].iter().zip(chunks) {
        if packet.len()!=63 || packet[0..3]!=[0xa4,0x02,chunk.len() as u8]
            || &packet[3..3+chunk.len()]!=chunk
            || !packet[3+chunk.len()..].iter().all(|v|*v==0) { return Err(fail()); }
    }
    for packet in &plan { classify_live_payload(packet,pid,true,true)?; }
    Ok(plan)
}

fn make_report(payload: &[u8], output_len: usize) -> Result<Vec<u8>, String> {
    if output_len != REPORT_LEN || payload.len() > output_len - 1 || payload.len() < 2 {
        return Err("Tamanho de relatório P911 não verificado.".into());
    }
    let mut buffer = vec![0; output_len];
    buffer[0] = REPORT_ID;
    buffer[1..1+payload.len()].copy_from_slice(payload);
    Ok(buffer)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ReplyKind { Matched, OptionalSelectAck }
/// Validate the report header and field echo where a hardware observation
/// documents an echo. Matching an ACK does not prove a device effect or a save.
fn match_reply(req: &[u8], report: &[u8], optional_select: bool) -> Result<ReplyKind, String> {
    // All supported awaited commands are valid for DONGLE. The actual PID
    // was separately validated before sending; this also rejects malformed
    // request slices before indexing context fields below.
    validate_payload(req, DONGLE, true)?;
    if report.len() != REPORT_LEN || report[0] != REPORT_ID {
        return Err("Relatório de resposta inválido.".into());
    }
    let r = &report[1..];
    if optional_select && (r[0],r[1]) == (0xa7,0x07) && r[2] == 0 {
        return Ok(ReplyKind::OptionalSelectAck);
    }
    if (r[0],r[1]) != (req[0],req[1]) {
        return Err("Resposta fora da sequência esperada.".into());
    }
    if (r[0],r[1]) == (0xa7,0x04) {
        // GET_EQ embeds identity in byte 2 instead of an ordinary zero status.
        let s = req[2];
        if req[3] == 1 {
            crate::eq::parse_metadata(r,s)?;
        } else {
            // Zero identity is allowed for unassigned slots only. For a
            // populated slot require the exact requested slot and rate mask,
            // including factory copies (never interpret a different slot).
            if r[2] != 0 && r[2] != ((s << 4) | 7) {
                return Err("Identidade/formato EQ não confirmado.".into());
            }
            crate::eq::parse_settings(r,s)?;
        }
    } else {
        if r[2] != 0 { return Err("O dispositivo recusou ou não confirmou o comando.".into()); }
        match (r[0], r[1]) {
            (0xa7,0x05) => { crate::eq::parse_coeff(r,req[2],req[3],req[4])?; }
            // Official Adjust Pro 1.0.12 validator (bundle bytes
            // 154240..154743) accepts A7/03 on family/op + status zero.
            // CommitEq (121300..121591) does NOT interpret ACK byte 3 as a
            // slot echo. That byte is not a verified context; do not reject
            // a documented success header because of it. The armed slot,
            // mode and entire plan are validated before sending; afterwards
            // EqReadback still requires settings, every coefficient, saved
            // UID when mode 2, and the final F1/21 active slot. No retry.
            (0xa7,0x03) => {},
            (0xa4,0x05) => {
                let bytes = usize::from(r[3]);
                if bytes == 0 || bytes > r.len()-4 {
                    return Err("Resposta RGB com comprimento inválido.".into());
                }
                // Offset zero requests the complete metadata header.
                if req[3..5] == [0,0] { crate::rgb::parse_metadata(r)?; }
            }
            (0xf1,0x21) | (0x11,0x21) => { crate::mic::parse_status(r)?; }
            _ => {}
        }
    }
    Ok(ReplyKind::Matched)
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::{mem::{size_of, offset_of}, ptr, slice, sync::OnceLock};
    use windows_sys::Win32::{
        Devices::{
            DeviceAndDriverInstallation::{
                SetupDiGetClassDevsW, SetupDiEnumDeviceInterfaces,
                SetupDiGetDeviceInterfaceDetailW, SetupDiGetDeviceInterfacePropertyW,
                SetupDiDestroyDeviceInfoList, SP_DEVICE_INTERFACE_DATA,
                SP_DEVICE_INTERFACE_DETAIL_DATA_W, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO,
            },
            HumanInterfaceDevice::{
                HidD_GetHidGuid, HidD_GetAttributes, HidD_GetPreparsedData,
                HidD_FreePreparsedData, HidP_GetCaps, HidP_InitializeReportForID,
                HIDD_ATTRIBUTES, HIDP_CAPS, PHIDP_PREPARSED_DATA, HIDP_STATUS_SUCCESS,
                HidP_Input, HidP_Output, DEVPKEY_DeviceInterface_HID_UsagePage,
                DEVPKEY_DeviceInterface_HID_UsageId, DEVPKEY_DeviceInterface_HID_VendorId,
                DEVPKEY_DeviceInterface_HID_ProductId,
            },
            Properties::{DEVPROP_TYPE_UINT16, DEVPROP_TYPE_UINT32},
        },
        Foundation::{
            HANDLE, DEVPROPKEY, INVALID_HANDLE_VALUE, GENERIC_READ, GENERIC_WRITE, GetLastError,
            CloseHandle, ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS, ERROR_IO_PENDING,
            ERROR_IO_INCOMPLETE, WAIT_OBJECT_0,
        },
        Storage::FileSystem::{CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, OPEN_EXISTING},
        System::{
            IO::{OVERLAPPED, CancelIoEx, GetOverlappedResultEx},
            Threading::{CreateEventW, WaitForSingleObject},
        },
    };

    static ACTIVE: AtomicBool = AtomicBool::new(false);
    // A poisoned session cannot reopen, even with a new permit, before process
    // restart: P911 has no transaction counter and late replies may be identical.
    static PROCESS_POISON: AtomicBool = AtomicBool::new(false);
    // Keep the FIRST cause in process memory, even after the failed session
    // has been closed. Never replace it with a later lockout/connection error.
    static FIRST_POISON_REASON: OnceLock<String> = OnceLock::new();

    fn remember_poison(reason:&str) {
        let _=FIRST_POISON_REASON.set(reason.to_owned());
    }
    fn lockout_message()->String {
        let base="Sessão P911 incerta; reinicia a aplicação e verifica o dispositivo antes de voltar a ligar.";
        match FIRST_POISON_REASON.get() {
            Some(reason)=>format!("{base} Motivo original: {reason}"),
            None=>base.to_owned(),
        }
    }

    /// Safe protocol stage/context, not the report itself: no path, device
    /// identifier, preset UID, coefficients, colours or arbitrary payload.
    fn report_context(p:&[u8])->String {
        let mut label=format!("P911 {:02X}/{:02X}",p[0],p[1]);
        use std::fmt::Write as _;
        match (p[0],p[1]) {
            (0xa7,0x01)=>{let _=write!(label," EQ{}",p[2]>>4);}
            (0xa7,0x02|0x05)=>{let _=write!(label," EQ{} / rate {} / band {}",p[2],p[3],p[4]+1);}
            (0xa7,0x03)=>{let _=write!(label," EQ{} / mode {}",p[2],p[3]);}
            (0xa7,0x04)=>{let _=write!(label," EQ{} / data {}",p[2],p[3]);}
            (0xa7,0x07)=>{let _=write!(label," EQ{}",p[2]);}
            _=>{}
        }
        label
    }

    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
    }
    // SAFETY: handles are process-wide; each is owned and closed exactly once.
    // We never share access to the overlapped request/buffer between threads.
    unsafe impl Send for Handle {}
    struct Info(HDEVINFO);
    impl Drop for Info {
        fn drop(&mut self) { unsafe { SetupDiDestroyDeviceInfoList(self.0); } }
    }
    struct Preparsed(PHIDP_PREPARSED_DATA);
    impl Drop for Preparsed {
        fn drop(&mut self) { unsafe { HidD_FreePreparsedData(self.0); } }
    }
    struct Lease;
    impl Lease {
        fn acquire() -> Result<Self, String> {
            if PROCESS_POISON.load(Ordering::Acquire) {
                return Err(lockout_message());
            }
            ACTIVE.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .map_err(|_| "Já existe uma ligação P911 aberta nesta aplicação.".to_string())?;
            if PROCESS_POISON.load(Ordering::Acquire) {
                ACTIVE.store(false, Ordering::Release);
                return Err(lockout_message());
            }
            Ok(Self)
        }
    }
    impl Drop for Lease {
        fn drop(&mut self) { ACTIVE.store(false, Ordering::Release); }
    }

    fn os_error(stage: &str) -> String {
        format!("{stage} (Windows {}).", unsafe { GetLastError() })
    }
    // Read GetLastError immediately after CreateFileW fails. The numerical
    // cause comes first so it is still visible in the compact UI notice.
    // Shared access is not a fallback; never close another program's handle.
    fn exclusive_open_error() -> String {
        let code=unsafe { GetLastError() };
        match code {
            32|33 => format!("Erro Windows {code}: P911 ocupado; fecha o Adjust Pro e outras aplicações que controlam o dispositivo."),
            5 => format!("Erro Windows {code}: acesso exclusivo a P911 recusado pelo Windows."),
            2|3|1167 => format!("Erro Windows {code}: interface P911 indisponível; volta a detetá-la."),
            _ => format!("Erro Windows {code}: não foi possível abrir P911 em exclusivo."),
        }
    }

    fn property_u16(info: HDEVINFO, iface: &SP_DEVICE_INTERFACE_DATA, key: &DEVPROPKEY) -> Option<u16> {
        let mut ty = 0;
        let mut buf = [0u8;4];
        let mut used = 0;
        let ok = unsafe { SetupDiGetDeviceInterfacePropertyW(info, iface, key, &mut ty,
            buf.as_mut_ptr(), buf.len() as u32, &mut used, 0) };
        if ok == 0 { return None; }
        match (ty,used) {
            (DEVPROP_TYPE_UINT16,2) => Some(u16::from_le_bytes([buf[0],buf[1]])),
            (DEVPROP_TYPE_UINT32,4) => u16::try_from(u32::from_le_bytes(buf)).ok(),
            _ => None,
        }
    }

    /// Passive SetupAPI interface inventory; no CreateFile, HID read or write.
    /// Must be called by an explicit "detetar dispositivos" action (not tests).
    /// Missing properties fail closed rather than trying to open other HID
    /// interfaces. No serial numbers or instance paths are displayed/logged.
    pub fn live_candidates() -> Result<Vec<Candidate>, String> {
        let mut guid = windows_sys::core::GUID::default();
        unsafe { HidD_GetHidGuid(&mut guid); }
        let raw = unsafe { SetupDiGetClassDevsW(&guid,ptr::null(),ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) };
        if raw as usize == INVALID_HANDLE_VALUE as usize { return Err(os_error("Inventário HID indisponível")); }
        let info = Info(raw);
        let mut devices: Vec<Candidate> = Vec::new();
        for index in 0..4096 {
            let mut iface = SP_DEVICE_INTERFACE_DATA::default();
            iface.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if unsafe { SetupDiEnumDeviceInterfaces(info.0, ptr::null(), &guid, index, &mut iface) } == 0 {
                if unsafe { GetLastError() } == ERROR_NO_MORE_ITEMS { return Ok(devices); }
                return Err(os_error("Falha no inventário HID"));
            }
            let Some(vid) = property_u16(info.0,&iface,&DEVPKEY_DeviceInterface_HID_VendorId) else { continue };
            let Some(pid) = property_u16(info.0,&iface,&DEVPKEY_DeviceInterface_HID_ProductId) else { continue };
            if !approved_id(vid,pid)
                || property_u16(info.0,&iface,&DEVPKEY_DeviceInterface_HID_UsagePage) != Some(0xff00)
                || property_u16(info.0,&iface,&DEVPKEY_DeviceInterface_HID_UsageId) != Some(1) { continue; }
            let mut size = 0;
            let ret = unsafe { SetupDiGetDeviceInterfaceDetailW(info.0, &iface, ptr::null_mut(), 0, &mut size, ptr::null_mut()) };
            if ret != 0 || unsafe{ GetLastError() } != ERROR_INSUFFICIENT_BUFFER || !(6..=32768).contains(&size) {
                continue;
            }
            // Explicitly aligned, variable-length SetupAPI structure. On x64
            // cbSize is 8; on x86 it is 6. The actual DevicePath offset is 4.
            let mut backing = vec![0u64; (size as usize).div_ceil(8)];
            let base = backing.as_mut_ptr().cast::<u8>();
            let detail = base.cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            unsafe { base.cast::<u32>().write_unaligned(size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32); }
            let mut used = 0;
            if unsafe { SetupDiGetDeviceInterfaceDetailW(info.0, &iface, detail, size, &mut used, ptr::null_mut()) } == 0 {
                continue;
            }
            let offset = offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath);
            let len = if used != 0 { used } else { size } as usize;
            if len > size as usize || len < offset + 2 { continue; }
            let utf16 = unsafe { slice::from_raw_parts(base.add(offset).cast::<u16>(), (len-offset)/2) };
            let Some(end) = utf16.iter().position(|v| *v == 0) else { continue };
            let Ok(path) = String::from_utf16(&utf16[..end]) else { continue };
            if path.is_empty() || devices.iter().any(|d| d.path.eq_ignore_ascii_case(&path)) { continue; }
            let label = if pid == DONGLE { "Fractal Scape (dongle)" } else { "Fractal Scape (USB)" }.into();
            devices.push(Candidate { label, path, vid, pid });
        }
        Err("Inventário incompleto: limite de interfaces excedido.".into())
    }

    fn verify_caps(raw: HANDLE, c: &Candidate) -> Result<(usize,usize), String> {
        let mut attrs = HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
        if !unsafe { HidD_GetAttributes(raw, &mut attrs) } {
            return Err(os_error("Identidade HID não verificável"));
        }
        if !approved_id(attrs.VendorID,attrs.ProductID) || attrs.VendorID != c.vid || attrs.ProductID != c.pid {
            return Err("A identidade do dispositivo mudou; ligação recusada.".into());
        }
        let mut data = 0;
        if !unsafe { HidD_GetPreparsedData(raw,&mut data) } || data == 0 {
            return Err(os_error("Descritor HID indisponível"));
        }
        let data = Preparsed(data);
        let mut caps = HIDP_CAPS::default();
        if unsafe { HidP_GetCaps(data.0,&mut caps) } != HIDP_STATUS_SUCCESS
            || caps.UsagePage != 0xff00 || caps.Usage != 1
            || caps.InputReportByteLength as usize != REPORT_LEN || caps.OutputReportByteLength as usize != REPORT_LEN {
            return Err("Descritor de coleção P911 não verificado (esperava FF00/01, 64 bytes).".into());
        }
        // Validate that both reports with ID 02 exist, using only the Windows
        // HID parser and preparsed descriptor; this does not send a report.
        for (report_type,length) in [(HidP_Input,caps.InputReportByteLength),(HidP_Output,caps.OutputReportByteLength)] {
            let mut buf = vec![0u8; length as usize];
            if unsafe { HidP_InitializeReportForID(report_type, REPORT_ID, data.0,buf.as_mut_ptr(),length as u32) } != HIDP_STATUS_SUCCESS {
                return Err("Relatório HID 02 não verificado.".into());
            }
        }
        Ok((caps.InputReportByteLength as usize,caps.OutputReportByteLength as usize))
    }

    // Heap allocations keep both report contents and OVERLAPPED/event valid
    // even if the kernel has not acknowledged cancellation. If that happens,
    // a bounded wait then quarantine intentionally keeps at most ONE pending
    // allocation alive until OS process cleanup. PROCESS_POISON blocks all
    // further connections; no unbounded cleanup wait or use-after-free.
    struct Pending {
        ov: OVERLAPPED,
        _event: Handle,
        buffer: Vec<u8>,
    }
    enum Direction { Read, Write }
    fn io(raw: HANDLE, buf: Vec<u8>, direction: Direction, until: Instant,
          cancelled: &AtomicBool, mutation_counter: Option<&mut u64>) -> Result<(Vec<u8>,usize),String> {
        // Last line of defence before any event creation or report access.
        ensure_live_build()?;
        if cancelled.load(Ordering::Acquire) || Instant::now() >= until {
            return Err("Operação cancelada ou fora do prazo.".into());
        }
        let event = unsafe { CreateEventW(ptr::null(),1,0,ptr::null()) };
        if event.is_null() || event == INVALID_HANDLE_VALUE {
            return Err(os_error("Não foi possível iniciar I/O cancelável"));
        }
        let mut pending = Box::new(Pending {
            ov: OVERLAPPED { hEvent: event, ..Default::default() },
            _event: Handle(event), buffer: buf,
        });
        let mut transferred = 0u32;
        // A non-null buffer, stable in the Pending allocation, remains valid
        // for the whole overlapped operation; the count is retrieved afterward.
        let started = unsafe {
            match direction {
                Direction::Read => ReadFile(raw,pending.buffer.as_mut_ptr(),pending.buffer.len() as u32,
                    ptr::null_mut(),&mut pending.ov),
                Direction::Write => {
                    // Count only a deliberately mutating request at the
                    // actual WriteFile boundary, after validations,
                    // cancellation checks and event allocation. Queries
                    // also need WriteFile, but do not count as mutations.
                    if let Some(counter)=mutation_counter {
                        *counter=(*counter).wrapping_add(1);
                    }
                    WriteFile(raw,pending.buffer.as_ptr(),pending.buffer.len() as u32,
                        ptr::null_mut(),&mut pending.ov)
                }
            }
        };
        if started == 0 && unsafe{ GetLastError() } != ERROR_IO_PENDING {
            return Err(os_error("Falha de I/O P911; efeito não confirmado"));
        }
        // Check the event in short slices. At a deadline or cancel we request
        // CancelIoEx and reap only on a signaled event, never trusting cancel
        // itself as a completion.
        loop {
            let now=Instant::now();
            let cancel = cancelled.load(Ordering::Acquire) || now >= until;
            if cancel {
                unsafe { CancelIoEx(raw,&pending.ov); }
                let done = unsafe { WaitForSingleObject(event,250) } == WAIT_OBJECT_0;
                if !done {
                    PROCESS_POISON.store(true,Ordering::Release);
                    std::mem::forget(pending);
                    return Err("Cancelamento não confirmado pelo controlador; sessão bloqueada.".into());
                }
                // Signaled is normal proof of completion for our exclusive
                // manual-reset event. Validate with a zero wait as a second check.
                let ok=unsafe { GetOverlappedResultEx(raw,&pending.ov,&mut transferred,0,0) };
                if ok == 0 && unsafe{ GetLastError() } == ERROR_IO_INCOMPLETE {
                    PROCESS_POISON.store(true,Ordering::Release);
                    std::mem::forget(pending);
                }
                return Err("Operação interrompida; resultado incerto. Não será repetida.".into());
            }
            let millis = until.saturating_duration_since(now).as_millis().clamp(1,50) as u32;
            let wait = unsafe { WaitForSingleObject(event,millis) };
            if wait == WAIT_OBJECT_0 {
                let ok = unsafe { GetOverlappedResultEx(raw,&pending.ov,&mut transferred,0,0) };
                if ok != 0 {
                    if cancelled.load(Ordering::Acquire) || Instant::now() >= until {
                        return Err("A resposta chegou após interrupção ou prazo; resultado incerto.".into());
                    }
                    return Ok((pending.buffer,transferred as usize));
                }
                if unsafe{ GetLastError() } != ERROR_IO_INCOMPLETE {
                    return Err(os_error("I/O P911 não confirmado"));
                }
                // Unexpected event while still pending: use the same bounded
                // cancellation path by setting the local deadline, not another send.
                unsafe { CancelIoEx(raw,&pending.ov); }
                PROCESS_POISON.store(true,Ordering::Release);
                std::mem::forget(pending);
                return Err("Sinal de I/O inconsistente; sessão bloqueada.".into());
            } else if wait != windows_sys::Win32::Foundation::WAIT_TIMEOUT {
                unsafe { CancelIoEx(raw,&pending.ov); }
                PROCESS_POISON.store(true,Ordering::Release);
                std::mem::forget(pending);
                return Err("Espera de I/O falhou; sessão bloqueada.".into());
            }
        }
    }

    // Fresh status is both a preflight and a one-operation baseline. It is
    // consumed before a mutation, never reused after an unverified write.
    const STATUS_MAX_AGE: Duration = Duration::from_secs(5);
    type MicValues = (Option<bool>, Option<u8>, Option<u8>, Option<bool>);
    fn mic_values(s: &crate::mic::HeadsetStatus) -> MicValues {
        (s.sidetone_enabled, s.sidetone_raw, s.sidetone_percent, s.noise_cancellation)
    }

    /// The target of exactly one RGB toggle or microphone step. An unchanged
    /// valid status permits read-only polling, not a second write. Anything
    /// divergent is ambiguous, including an unexpected relative raw value.
    enum StatusReadback {
        Lighting { before: bool, want: bool },
        Microphone { before: MicValues, want: MicValues, normalize_zero: bool },
    }

    impl StatusReadback {
        fn from_command(p: &[u8], s: &crate::mic::HeadsetStatus) -> Result<Self,String> {
            if s.connected != Some(true) { return Err("Auscultadores por confirmar.".into()); }
            if p[0..2] == [0xa4,0x04] {
                let before = s.lights_enabled.ok_or("Estado RGB desconhecido.")?;
                let want = p[2] != 0;
                if before == want { return Err("O estado RGB solicitado já está ativo.".into()); }
                return Ok(Self::Lighting { before, want });
            }
            let before = mic_values(s);
            let enabled = before.0.ok_or("Estado do retorno de voz desconhecido.")?;
            let raw = before.1.ok_or("Nível inicial do retorno de voz desconhecido.")?;
            let percent = before.2.ok_or("Nível inicial do retorno de voz desconhecido.")?;
            if crate::mic::sidetone_percent(raw) != Some(percent) || before.3.is_none() {
                return Err("Estado inicial do microfone não verificável.".into());
            }
            let mut want = before;
            let mut normalize_zero = false;
            match p {
                [0xf1,0x34,0,0] => want.0 = Some(false),
                [0xf1,0x34,1,1] => want.0 = Some(true),
                [0xf1,0x36,v @ 0..=1] => want.3 = Some(*v != 0),
                [0xf1,0x34,dir @ (2|3),amount @ 1..=50] => {
                    if !enabled || (*amount % 5) != 0 {
                        return Err("Passo relativo do retorno de voz não verificável.".into());
                    }
                    // Zero has one documented bootstrap; all other relative
                    // operations must land on a documented raw/percentage pair.
                    if raw == 0 && (*dir != 2 || *amount != 50) {
                        return Err("A partir de zero é necessário o passo inicial documentado.".into());
                    }
                    let next = if *dir == 2 { raw.checked_add(*amount) }
                               else { raw.checked_sub(*amount) }
                        .ok_or("Passo relativo do retorno de voz inválido.")?;
                    let percent = crate::mic::sidetone_percent(next)
                        .ok_or("Nível de destino do retorno de voz desconhecido.")?;
                    // Raw zero cannot be reached by arbitrary descent from
                    // nonzero; only the 50 boundary may normalize to zero.
                    if next == 0 && raw != 0 { return Err("Descida relativa não documentada.".into()); }
                    want.1 = Some(next);
                    want.2 = Some(percent);
                    normalize_zero = *dir == 3 && next == 50;
                }
                _ => return Err("Passo de microfone não permitido.".into()),
            }
            if before == want { return Err("O estado do microfone solicitado já está ativo.".into()); }
            Ok(Self::Microphone { before, want, normalize_zero })
        }

        fn observe(&self, status: &crate::mic::HeadsetStatus) -> Result<bool,String> {
            if status.connected != Some(true) { return Err("Ligação incerta durante a leitura de confirmação.".into()); }
            match self {
                Self::Lighting { before, want } => match status.lights_enabled {
                    Some(v) if v == *want => Ok(true),
                    Some(v) if v == *before => Ok(false),
                    _ => Err("Estado RGB não confirmado.".into()),
                },
                Self::Microphone { before, want, normalize_zero } => {
                    let actual = mic_values(status);
                    if actual == *before { return Ok(false); }
                    let mut expected = *want;
                    if *normalize_zero && actual.1 == Some(0) { expected.1 = Some(0); }
                    if actual != expected { return Err("Resposta do microfone divergente; não repetir.".into()); }
                    Ok(true)
                }
            }
        }
    }

    /// A serialized canonical plan for the one already active editable EQ
    /// slot. Recompute coefficients from validated settings; mode 2 is bound
    /// to the separately armed exact save packets, not a generic commit.
    struct EqSequence {
        slot: u8,
        mode: u8,
        settings: crate::eq::ReadEqSettings,
        coefficients: Vec<Vec<u8>>,
        next: usize,
    }
    impl EqSequence {
        fn from_settings(payload: &[u8],mode:u8) -> Result<Self,String> {
            let slot = payload[2] >> 4;
            if !writable_eq_slot(slot) || !matches!(mode,1|2) {
                return Err("Só as posições EQ 2 e 3 são editáveis.".into());
            }
            let mut as_read = payload.to_vec();
            as_read[1] = 0x04;
            let settings = crate::eq::parse_settings(&as_read,slot)?;
            let preset = settings.clone().into_preset("Local EQ".into())?;
            let mut packets = crate::eq::encode_live(slot,&preset)?;
            if packets.first().map(Vec::as_slice) != Some(payload) || packets.len() < 3 {
                return Err("Plano de EQ não canónico.".into());
            }
            // Only the coefficient packets remain. The commit UID also
            // depends on the user's preset name and is validated separately.
            packets.pop();
            packets.remove(0);
            Ok(Self { slot, mode, settings, coefficients: packets, next: 0 })
        }
        fn check_coefficient(&self,payload:&[u8])->Result<(),String> {
            if self.coefficients.get(self.next).map(Vec::as_slice) != Some(payload) {
                return Err("Coeficiente EQ fora da sequência canónica.".into());
            }
            Ok(())
        }
        fn check_commit(&self,payload:&[u8])->Result<(),String> {
            if payload[2] != self.slot || payload[3] != self.mode || self.next != self.coefficients.len() {
                return Err("Commit EQ sem todos os coeficientes do perfil ativo.".into());
            }
            Ok(())
        }
    }

    struct EqReadback {
        sequence: EqSequence,
        settings_verified: bool,
        expected_uid: Option<String>,
        metadata_verified: bool,
        verified: u16,
    }
    impl EqReadback {
        fn complete(&self) -> bool {
            self.settings_verified && self.metadata_verified
                && self.verified == (1u16 << self.sequence.coefficients.len()) - 1
        }
        fn observe(&mut self,request:&[u8],reply:&[u8])->Result<bool,String> {
            let slot = self.sequence.slot;
            if request == [0xa7,0x04,slot,0] {
                let actual = crate::eq::parse_settings(reply,slot)?;
                let want = &self.sequence.settings;
                if actual.slot != want.slot || actual.sample_mask != want.sample_mask
                    || actual.first_point_disabled != want.first_point_disabled
                    || actual.band_indices != want.band_indices || actual.bands.len() != want.bands.len()
                    || actual.bands.iter().zip(&want.bands).any(|(a,b)| a.filter != b.filter
                        || a.freq_hz != b.freq_hz || (a.gain_db-b.gain_db).abs() > 1e-4
                        || (a.q-b.q).abs() > 1e-4) {
                    return Err("O conteúdo EQ lido não confirma a alteração solicitada.".into());
                }
                self.settings_verified = true;
            } else if request == [0xa7,0x04,slot,1] {
                if let Some(uid)=self.expected_uid.as_ref() {
                    let actual=crate::eq::parse_metadata(reply,slot)?;
                    if &actual!=uid {
                        return Err("O identificador do perfil EQ guardado não corresponde ao enviado.".into());
                    }
                    self.metadata_verified=true;
                }
            } else if request.len() == 5 && request[0..3] == [0xa7,0x05,slot] {
                if let Some((i,packet))=self.sequence.coefficients.iter().enumerate()
                    .find(|(_,p)| p[3] == request[3] && p[4] == request[4]) {
                    let actual=crate::eq::parse_coeff(reply,slot,request[3],request[4])?;
                    let matches=actual.iter().zip(packet[5..].chunks_exact(4)).all(|(value,bytes)|
                        value.to_bits() == u32::from_le_bytes(bytes.try_into().expect("fixed coefficient")));
                    if !matches { return Err("Coeficiente EQ lido não corresponde ao enviado.".into()); }
                    self.verified |= 1u16 << i;
                }
            } else if request == [0xf1,0x21] && self.complete() {
                // All fields and coefficients have matched; the last fresh
                // status must still identify the same active slot.
                let status=crate::mic::parse_status(reply)?;
                if status.connected != Some(true) || status.active_eq_slot != Some(slot) {
                    return Err("A posição EQ ativa mudou durante a verificação.".into());
                }
                return Ok(true);
            }
            Ok(false)
        }
    }

    struct EqSavePlan {
        packets: Vec<Vec<u8>>,
        next: usize,
    }
    struct RgbSequence {
        desired: crate::rgb::LightingSettings,
        packets: Vec<Vec<u8>>,
        next: usize,
    }
    struct RgbReadback {
        desired: crate::rgb::LightingSettings,
        header_verified: bool,
    }

    enum MutationTransition {
        Status(StatusReadback),
        EqStart(EqSequence),
        EqCoefficient,
        EqCommit(Option<String>),
    }

    pub struct LiveTransport {
        handle: Handle,
        _lease: Lease,
        pid: u16,
        input_len: usize,
        output_len: usize,
        cancelled: Arc<AtomicBool>,
        poison: bool,
        mutation_counter: u64,
        last_headset_status: Option<(crate::mic::HeadsetStatus,Instant)>,
        last_radio_connected: Option<Instant>,
        rgb_owner: Option<bool>,
        last_rgb_header: Option<Instant>,
        rgb_sequence: Option<RgbSequence>,
        rgb_readback: Option<RgbReadback>,
        pending_status: Option<StatusReadback>,
        eq_sequence: Option<EqSequence>,
        eq_readback: Option<EqReadback>,
        eq_save_plan: Option<EqSavePlan>,
        last_eq_baseline: Option<(u8,Instant)>,
        awaiting_factory_baseline: Option<(u8,Instant)>,
        pending_selection: Option<u8>,
        optional_select_ack_until: Option<Instant>,
    }

    impl Drop for LiveTransport {
        fn drop(&mut self) {
            // Abandoning a sent but not fully verified update is an
            // uncertain partial result, never permission to start over.
            if self.pending_status.is_some() || self.eq_in_flight() || self.rgb_in_flight()
                || self.optional_select_ack_until.is_some_and(|t|Instant::now()<=t) {
                let reason=if self.pending_selection.is_some(){
                    "Seleção EQ sem leitura de confirmação."
                }else if self.eq_in_flight(){
                    "Alteração EQ sem verificação completa."
                }else if self.rgb_in_flight(){
                    "Alteração RGB sem verificação completa."
                }else if self.pending_status.is_some(){
                    "Alteração real sem leitura de confirmação."
                }else{
                    "Janela de resposta opcional da seleção EQ ainda aberta."
                };
                remember_poison(reason);
                PROCESS_POISON.store(true,Ordering::Release);
            }
        }
    }

    impl LiveTransport {
        /// Does not query or change settings. No WebHID factory handshake:
        /// that routine transmits reports immediately. All requests explicit.
        pub fn open(c: &Candidate, permit: LivePermit) -> Result<Self,String> {
            Self::open_with_cancellation(c,permit,Arc::new(AtomicBool::new(false)))
        }
        /// The worker's own cancellation token spans discovery, opening and
        /// each request. No settings reports are sent during open.
        pub(crate) fn open_with_cancellation(c: &Candidate, _permit: LivePermit, cancelled: Arc<AtomicBool>) -> Result<Self,String> {
            // Gate even a forged/internal permit before enumeration or CreateFile.
            ensure_live_build()?;
            if cancelled.load(Ordering::Acquire) { return Err("Ligação cancelada.".into()); }
            if !approved_id(c.vid,c.pid) || c.path.contains('\0') {
                return Err("Dispositivo não autorizado.".into());
            }
            let lease=Lease::acquire()?;
            if !live_candidates()?.iter().any(|d| d.vid==c.vid && d.pid==c.pid
                && d.path.eq_ignore_ascii_case(&c.path)) {
                return Err("A interface deixou de estar presente ou não é P911.".into());
            }
            if cancelled.load(Ordering::Acquire) { return Err("Ligação cancelada.".into()); }
            let name: Vec<u16>=c.path.encode_utf16().chain(Some(0)).collect();
            // Exclusive access prevents racing another instance/browser on the
            // collection. No automatic downgrade to shared access.
            let raw=unsafe { CreateFileW(name.as_ptr(),GENERIC_READ | GENERIC_WRITE,0,ptr::null(),
                OPEN_EXISTING,FILE_FLAG_OVERLAPPED,ptr::null_mut()) };
            if raw.is_null() || raw==INVALID_HANDLE_VALUE { return Err(exclusive_open_error()); }
            let handle=Handle(raw);
            if cancelled.load(Ordering::Acquire) { return Err("Ligação cancelada.".into()); }
            let (input_len,output_len)=verify_caps(handle.0,c)?;
            if cancelled.load(Ordering::Acquire) { return Err("Ligação cancelada.".into()); }
            Ok(Self {
                handle,_lease:lease,pid:c.pid,input_len,output_len,cancelled,poison:false,mutation_counter:0,
                last_headset_status:None,last_radio_connected:None,rgb_owner:None,last_rgb_header:None,
                rgb_sequence:None,rgb_readback:None,pending_status:None,eq_sequence:None,eq_readback:None,
                eq_save_plan:None,last_eq_baseline:None,awaiting_factory_baseline:None,
                pending_selection:None,optional_select_ack_until:None,
            })
        }
        pub fn cancellation_token(&self) -> Arc<AtomicBool> { self.cancelled.clone() }
        /// Read-only UI/worker diagnostics. They can never clear the gate.
        pub(crate) fn process_poisoned()->bool { PROCESS_POISON.load(Ordering::Acquire) }
        pub(crate) fn process_poison_reason()->Option<String> { FIRST_POISON_REASON.get().cloned() }
        pub(crate) fn mutation_counter(&self)->u64 { self.mutation_counter }
        pub(crate) fn poison_session_with_reason(&mut self,reason:&str) {
            remember_poison(reason);
            self.poison_session();
        }
        pub(crate) fn poison_session(&mut self) {
            self.poison=true;
            self.last_headset_status=None;
            self.last_radio_connected=None;
            self.rgb_owner=None;
            self.last_rgb_header=None;
            self.last_eq_baseline=None;
            self.awaiting_factory_baseline=None;
            PROCESS_POISON.store(true,Ordering::Release);
        }
        fn check_session(&self) -> Result<(),String> {
            ensure_live_build()?;
            if self.poison || PROCESS_POISON.load(Ordering::Acquire) || self.cancelled.load(Ordering::Acquire) {
                return Err("Ligação interrompida; não são permitidas novas operações.".into());
            }
            Ok(())
        }
        fn fresh_status(&self) -> Result<&crate::mic::HeadsetStatus,String> {
            self.last_headset_status.as_ref()
                .filter(|(s,t)| s.connected == Some(true) && t.elapsed() <= STATUS_MAX_AGE)
                .map(|(s,_)| s).ok_or("Consulta primeiro o estado atual dos auscultadores.".into())
        }
        fn rgb_in_flight(&self) -> bool {
            self.rgb_sequence.as_ref().is_some_and(|s|s.next>0) || self.rgb_readback.is_some()
        }
        fn eq_in_flight(&self) -> bool {
            self.eq_sequence.is_some() || self.eq_readback.is_some() || self.pending_selection.is_some()
                || self.eq_save_plan.as_ref().is_some_and(|p|p.next>0)
        }
        fn require_eq_radio(&self)->Result<(),String> {
            if self.pid==DONGLE && self.last_radio_connected.is_none_or(|t|t.elapsed()>STATUS_MAX_AGE) {
                return Err("A ligação por rádio dos auscultadores não está confirmada.".into());
            }
            Ok(())
        }
        fn eq_preflight(&self,slot:u8)->Result<(),String> {
            if !writable_eq_slot(slot) {
                return Err("Só as posições EQ 2 e 3 são editáveis.".into());
            }
            self.require_eq_radio()?;
            if self.fresh_status()?.active_eq_slot!=Some(slot) {
                return Err("Só é permitida a posição EQ já ativa e confirmada.".into());
            }
            if self.last_eq_baseline.is_none_or(|(s,t)|s!=slot||t.elapsed()>STATUS_MAX_AGE) {
                return Err("Consulta primeiro a configuração EQ de referência da posição ativa.".into());
            }
            Ok(())
        }
        /// Record an editable slot's baseline. The official GetEqSettings
        /// (bundle bytes 121597..122618) reads slot+2 only if slot 2/3 is
        /// unassigned. Factory copies 4/5 may be read, never written.
        fn observe_eq_baseline(&mut self,slot:u8,reply:&[u8])->Result<(),String>{
            let settings=crate::eq::parse_settings(reply,slot)?;
            let assigned=reply.get(2)==Some(&((slot<<4)|7)) && !settings.first_point_disabled;
            if writable_eq_slot(slot) {
                self.last_eq_baseline=None;
                self.awaiting_factory_baseline=None;
                if assigned {
                    self.last_eq_baseline=Some((slot,Instant::now()));
                } else if settings.first_point_disabled && settings.bands.is_empty()
                    && (reply.get(2)==Some(&0)||reply.get(2)==Some(&((slot<<4)|7))) {
                    self.awaiting_factory_baseline=Some((slot,Instant::now()));
                }
            } else if matches!(slot,4|5) {
                if let Some((original,time))=self.awaiting_factory_baseline.take() {
                    if assigned && slot==original+2 && time.elapsed()<=STATUS_MAX_AGE {
                        self.last_eq_baseline=Some((original,Instant::now()));
                    }
                }
            }
            Ok(())
        }
        /// A separate explicit confirmation arms an immutable single-slot
        /// permanent mode-2 plan. No I/O here. An old temporary action cannot
        /// turn into persistence merely by changing its last commit packet.
        pub(crate) fn prepare_eq_save(&mut self,slot:u8,preset:&crate::eq::EqPreset,confirmed:bool)
            ->Result<Vec<Vec<u8>>,String> {
            if let Err(e)=self.check_session(){
                if self.rgb_in_flight()||self.eq_in_flight(){self.poison_session();}
                return Err(e);
            }
            if self.rgb_in_flight()||self.eq_in_flight() {
                self.poison_session();
                return Err("Falta a leitura de confirmação; não repetir alterações.".into());
            }
            if !confirmed { return Err("Gravação permanente EQ não autorizada.".into()); }
            if self.pending_status.is_some()||self.rgb_sequence.is_some()||self.eq_save_plan.is_some(){
                return Err("Outra alteração aguarda confirmação.".into());
            }
            self.eq_preflight(slot)?;
            let packets=crate::eq::encode_save(slot,preset)?;
            for p in &packets{classify_live_payload(p,self.pid,true,true)?;}
            let fail=||"Plano de gravação EQ não canónico.".to_string();
            let first=packets.first().ok_or_else(fail)?;
            let mut sequence=EqSequence::from_settings(first,2)?;
            if packets.len()!=sequence.coefficients.len()+2 || sequence.slot!=slot {
                return Err(fail());
            }
            for p in &packets[1..packets.len()-1]{
                sequence.check_coefficient(p)?;
                sequence.next+=1;
            }
            sequence.check_commit(packets.last().ok_or_else(fail)?)?;
            self.eq_save_plan=Some(EqSavePlan{packets:packets.clone(),next:0});
            Ok(packets)
        }
        fn check_rgb_owner(&self) -> Result<(),String> {
            if self.pid==DONGLE && self.last_radio_connected.is_none_or(|t|t.elapsed()>STATUS_MAX_AGE) {
                return Err("A ligação por rádio dos auscultadores não está confirmada.".into());
            }
            match self.rgb_owner {
                Some(false)=>Ok(()),
                Some(true)=>Err("A Iluminação Dinâmica do Windows está a controlar o RGB; nenhuma alteração permitida.".into()),
                None=>Err("O controlo da Iluminação Dinâmica do Windows não está confirmado; RGB bloqueado.".into()),
            }
        }
        fn rgb_preflight(&self) -> Result<(),String> {
            let status=self.fresh_status()?;
            if status.lights_enabled.is_none() { return Err("Estado RGB desconhecido.".into()); }
            self.check_rgb_owner()
        }
        /// Arm a single immutable canonical upload after the separately
        /// confirmed persistent operation. This function performs no I/O.
        /// Queries for both old metadata and fresh headset state have to
        /// succeed first on the same exclusive session; a caller cannot
        /// authorize raw A4 packets or blindly replace an unknown slot.
        pub(crate) fn prepare_rgb_save(&mut self,desired:&crate::rgb::LightingSettings,confirmed:bool)
            -> Result<Vec<Vec<u8>>,String> {
            if let Err(e)=self.check_session() {
                if self.rgb_in_flight() { self.poison_session(); }
                return Err(e);
            }
            if self.rgb_in_flight() {
                self.poison_session();
                return Err("Falta a verificação do efeito RGB guardado.".into());
            }
            if self.eq_in_flight(){
                self.poison_session();
                return Err("Falta a leitura de confirmação; não repetir alterações.".into());
            }
            if !confirmed { return Err("Gravação permanente RGB não autorizada.".into()); }
            if self.pending_status.is_some() || self.eq_in_flight() || self.eq_save_plan.is_some()
                || self.rgb_sequence.is_some() || self.rgb_readback.is_some() {
                return Err("Outra alteração aguarda confirmação; não iniciar gravação RGB.".into());
            }
            self.rgb_preflight()?;
            if self.last_rgb_header.is_none_or(|t|t.elapsed()>STATUS_MAX_AGE) {
                return Err("Consulta primeiro os metadados atuais do efeito RGB guardado.".into());
            }
            let packets=canonical_rgb_plan(desired,self.pid)?;
            self.rgb_sequence=Some(RgbSequence { desired:desired.clone(),packets:packets.clone(),next:0 });
            Ok(packets)
        }
        fn rgb_step(&mut self,payload:&[u8])->Result<Option<Vec<u8>>,String> {
            let Some(sequence)=self.rgb_sequence.as_ref() else {
                return Err("Sem plano de gravação RGB explicitamente autorizado.".into());
            };
            let started=sequence.next>0;
            if sequence.packets.get(sequence.next).map(Vec::as_slice)!=Some(payload) {
                if started { self.poison_session(); }
                return Err("Pacote RGB fora do plano autorizado; não repetir.".into());
            }
            if !started {
                self.rgb_preflight()?;
                if self.last_rgb_header.is_none_or(|t|t.elapsed()>STATUS_MAX_AGE) {
                    return Err("Consulta primeiro os metadados atuais do efeito RGB guardado.".into());
                }
            }
            self.last_headset_status=None;
            self.rgb_owner=None;
            self.last_rgb_header=None;
            self.last_eq_baseline=None;
            self.awaiting_factory_baseline=None;
            let reply=self.send_checked(payload,true)?;
            let finished=if let Some(sequence)=self.rgb_sequence.as_mut(){
                sequence.next+=1;
                sequence.next==sequence.packets.len()
            } else { false };
            if finished {
                if let Some(sequence)=self.rgb_sequence.take() {
                    self.rgb_readback=Some(RgbReadback { desired:sequence.desired,header_verified:false });
                }
            }
            Ok(Some(reply))
        }
        /// The general report path is read-only. Even a future caller of an
        /// old simulation/bulk-save workflow cannot turn it into a write.
        pub fn transact(&mut self,payload:&[u8],expect_reply:bool) -> Result<Option<Vec<u8>>,String> {
            if let Err(e)=self.check_session() {
                if self.rgb_in_flight()||self.eq_in_flight() { self.poison_session(); }
                return Err(e);
            }
            if let Err(e)=classify_live_payload(payload,self.pid,expect_reply,false) {
                if self.rgb_in_flight()||self.eq_in_flight() { self.poison_session(); }
                return Err(e);
            }
            if self.rgb_sequence.is_some() {
                if self.rgb_in_flight()||self.eq_in_flight() { self.poison_session(); }
                return Err("Sequência RGB incompleta; não iniciar outras operações.".into());
            }
            if self.rgb_readback.is_some()
                && !matches!(payload,[0x11,0x21]|[0xf1,0x21]|[0xa4,0x05,1,0,0]) {
                self.poison_session();
                return Err("Falta a verificação do efeito RGB guardado.".into());
            }
            if self.pending_selection.is_some() && payload!=[0xf1,0x21] {
                self.poison_session();
                return Err("Falta a leitura de estado dos auscultadores após seleção de EQ.".into());
            }
            if self.eq_sequence.is_some() || self.eq_save_plan.is_some() {
                if self.eq_in_flight(){self.poison_session();}
                return Err("Sequência EQ incompleta; não iniciar outras operações.".into());
            }
            if self.pending_status.is_some() && !matches!(payload,[0x11,0x21]|[0xf1,0x21]) {
                return Err("A alteração exige leitura de estado antes de qualquer novo comando.".into());
            }
            let reply=self.send_checked(payload,false)?;
            let verified=self.observe_query(payload,&reply);
            if let Err(e)=verified {
                self.poison_session_with_reason(&format!("{}: {e}",report_context(payload)));
                return Err(e);
            }
            Ok(Some(reply))
        }
        fn observe_query(&mut self,payload:&[u8],reply:&[u8])->Result<(),String> {
            if payload == [0x11,0x21] {
                let dongle=crate::mic::parse_status(reply)?;
                if dongle.connected == Some(true) {
                    self.last_radio_connected=Some(Instant::now());
                } else {
                    self.last_radio_connected=None;
                    self.last_headset_status=None;
                    self.rgb_owner=None;
                    self.last_rgb_header=None;
                    self.last_eq_baseline=None;
                    self.awaiting_factory_baseline=None;
                    if self.pending_status.is_some() || self.eq_in_flight() || self.rgb_readback.is_some() {
                        return Err("Ligação perdida durante a verificação; não repetir a alteração.".into());
                    }
                }
            } else if payload == [0xf1,0x21] {
                let status=crate::mic::parse_status(reply)?;
                if self.pending_selection.is_some() {
                    confirm_pending_selection(self.pending_selection,payload,reply)?;
                    self.pending_selection=None;
                }
                self.rgb_owner=dynamic_lighting_owner(reply);
                // Neither a valid ACK nor selection of slot 1 proves LED
                // output. Confirm ownership and the actual reported slot.
                if matches!(self.pending_status.as_ref(),Some(StatusReadback::Lighting{..}))
                    || self.rgb_readback.is_some() {
                    self.check_rgb_owner()?;
                }
                if let Some(pending)=self.pending_status.as_ref() {
                    if pending.observe(&status)? { self.pending_status=None; }
                }
                if let Some(readback)=self.rgb_readback.as_ref() {
                    if !readback.header_verified {
                        return Err("Falta a leitura dos metadados RGB de confirmação.".into());
                    }
                    match status.lights_enabled {
                        Some(true)=>self.rgb_readback=None,
                        Some(false)=>(), // allow bounded read-only polling
                        None=>return Err("Seleção do efeito RGB não confirmada.".into()),
                    }
                }
                self.last_headset_status=Some((status,Instant::now()));
            } else if payload == [0xa4,0x05,1,0,0] {
                let metadata=crate::rgb::parse_metadata(reply)?;
                self.last_rgb_header=Some(Instant::now());
                if let Some(readback)=self.rgb_readback.as_mut() {
                    if !metadata.matches_device_settings(&readback.desired) {
                        return Err("Os metadados RGB guardados não correspondem ao efeito solicitado.".into());
                    }
                    readback.header_verified=true;
                }
            }
            if payload.len()==4 && payload[0..2]==[0xa7,0x04] && payload[3]==0 {
                self.observe_eq_baseline(payload[2],reply)?;
            }
            if let Some(readback)=self.eq_readback.as_mut() {
                if readback.observe(payload,reply)? { self.eq_readback=None; }
            }
            Ok(())
        }
        /// One deliberately confirmed EQ selection, 2/3 only. Adjust Pro
        /// sends A7/07 without waiting for ACK (bundle 122714, 154077).
        /// A fresh headset F1/21 must be the immediate next query; optional
        /// success ACKs are tolerated only inside the original write deadline.
        fn select_eq_slot(&mut self,payload:&[u8])->Result<Option<Vec<u8>>,String>{
            if self.rgb_sequence.is_some()||self.rgb_readback.is_some()
                ||self.eq_sequence.is_some()||self.eq_save_plan.is_some()||self.eq_readback.is_some()
                ||self.pending_status.is_some()||self.pending_selection.is_some(){
                return Err("Outra alteração aguarda confirmação.".into());
            }
            self.require_eq_radio()?;
            let active=self.fresh_status()?.active_eq_slot.ok_or("Posição EQ física ativa desconhecida.")?;
            if !writable_eq_slot(payload[2]) {
                return Err("Só as posições EQ 2 e 3 são editáveis.".into());
            }
            if active==payload[2] { return Err("A posição EQ solicitada já está ativa.".into()); }
            if self.optional_select_ack_until.is_some_and(|t|Instant::now()<=t) {
                return Err("Aguarda o prazo de confirmação da seleção anterior.".into());
            }
            let report=make_report(payload,self.output_len)?;
            self.last_headset_status=None;
            self.rgb_owner=None;
            self.last_eq_baseline=None;
            self.awaiting_factory_baseline=None;
            let until=Instant::now()+DEADLINE;
            let result=io(self.handle.0,report,Direction::Write,until,&self.cancelled,Some(&mut self.mutation_counter));
            match result {
                Ok((_,n)) if n==self.output_len=>{
                    self.pending_selection=Some(payload[2]);
                    self.optional_select_ack_until=Some(until);
                    Ok(None)
                }
                Ok(_)=>{
                    self.poison_session_with_reason(&format!("{}: Escrita HID parcial; resultado incerto.",report_context(payload)));
                    Err("Escrita HID parcial; resultado incerto.".into())
                }
                Err(e)=>{
                    self.poison_session_with_reason(&format!("{}: {e}",report_context(payload)));
                    Err(e)
                }
            }
        }
        /// Explicitly confirmed mutating request from a single-domain worker
        /// action. This is intentionally separate from the query API.
        pub(crate) fn transact_mutation(&mut self,payload:&[u8],expect_reply:bool,confirmed:bool)
            -> Result<Option<Vec<u8>>,String> {
            if let Err(e)=self.check_session() {
                if self.rgb_in_flight()||self.eq_in_flight() { self.poison_session(); }
                return Err(e);
            }
            if !confirmed {
                if self.rgb_in_flight()||self.eq_in_flight() { self.poison_session(); }
                return Err("Alteração física não autorizada.".into());
            }
            let command=match classify_live_payload(payload,self.pid,expect_reply,true) {
                Ok(command)=>command,
                Err(e)=>{
                    if self.rgb_in_flight()||self.eq_in_flight() { self.poison_session(); }
                    return Err(e);
                }
            };
            if self.rgb_sequence.is_some() { return self.rgb_step(payload); }
            if self.rgb_readback.is_some() {
                self.poison_session();
                return Err("Falta a verificação do efeito RGB guardado.".into());
            }
            if self.pending_status.is_some() || self.eq_readback.is_some() || self.pending_selection.is_some() {
                if self.eq_in_flight(){self.poison_session();}
                return Err("Falta a leitura de confirmação; não repetir alterações.".into());
            }
            if let Some(plan)=self.eq_save_plan.as_ref() {
                if plan.packets.get(plan.next).map(Vec::as_slice)!=Some(payload) {
                    if self.eq_in_flight(){self.poison_session();}
                    return Err("Pacote EQ fora do plano de gravação autorizado; não repetir.".into());
                }
            } else if command==PhysicalCommand::EqCommit && payload[3]==2 {
                if self.eq_in_flight(){self.poison_session();}
                return Err("Sem plano de gravação EQ explicitamente autorizado.".into());
            }
            if command==PhysicalCommand::EqSelect {
                if self.eq_in_flight(){
                    self.poison_session();
                    return Err("Sequência EQ incompleta.".into());
                }
                return self.select_eq_slot(payload);
            }
            let transition=(||->Result<MutationTransition,String>{
                Ok(match command {
                PhysicalCommand::RgbPrepare|PhysicalCommand::RgbChunk|PhysicalCommand::RgbCommit =>
                    return Err("Sem plano de gravação RGB explicitamente autorizado.".into()),
                PhysicalCommand::RgbToggle | PhysicalCommand::MicStep => {
                    if self.eq_sequence.is_some(){ return Err("Sequência EQ incompleta.".into()); }
                    if command==PhysicalCommand::RgbToggle { self.rgb_preflight()?; }
                    MutationTransition::Status(StatusReadback::from_command(payload,self.fresh_status()?)?)
                }
                PhysicalCommand::EqSettings => {
                    if self.eq_sequence.is_some(){ return Err("Sequência EQ anterior incompleta.".into()); }
                    let mode=if self.eq_save_plan.is_some(){2}else{1};
                    let sequence=EqSequence::from_settings(payload,mode)?;
                    self.eq_preflight(sequence.slot)?;
                    MutationTransition::EqStart(sequence)
                }
                PhysicalCommand::EqCoefficient => {
                    self.eq_sequence.as_ref().ok_or("Sem sequência EQ ativa.")?.check_coefficient(payload)?;
                    MutationTransition::EqCoefficient
                }
                PhysicalCommand::EqCommit => {
                    self.eq_sequence.as_ref().ok_or("Sem sequência EQ ativa.")?.check_commit(payload)?;
                    // Exact UID bytes were validated as nonempty ASCII by the
                    // allowlist and, for mode 2, the prearmed immutable plan.
                    let uid=if payload[3]==2 {
                        Some(std::str::from_utf8(&payload[9..]).map_err(|_|"Identificador EQ inválido.")?.to_owned())
                    } else {None};
                    MutationTransition::EqCommit(uid)
                }
                PhysicalCommand::EqSelect|PhysicalCommand::Query => return Err("Comando excluído do candidato de hardware.".into()),
                })
            })();
            let transition=match transition{
                Ok(transition)=>transition,
                Err(e)=>{
                    // A malformed/cross-domain packet during an already
                    // started sequence is not permission to try it again.
                    if self.eq_in_flight(){self.poison_session_with_reason(&format!("{}: {e}",report_context(payload)));}
                    return Err(e);
                }
            };
            // A successful preflight is consumed by the first sent write.
            self.last_headset_status=None;
            self.rgb_owner=None;
            self.last_eq_baseline=None;
            self.awaiting_factory_baseline=None;
            let reply=self.send_checked(payload,true)?;
            match transition {
                MutationTransition::Status(pending) => self.pending_status=Some(pending),
                MutationTransition::EqStart(sequence) => self.eq_sequence=Some(sequence),
                MutationTransition::EqCoefficient => {
                    if let Some(sequence)=self.eq_sequence.as_mut() { sequence.next+=1; }
                }
                MutationTransition::EqCommit(uid) => {
                    if let Some(sequence)=self.eq_sequence.take() {
                        let metadata_verified=uid.is_none();
                        self.eq_readback=Some(EqReadback { sequence,settings_verified:false,
                            expected_uid:uid,metadata_verified,verified:0 });
                    }
                }
            }
            if let Some(plan)=self.eq_save_plan.as_mut(){
                plan.next+=1;
                if plan.next==plan.packets.len(){self.eq_save_plan=None;}
            }
            Ok(Some(reply))
        }
        fn send_checked(&mut self,payload:&[u8],mutating:bool)->Result<Vec<u8>,String> {
            let report=make_report(payload,self.output_len)?;
            let result=self.send_one(payload,report,mutating);
            if let Err(e)=&result {
                self.poison_session_with_reason(&format!("{}: {e}",report_context(payload)));
            }
            result
        }
        fn send_one(&mut self,payload:&[u8],report:Vec<u8>,mutating:bool) -> Result<Vec<u8>,String> {
            let until=Instant::now()+DEADLINE;
            let counter=if mutating{Some(&mut self.mutation_counter)}else{None};
            let (_,n)=io(self.handle.0,report,Direction::Write,until,&self.cancelled,counter)?;
            if n!=self.output_len { return Err("Escrita HID parcial; resultado incerto.".into()); }
            // Optional A7/07 success ACK is documented on some firmware.
            // It is never a selection receipt. Consume at most one known
            // optional ACK inside the original selection window; every read
            // still shares this request's bounded deadline.
            loop {
                let (buf,count)=io(self.handle.0,vec![0;self.input_len],Direction::Read,until,&self.cancelled,None)?;
                if count!=self.input_len { return Err("Leitura HID incompleta; resultado incerto.".into()); }
                let allow_select_ack=self.optional_select_ack_until.is_some_and(|t|Instant::now()<=t);
                match match_reply(payload,&buf,allow_select_ack)?{
                    ReplyKind::OptionalSelectAck=>self.optional_select_ack_until=None,
                    ReplyKind::Matched=>return Ok(buf[1..].to_vec()),
                }
            }
        }
    }
}

#[cfg(windows)]
pub use win::{live_candidates, LiveTransport};

/// A successful select write or optional ACK is never a hardware-effect receipt.
/// A fresh successful headset (not dongle) status must confirm the desired slot.
fn confirm_pending_selection(pending: Option<u8>, request: &[u8], reply: &[u8]) -> Result<(),String> {
    let Some(want) = pending else { return Ok(()) };
    if request != [0xf1, 0x21] || reply.first() != Some(&0xf1) || !writable_eq_slot(want) {
        return Err("Falta a leitura de estado dos auscultadores após seleção de EQ.".into());
    }
    let status = crate::mic::parse_status(reply)?;
    if status.connected!=Some(true)||status.active_eq_slot != Some(want) {
        return Err("A seleção de EQ não foi confirmada; resultado incerto.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn report(bytes: &[u8]) -> Vec<u8> { make_report(bytes, REPORT_LEN).unwrap() }

    #[test]
    fn permitted_ids_do_not_imply_live_consent() {
        assert!(approved_id(VID,DONGLE)); assert!(approved_id(VID,WIRED));
        assert!(!approved_id(0x0e8d,0x080a)); assert!(!approved_id(VID,0x1001));
        assert!(LivePermit::explicit_confirmation(false).is_err());
    }
    #[test]
    fn real_candidate_allowlist_is_narrower_than_inert_validation() {
        for p in [&[0xf1,0x21][..], &[0x11,0x21], &[0xa4,0x05,1,0,0],
                  &[0xa7,0x04,1,0], &[0xa7,0x05,1,4,0]] {
            assert_eq!(classify_live_payload(p,DONGLE,true,false).unwrap(),PhysicalCommand::Query);
            assert!(classify_live_payload(p,DONGLE,true,true).is_err());
        }
        for p in [&[0xa4,0x04,1][..], &[0xf1,0x34,2,5], &[0xf1,0x36,0]] {
            assert!(classify_live_payload(p,DONGLE,true,true).is_ok());
            assert!(classify_live_payload(p,DONGLE,true,false).is_err());
        }
        for p in [&[0xf1,0x01][..], &[0x11,0x04], &[0xa4,0x05,1,0,1]] {
            assert!(validate_payload(p,DONGLE,true).is_ok());
            assert!(classify_live_payload(p,DONGLE,true,true).is_err());
            assert!(classify_live_payload(p,DONGLE,true,false).is_err());
        }
        assert!(classify_live_payload(&[0xa7,0x07,1],DONGLE,false,true).is_err());
        for slot in [2,3] {
            assert_eq!(classify_live_payload(&[0xa7,0x07,slot],DONGLE,false,true).unwrap(),PhysicalCommand::EqSelect);
            assert!(classify_live_payload(&[0xa7,0x07,slot],DONGLE,false,false).is_err());
            assert!(classify_live_payload(&[0xa7,0x07,slot],DONGLE,true,true).is_err());
            for plan in [crate::eq::encode_live(slot,&crate::eq::EqPreset::default()).unwrap(),
                         crate::eq::encode_save(slot,&crate::eq::EqPreset::default()).unwrap()]{
                for p in &plan{
                    assert!(classify_live_payload(p,WIRED,true,true).is_ok());
                    assert!(classify_live_payload(p,WIRED,true,false).is_err());
                }
            }
        }
        // Physical slot 1 is locked; the inert encoder itself still supports
        // all 3 local plans, without permission to send them.
        for plan in [crate::eq::encode_live(1,&crate::eq::EqPreset::default()).unwrap(),
                     crate::eq::encode_save(1,&crate::eq::EqPreset::default()).unwrap()] {
            assert!(plan.iter().all(|p|classify_live_payload(p,WIRED,true,true).is_err()));
        }
        for p in [&[0xa7,0x06,2][..], &[0xa7,0x07,4], &[0xa7,0x03,2,3,0,0,0,0,1,b'x']]{
            assert!(classify_live_payload(p,WIRED,true,true).is_err());
        }
        let rgb=canonical_rgb_plan(&crate::rgb::LightingSettings::default(),WIRED).unwrap();
        for p in &rgb {
            assert!(classify_live_payload(p,WIRED,true,true).is_ok());
            assert!(classify_live_payload(p,WIRED,true,false).is_err());
        }
        for theme in [crate::rgb::FractalTheme::Campfire,crate::rgb::FractalTheme::GlisteningIce] {
            let lava=theme.settings();
            let data=lava.encode_device_data().unwrap();
            assert!(validate_lava_frame_data(&lava,&data));
            assert!(canonical_rgb_plan(&lava,WIRED).is_ok());
            // Code-only regression: a volatile generator, altered metadata,
            // excess frame count or impossible brightness is not an allowed plan.
            let mut bad=data.clone();
            bad[6]^=1;
            assert!(!validate_lava_frame_data(&lava,&bad));
            let mut dark=lava.clone();
            dark.brightness=0;
            let mut bad=dark.encode_device_data().unwrap();
            bad[48]=1;
            assert!(!validate_lava_frame_data(&dark,&bad));
            let mut bad=data.clone();
            let duration=11-usize::from(lava.speed.clamp(10,100))/10;
            bad[2]=(duration*20+8) as u8;
            bad.resize(48+usize::from(bad[2])*36,0);
            assert!(!validate_lava_frame_data(&lava,&bad));
        }
    }
    #[test]
    fn windows_dynamic_lighting_requires_documented_owner_state() {
        let mut reply=vec![0;63];
        reply[0..3].copy_from_slice(&[0xf1,0x21,0]);
        assert_eq!(dynamic_lighting_owner(&reply[..21]),None);
        assert_eq!(dynamic_lighting_owner(&reply),Some(false));
        reply[40]=1;
        assert_eq!(dynamic_lighting_owner(&reply),Some(true));
        reply[33]=1;
        assert_eq!(dynamic_lighting_owner(&reply),Some(false));
        reply[33]=2;
        assert_eq!(dynamic_lighting_owner(&reply),None);
        reply[40]=2;
        assert_eq!(dynamic_lighting_owner(&reply),None);
    }
    #[test]
    fn eq_commit_ack_checks_documented_header_not_undocumented_tail() {
        for slot in [2,3] {
            for plan in [crate::eq::encode_live(slot,&crate::eq::EqPreset::default()).unwrap(),
                         crate::eq::encode_save(slot,&crate::eq::EqPreset::default()).unwrap()] {
                let commit=plan.last().unwrap();
                // Some firmware does not echo the slot; byte 3 is not a
                // documented response context. A success header must reach
                // the separate, mandatory EqReadback state machine.
                for tail in [0,1,2,3,7,0xff] {
                    assert_eq!(match_reply(commit,&report(&[0xa7,0x03,0,tail]),false).unwrap(),ReplyKind::Matched);
                }
                assert!(match_reply(commit,&report(&[0xa7,0x03,1,slot]),false).is_err());
                assert!(match_reply(commit,&report(&[0xa7,0x02,0,slot]),false).is_err());
                let mut wrong_id=report(&[0xa7,0x03,0,slot]);wrong_id[0]=1;
                assert!(match_reply(commit,&wrong_id,false).is_err());
                assert!(match_reply(commit,&wrong_id[..63],false).is_err());
            }
        }
    }
    #[test]
    fn report_id_length_and_zero_padding() {
        let r = report(&[0xf1,0x21]);
        assert_eq!(r.len(),64); assert_eq!(&r[..3], &[0x02,0xf1,0x21]);
        assert!(r[3..].iter().all(|&b| b==0));
        assert!(make_report(&[0;64],64).is_err());
        assert!(make_report(&[0;2],63).is_err());
        assert!(make_report(&[],64).is_err());
    }
    #[test]
    fn deny_unapproved_reports_and_response_modes() {
        for p in [&[0xff,0xff][..], &[0xf1,0x36,2], &[0xf1,0x34,3,51],
                  &[0xa7,0x07,0], &[0xa7,0x03,1,3,0,0,0,0,0], &[0xa4,0x04,2]] {
            assert!(validate_payload(p,DONGLE,true).is_err());
        }
        assert!(validate_payload(&[0x11,0x21],WIRED,true).is_err());
        assert!(validate_payload(&[0xf1,0x21],WIRED,false).is_err());
        assert!(validate_payload(&[0xa7,0x07,3],DONGLE,true).is_err());
        assert!(validate_payload(&[0xa7,0x07,3],DONGLE,false).is_ok());
    }
    #[test]
    fn validate_synthetic_factory_packet_plans_without_io() {
        for (i,preset) in crate::eq::factory_presets().iter().enumerate() {
            for p in crate::eq::encode_save(i as u8+1,preset).unwrap() {
                validate_payload(&p,DONGLE,true).unwrap();
                validate_payload(&p,WIRED,true).unwrap();
                assert_eq!(&report(&p)[1..1+p.len()],p.as_slice());
            }
        }
        let rgb=crate::rgb::LightingSettings::default();
        for p in rgb.encode_save().unwrap() { validate_payload(&p,DONGLE,true).unwrap(); }
    }
    #[test]
    fn ignore_only_expected_single_optional_successful_select_ack() {
        let get=[0xf1,0x21]; let ack=report(&[0xa7,0x07,0]);
        assert_eq!(match_reply(&get,&ack,true).unwrap(),ReplyKind::OptionalSelectAck);
        assert!(match_reply(&get,&ack,false).is_err());
        assert!(match_reply(&get,&report(&[0xa7,0x07,1]),true).is_err());
        assert!(match_reply(&get,&report(&[0xa7,0x03,0]),true).is_err());
        let mut bad=report(&[0xf1,0x21,0]); bad[0]=1;
        assert!(match_reply(&get,&bad,true).is_err());
        assert!(match_reply(&get,&bad[1..],true).is_err());
    }
    #[test]
    fn pending_selection_needs_exact_status_slot() {
        let get=[0xf1,0x21]; let mut r=vec![0;63]; r[..2].copy_from_slice(&get); r[5]=2;
        assert!(confirm_pending_selection(Some(2),&get,&r).is_ok());
        assert!(confirm_pending_selection(Some(1),&get,&r).is_err());
        assert!(confirm_pending_selection(Some(2),&[0x11,0x21],&r).is_err());
        assert!(confirm_pending_selection(Some(2),&get,&r[..5]).is_err());
        r[0]=0x11; assert!(confirm_pending_selection(Some(2),&get,&r).is_err());
    }
    #[test]
    fn deny_cross_slot_echoes_and_device_errors() {
        let req=[0xa7,0x05,2,4,0];
        assert_eq!(match_reply(&req,&report(&[0xa7,0x05,0,2,4,0]),false).unwrap(),ReplyKind::Matched);
        for bad in [[0xa7,0x05,0,1,4,0],[0xa7,0x05,1,2,4,0],[0xa7,0x05,0,2,1,0]] {
            assert!(match_reply(&req,&report(&bad),false).is_err());
        }
    }

    #[test]
    fn simulation_build_rejects_direct_library_construction() {
        assert!(!LIVE_BUILD_ENABLED);
        assert!(ensure_live_build().is_err());
        assert!(LivePermit::explicit_confirmation(true).is_err());
        // Even a forged internal permit cannot reach inventory/CreateFile.
        // cfg!(test) independently keeps this test at the in-memory boundary.
        let fake = Candidate { label: "Synthetic only".into(),
            path: "not-an-os-device".into(), vid: VID, pid: WIRED };
        let result = LiveTransport::open(&fake, LivePermit{_private: ()});
        assert!(matches!(result,Err(msg) if msg.contains("simulação")));
    }

    #[test]
    fn deny_unapproved_pid_inconsistent_toggles_and_empty_commit() {
        for pid in [0, 0x080a, 0x1001, 0x2002, u16::MAX] {
            assert!(validate_payload(&[0xf1,0x21],pid,true).is_err());
        }
        for (command,value) in [(0,1),(1,0)] {
            assert!(validate_payload(&[0xf1,0x34,command,value],WIRED,true).is_err());
        }
        for (command,value) in [(0,0),(1,1)] {
            assert!(validate_payload(&[0xf1,0x34,command,value],WIRED,true).is_ok());
        }
        assert!(validate_payload(&[0xa7,0x03,1,2,0,0,0,0,0],DONGLE,true).is_err());
    }

    #[test]
    fn deny_invalid_rgb_frame_upload_sizes() {
        for bytes in [48u16,49,83,85,8191,8192] {
            let [lo,hi]=bytes.to_le_bytes();
            assert!(validate_payload(&[0xa4,1,1,0,lo,hi],DONGLE,true).is_err());
        }
        for bytes in [84u16,768,7248] {
            let [lo,hi]=bytes.to_le_bytes();
            assert!(validate_payload(&[0xa4,1,1,0,lo,hi],DONGLE,true).is_ok());
        }
    }

    #[test]
    fn eq_filter_and_flat_marker_must_be_editor_compatible() {
        let plans=crate::eq::encode_save(1,&crate::eq::EqPreset::default()).unwrap();
        let correct=&plans[0];
        assert!(validate_payload(correct,WIRED,true).is_ok());
        let mut bad=correct.clone();
        bad[4]=3; // unsupported filter ID
        assert!(validate_payload(&bad,WIRED,true).is_err());
        bad=correct.clone(); bad[5..7].copy_from_slice(&20001u16.to_le_bytes());
        assert!(validate_payload(&bad,WIRED,true).is_err());
        bad=correct.clone(); bad[7..11].copy_from_slice(&1f32.to_le_bytes());
        assert!(validate_payload(&bad,WIRED,true).is_err());
        bad=correct.clone(); bad[3]=0;
        assert!(validate_payload(&bad,WIRED,true).is_err());
        bad=correct.clone(); bad[27]=1; // active block after an inactive one
        assert!(validate_payload(&bad,WIRED,true).is_err());
    }

    #[test]
    fn coefficient_denominator_must_be_stable() {
        let plans=crate::eq::encode_save(1,&crate::eq::EqPreset::default()).unwrap();
        let correct=&plans[1];
        assert!(validate_payload(correct,WIRED,true).is_ok());
        let mut bad=correct.clone();
        bad[21..25].copy_from_slice(&1.0f32.to_le_bytes());
        assert!(validate_payload(&bad,WIRED,true).is_err());
        bad=correct.clone(); bad[17..21].copy_from_slice(&2.2f32.to_le_bytes());
        assert!(validate_payload(&bad,WIRED,true).is_err());
        for filter in [crate::eq::EqFilter::Peak,crate::eq::EqFilter::LowShelf,crate::eq::EqFilter::HighShelf] {
            for hz in [20,20000] {
                for gain in [-10.0,10.0] {
                    for q in [0.5,10.0] {
                        let p=crate::eq::EqPreset{name:"edge".into(),bands:vec![crate::eq::EqBand{
                            filter:filter.clone(),freq_hz:hz,gain_db:gain,q }]};
                        for packet in crate::eq::encode_save(1,&p).unwrap() {
                            validate_payload(&packet,WIRED,true).unwrap();
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn reply_parser_rejects_malformed_requests_without_panicking() {
        let valid=report(&[0xf1,0x21,0]);
        for malformed in [&[][..],&[0xa7][..],&[0xa7,4][..],&[0xa7,5,1][..]] {
            assert!(match_reply(malformed,&valid,false).is_err());
        }
    }

    #[test]
    fn eq_reply_validates_exact_slot_and_readback_format() {
        let plans=crate::eq::encode_save(2,&crate::eq::EqPreset::default()).unwrap();
        let mut payload=plans[0].clone();
        payload[1]=0x04;
        // A stored factory copy is not the regular slot with the same contents.
        assert!(match_reply(&[0xa7,4,4,0],&report(&payload),false).is_err());
        payload[2]=(4<<4)|7;
        assert_eq!(match_reply(&[0xa7,4,4,0],&report(&payload),false).unwrap(),ReplyKind::Matched);
        payload[4]=3;
        assert!(match_reply(&[0xa7,4,4,0],&report(&payload),false).is_err());
        let mut coef=vec![0;63];
        coef[..6].copy_from_slice(&[0xa7,5,0,2,4,0]);
        coef[6..10].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(match_reply(&[0xa7,5,2,4,0],&report(&coef),false).is_err());
    }

    #[test]
    fn rgb_metadata_readback_cannot_claim_unsupported_length() {
        let mut settings=crate::rgb::LightingSettings::default();
        settings.enabled=true;
        settings.set_effect(crate::rgb::Effect::Still);
        let plan=settings.encode_save().unwrap();
        let mut payload=vec![0xa4,5,0,48];
        payload.extend_from_slice(&plan[1][3..51]);
        let request=[0xa4,5,1,0,0];
        assert_eq!(match_reply(&request,&report(&payload),false).unwrap(),ReplyKind::Matched);
        payload[3]=47;
        assert!(match_reply(&request,&report(&payload),false).is_err());
        payload[3]=60;
        assert!(match_reply(&request,&report(&payload),false).is_err());
        payload[3]=48; payload[4]=0;
        assert!(match_reply(&request,&report(&payload),false).is_err());
    }
}


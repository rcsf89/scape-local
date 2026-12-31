//! Windows integration with explicit opt-in for foreground observation and hotkeys.
//! The inventory path reads cached SetupAPI devnode metadata only. It never opens a
//! HID/USB device interface, reads a feature report, or sends a device command.
//! No serial number, device path, process path, or window title leaves these APIs.

use std::{marker::PhantomData, rc::Rc};

const FRACTAL_VID: u16 = 0x36bc;
const SCAPE_DONGLE_PID: u16 = 0x0001;
const SCAPE_HEADSET_PID: u16 = 0x2001;

/// A product-type presence, not a count of physical devices. In particular,
/// the dongle being present does not establish that a headset is connected to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicePresence {
    pub label: String,
    pub vid: u16,
    pub pid: u16,
}

fn presence_for(vid: u16, pid: u16) -> Option<DevicePresence> {
    let label = match (vid, pid) {
        (FRACTAL_VID, SCAPE_DONGLE_PID) =>
            "Adaptador Fractal Scape detetado; ligação sem fios por confirmar",
        (FRACTAL_VID, SCAPE_HEADSET_PID) =>
            "Fractal Scape USB detetado; estado do dispositivo por confirmar",
        _ => return None,
    };
    Some(DevicePresence { label: label.to_owned(), vid, pid })
}

fn hex_token(token: &str, prefix: &str) -> Option<u16> {
    let value = token.strip_prefix(prefix)?;
    if value.len() != 4 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u16::from_str_radix(value, 16).ok()
}

/// SPDRP_HARDWAREID has product identifiers, not per-unit serial numbers.
/// Accept only a USB/HID hardware-ID namespace and ordered, exact VID/PID tokens;
/// ignore unrelated enumerators, compatible IDs, labels, and instance paths.
fn parse_product_id(hardware_id: &str) -> Option<(u16, u16)> {
    let upper = hardware_id.to_ascii_uppercase();
    let (namespace, product) = upper.split_once('\\')?;
    if !matches!(namespace, "USB" | "HID") || product.contains('\\') {
        return None;
    }
    let mut fields = product.split('&');
    let vid = hex_token(fields.next()?, "VID_")?;
    let pid = hex_token(fields.next()?, "PID_")?;
    if fields.any(|f| f.is_empty() || !f.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) {
        return None;
    }
    Some((vid, pid))
}

fn collect_presence(hardware_ids: &[u16], output: &mut Vec<DevicePresence>) {
    // REG_MULTI_SZ has each string NUL-terminated, followed by an empty string.
    // Stop at that terminator rather than interpreting any trailing bytes.
    for words in hardware_ids.split(|c| *c == 0).take_while(|s| !s.is_empty()) {
        let Ok(id) = String::from_utf16(words) else { continue; };
        let Some((vid, pid)) = parse_product_id(&id) else { continue; };
        if !output.iter().any(|d| d.vid == vid && d.pid == pid) {
            if let Some(device) = presence_for(vid, pid) {
                output.push(device);
            }
        }
    }
}

#[cfg(windows)]
mod windows_platform {
    use super::*;
    use std::{mem::size_of, ptr::{null, null_mut}};
    use windows_sys::Win32::{
        Devices::DeviceAndDriverInstallation::{
            DIGCF_ALLCLASSES, DIGCF_PRESENT, HDEVINFO, SP_DEVINFO_DATA,
            SPDRP_HARDWAREID, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo,
            SetupDiGetClassDevsW, SetupDiGetDeviceRegistryPropertyW,
        },
        Foundation::{
            CloseHandle, GetLastError, HANDLE, HWND, ERROR_INVALID_DATA,
            ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS,
        },
        System::{
            Registry::REG_MULTI_SZ,
            Threading::{
                GetCurrentProcessId, GetCurrentThreadId, OpenProcess,
                PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
        UI::{
            Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT},
            WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
        },
    };

    // The SetupAPI handle is an information set, NOT a handle to any USB/HID device.
    struct DevInfoSet(HDEVINFO);
    impl Drop for DevInfoSet {
        fn drop(&mut self) {
            unsafe { SetupDiDestroyDeviceInfoList(self.0); }
        }
    }

    fn failure(stage: &str, code: u32) -> String {
        format!("{stage} (erro Windows {code})")
    }

    fn cached_hardware_ids(set: &DevInfoSet, info: &SP_DEVINFO_DATA)
        -> Result<Option<Vec<u16>>, String>
    {
        const MAX_PROPERTY_BYTES: u32 = 64 * 1024;
        let mut size = 0u32;
        // SAFETY: only query the hardware-ID property size of this enumerated devnode.
        // No device I/O; no instance-ID or interface-path property is requested.
        let ok = unsafe { SetupDiGetDeviceRegistryPropertyW(
            set.0, info, SPDRP_HARDWAREID, null_mut(), null_mut(), 0, &mut size
        ) };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            // A devnode can legitimately have no such property.
            if code == ERROR_INVALID_DATA { return Ok(None); }
            if code != ERROR_INSUFFICIENT_BUFFER {
                return Err(failure("Não foi possível ler o inventário USB", code));
            }
        }
        if size == 0 { return Ok(None); }
        if size > MAX_PROPERTY_BYTES || size % 2 != 0 {
            return Err("Metadados USB de dimensão inesperada".into());
        }
        let mut words = vec![0u16; (size / 2) as usize];
        let mut actual = 0u32;
        let mut kind = 0u32;
        // SAFETY: aligned UTF-16 storage is writable for exactly size bytes.
        let ok = unsafe { SetupDiGetDeviceRegistryPropertyW(
            set.0, info, SPDRP_HARDWAREID, &mut kind, words.as_mut_ptr().cast(),
            size, &mut actual
        ) };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            if code == ERROR_INVALID_DATA { return Ok(None); }
            return Err(failure("Não foi possível ler os identificadores de produto USB", code));
        }
        if kind != REG_MULTI_SZ || actual > size || actual % 2 != 0 {
            return Err("Formato de metadados USB inesperado".into());
        }
        words.truncate((actual / 2) as usize);
        Ok(Some(words))
    }

    pub(super) fn enumerate() -> Result<Vec<DevicePresence>, String> {
        // Limit the OS device-information set to the USB enumerator. DIGCF_PRESENT
        // avoids stale, disconnected devnodes; no HID interface path is acquired.
        const USB: [u16; 4] = [b'U' as u16, b'S' as u16, b'B' as u16, 0];
        let raw = unsafe {
            SetupDiGetClassDevsW(null(), USB.as_ptr(), null_mut(), DIGCF_ALLCLASSES | DIGCF_PRESENT)
        };
        if raw == -1 {
            return Err(failure("Não foi possível enumerar os dispositivos USB", unsafe { GetLastError() }));
        }
        let set = DevInfoSet(raw);
        let mut output = Vec::new();
        let mut index = 0u32;
        loop {
            let mut info = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            let ok = unsafe { SetupDiEnumDeviceInfo(set.0, index, &mut info) };
            if ok == 0 {
                let code = unsafe { GetLastError() };
                if code == ERROR_NO_MORE_ITEMS { break; }
                return Err(failure("Inventário USB incompleto", code));
            }
            if let Some(words) = cached_hardware_ids(&set, &info)? {
                collect_presence(&words, &mut output);
            }
            index = index.checked_add(1).ok_or("Inventário USB demasiado extenso")?;
        }
        output.sort_by_key(|d| d.pid);
        Ok(output)
    }

    struct ProcessHandle(HANDLE);
    impl Drop for ProcessHandle {
        fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
    }

    pub(super) fn foreground() -> Option<String> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() { return None; }
        let mut pid = 0u32;
        let thread_id = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == 0 || thread_id == 0 || pid == unsafe { GetCurrentProcessId() } {
            return None;
        }
        // Open only the foreground process for limited query access. No injection,
        // inspection of process contents, title retrieval, or enumeration of others.
        let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if raw.is_null() { return None; }
        let process = ProcessHandle(raw);
        let mut path = vec![0u16; 32768];
        let mut len = path.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut len) };
        if ok == 0 || len == 0 || len as usize >= path.len() { return None; }
        // Foreground may have changed during the query; don't act on stale metadata.
        let mut current_pid = 0u32;
        if unsafe { GetForegroundWindow() } != hwnd ||
            unsafe { GetWindowThreadProcessId(hwnd, &mut current_pid) } != thread_id ||
            current_pid != pid
        {
            return None;
        }
        // Convert only the basename to a String; do not retain or expose the path.
        let path = &path[..len as usize];
        let last = path.iter().rposition(|c| *c == b'\\' as u16 || *c == b'/' as u16)?;
        let name = String::from_utf16(&path[last + 1..]).ok()?;
        if valid_executable(&name) { Some(name) } else { None }
    }

    pub(super) fn register_hotkey(hwnd: isize, id: i32, modifiers: u32, virtual_key: u32)
        -> Result<(), String>
    {
        let window = hwnd as HWND;
        // Keep registration tied to our own UI thread and its valid HWND.
        let mut pid = 0;
        let thread = unsafe { GetWindowThreadProcessId(window, &mut pid) };
        if thread == 0 || thread != unsafe { GetCurrentThreadId() } ||
            pid != unsafe { GetCurrentProcessId() } {
            return Err("Atalho só pode ser associado à janela desta aplicação".into());
        }
        if unsafe { RegisterHotKey(window, id, modifiers | MOD_NOREPEAT, virtual_key) } == 0 {
            return Err(failure("Não foi possível ativar o atalho", unsafe { GetLastError() }));
        }
        Ok(())
    }

    pub(super) fn unregister_hotkey(hwnd: isize, id: i32) {
        let window = hwnd as HWND;
        // If the owning window has already been destroyed, its registration is
        // gone; never unregister a recycled HWND belonging to another process.
        let mut pid = 0;
        let thread = unsafe { GetWindowThreadProcessId(window, &mut pid) };
        if thread == unsafe { GetCurrentThreadId() } &&
            pid == unsafe { GetCurrentProcessId() } {
            unsafe { UnregisterHotKey(window, id); }
        }
    }
}

/// Cached USB presence only; callers must never infer that settings are reachable,
/// a wireless headset is online, or the vendor HID collection can be opened.
pub fn enumerate_present() -> Result<Vec<DevicePresence>, String> {
    #[cfg(windows)]
    { windows_platform::enumerate() }
    #[cfg(not(windows))]
    { Err("Inventário USB disponível apenas no Windows".into()) }
}

/// Return only the current executable basename. The caller must invoke this
/// exclusively when the user has enabled local per-application profile matching.
pub fn foreground_executable() -> Option<String> {
    #[cfg(windows)]
    { windows_platform::foreground() }
    #[cfg(not(windows))]
    { None }
}

fn valid_executable(name: &str) -> bool {
    name.encode_utf16().count() <= 255 &&
        name.len() > 4 &&
        name.get(name.len() - 4..).is_some_and(|s| s.eq_ignore_ascii_case(".exe")) &&
        name.trim() == name &&
        name.chars().all(|c| !c.is_control() && !matches!(c, '\\' | '/' | ':' | '<' | '>' | '"' | '|' | '?' | '*'))
}

/// Exact basename comparisons, not glob/substring/path matching. Unicode
/// comparisons deliberately avoid multi-character uppercase expansion.
fn equal_ordinal_case(a: &str, b: &str) -> bool {
    if a.eq_ignore_ascii_case(b) { return true; }
    let mut left = a.chars();
    let mut right = b.chars();
    loop {
        match (left.next(), right.next()) {
            (None, None) => return true,
            (Some(x), Some(y)) if x == y => {}
            (Some(x), Some(y)) => {
                let mut xu = x.to_uppercase();
                let mut yu = y.to_uppercase();
                if xu.next() != yu.next() || xu.next().is_some() || yu.next().is_some() {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

pub fn matches_executable(rule: &str, observed: &str) -> bool {
    valid_executable(rule) && valid_executable(observed) && equal_ordinal_case(rule, observed)
}

/// Keep only a matching, user-defined rule basename, not unrelated observations.
/// Emit after two consecutive samples, once per stable transition. The caller
/// may select a local draft; it must not use this as authority to write hardware.
#[derive(Debug, Default)]
pub struct AppMatchDebounce {
    pending_rule: Option<String>,
    pending_hits: u8,
    emitted_rule: Option<String>,
    unmatched_hits: u8,
}

impl AppMatchDebounce {
    pub fn observe(&mut self, enabled: bool, foreground: Option<&str>, rule_executables: &[String]) -> Option<String> {
        if !enabled {
            *self = Self::default();
            return None;
        }
        let Some(observed) = foreground.filter(|name| valid_executable(name)) else {
            // Unknown/raced sample isn't a known transition away.
            self.pending_rule = None;
            self.pending_hits = 0;
            self.unmatched_hits = 0;
            return None;
        };
        let mut matching = rule_executables.iter().filter(|rule| matches_executable(rule, observed));
        let candidate = matching.next().filter(|_| matching.next().is_none());
        let Some(candidate) = candidate else {
            // Missing or ambiguous rules cannot select a draft.
            self.pending_rule = None;
            self.pending_hits = 0;
            self.unmatched_hits = self.unmatched_hits.saturating_add(1);
            if self.unmatched_hits >= 2 { self.emitted_rule = None; }
            return None;
        };
        self.unmatched_hits = 0;
        if self.emitted_rule.as_deref().is_some_and(|last| matches_executable(last, candidate)) {
            self.pending_rule = None;
            self.pending_hits = 0;
            return None;
        }
        if self.pending_rule.as_deref().is_some_and(|last| matches_executable(last, candidate)) {
            self.pending_hits = self.pending_hits.saturating_add(1);
        } else {
            self.pending_rule = Some(candidate.clone());
            self.pending_hits = 1;
        }
        if self.pending_hits < 2 { return None; }
        self.pending_rule = None;
        self.pending_hits = 0;
        self.emitted_rule = Some(candidate.clone());
        Some(candidate.clone())
    }
}

/// OS hotkey registration is opt-in only, scoped to the app's own window/thread.
/// Dropping the registration unregisters it. No hardware commands are involved.
/// Not Send or Sync: it must be held and dropped on the UI thread.
pub struct HotkeyRegistration {
    hwnd: isize,
    id: i32,
    _ui_thread_only: PhantomData<Rc<()>>,
}

impl HotkeyRegistration {
    /// Supported binding: Ctrl+Alt+L, with no auto-repeat.
    /// The UI handles WM_HOTKEY to show/hide the application, not to apply settings.
    pub fn register(hwnd: isize, id: i32, modifiers: u32, virtual_key: u32) -> Result<Self, String> {
        if hwnd == 0 || !(0..=0xbfff).contains(&id) ||
            !matches!(modifiers, 0x0003 | 0x4003) || virtual_key != u32::from(b'L') {
            return Err("Atalho inválido: apenas Ctrl+Alt+L para mostrar/ocultar".into());
        }
        #[cfg(windows)]
        {
            windows_platform::register_hotkey(hwnd, id, modifiers, virtual_key)?;
            Ok(Self { hwnd, id, _ui_thread_only: PhantomData })
        }
        #[cfg(not(windows))]
        { Err("Atalhos globais disponíveis apenas no Windows".into()) }
    }
}

impl Drop for HotkeyRegistration {
    fn drop(&mut self) {
        #[cfg(windows)]
        windows_platform::unregister_hotkey(self.hwnd, self.id);
    }
}

/// A simulated battery can be used to preview notifications, but never passed
/// off as a measured value. Unknown or invalid readings cannot trigger alerts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatterySample {
    Unknown,
    Verified(u8),
    Simulated(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryAlert {
    pub percent: u8,
    pub simulated: bool,
}

#[derive(Debug)]
pub struct BatteryAlertState {
    threshold: u8,
    rearm_level: u8,
    verified_latched: bool,
    simulated_latched: bool,
}

impl BatteryAlertState {
    pub fn new(threshold: u8, hysteresis: u8) -> Result<Self, String> {
        let rearm_level = threshold.checked_add(hysteresis)
            .filter(|&value| threshold > 0 && hysteresis > 0 && value <= 100)
            .ok_or("Limite de bateria ou histerese inválidos")?;
        Ok(Self { threshold, rearm_level, verified_latched: false, simulated_latched: false })
    }

    /// Alert once at or below threshold; rearm at threshold+hysteresis.
    /// Verified and simulated readings use separate latches; unknown readings
    /// preserve their state (disconnecting/reconnecting does not spam alerts).
    pub fn observe(&mut self, sample: BatterySample, enabled: bool) -> Option<BatteryAlert> {
        if !enabled {
            self.verified_latched = false;
            self.simulated_latched = false;
            return None;
        }
        let (percent, simulated, latched) = match sample {
            BatterySample::Unknown => return None,
            BatterySample::Verified(p) => (p, false, &mut self.verified_latched),
            BatterySample::Simulated(p) => (p, true, &mut self.simulated_latched),
        };
        if percent > 100 { return None; }
        if percent >= self.rearm_level {
            *latched = false;
        }
        if percent <= self.threshold && !*latched {
            *latched = true;
            return Some(BatteryAlert { percent, simulated });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn multi_sz(ids: &[&str]) -> Vec<u16> {
        let mut words = Vec::new();
        for id in ids {
            words.extend(id.encode_utf16());
            words.push(0);
        }
        words.push(0);
        words
    }

    #[test]
    fn exact_product_tokens_and_only_known_production_models() {
        let fixture = multi_sz(&[
            r"USB\VID_36BC&PID_0001&REV_0100",
            r"USB\VID_36BC&PID_0001",
            r"hid\vid_36bc&pid_2001&mi_04&col01",
            r"USB\VID_36BC&PID_1002",
            r"USB\VID_0E8D&PID_080A",
            r"USB\VID_36BC0&PID_0001",
            r"USB\VID_36BC&PID_00010",
            r"USB\VID_36BC&PID_2001\SERIAL_ID",
            r"ROOT\VID_36BC&PID_0001",
            r"USB\A&VID_36BC&PID_0001",
        ]);
        let mut found = Vec::new();
        collect_presence(&fixture, &mut found);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].vid, found[0].pid), (0x36bc, 0x0001));
        assert_eq!((found[1].vid, found[1].pid), (0x36bc, 0x2001));
        assert!(found.iter().all(|device| device.label.contains("por confirmar")));
        assert!(found.iter().all(|device| !device.label.contains("36BC")));
    }

    #[test]
    fn malformed_and_instance_paths_are_not_product_presence() {
        for id in [
            r"USB\VID_36BC&PID_0001\PRIVATE", r"USB\VID_36B&PID_0001",
            r"USB\VID_36BC&PID_0001x", r"USB\PID_0001&VID_36BC",
            r"HID\VID_36BC&PID_0001&", r"HID\VID_36BC&PID_0001&REV_!",
            r"USB\VID_36BF&PID_0001"
        ] {
            let mut found = Vec::new();
            collect_presence(&multi_sz(&[id]), &mut found);
            assert!(found.is_empty(), "{id}");
        }
        let mut words = multi_sz(&[""]);
        words.extend(multi_sz(&[r"USB\VID_36BC&PID_2001"]));
        let mut found = Vec::new();
        collect_presence(&words, &mut found);
        assert!(found.is_empty());
    }

    #[test]
    fn executable_matching_is_exact_case_insensitive_and_path_free() {
        assert!(matches_executable("Game.EXE", "game.exe"));
        assert!(matches_executable("Áudio.exe", "áudio.EXE"));
        assert!(matches_executable("My Game.exe", "my game.exe"));
        assert!(!matches_executable("Game.exe", "NewGame.exe"));
        assert!(!matches_executable("Game.exe", r"C:\Game.exe"));
        assert!(!matches_executable(r"C:\Game.exe", r"C:\Game.exe"));
        assert!(!matches_executable("*.exe", "*.exe"));
        assert!(!matches_executable("game", "game"));
        assert!(!matches_executable("Game.exe ", "Game.exe "));
        assert!(!matches_executable("straße.exe", "strasse.exe"));
    }

    #[test]
    fn opt_in_debounce_repeats_only_after_stable_transition() {
        let rules = vec!["Game.exe".to_owned(), "Editor.exe".to_owned()];
        let mut state = AppMatchDebounce::default();
        for _ in 0..4 {
            assert_eq!(state.observe(false, Some("game.exe"), &rules), None);
        }
        assert_eq!(state.observe(true, Some("game.exe"), &rules), None);
        assert_eq!(state.observe(true, Some("GAME.EXE"), &rules).as_deref(), Some("Game.exe"));
        assert_eq!(state.observe(true, Some("game.exe"), &rules), None);
        assert_eq!(state.observe(true, None, &rules), None);
        assert_eq!(state.observe(true, Some("game.exe"), &rules), None);
        assert_eq!(state.observe(true, Some("editor.exe"), &rules), None);
        assert_eq!(state.observe(true, Some("Editor.EXE"), &rules).as_deref(), Some("Editor.exe"));
        assert_eq!(state.observe(true, Some("Another.exe"), &rules), None);
        assert_eq!(state.observe(true, Some("Another.exe"), &rules), None);
        assert_eq!(state.observe(true, Some("editor.exe"), &rules), None);
        assert_eq!(state.observe(true, Some("editor.exe"), &rules).as_deref(), Some("Editor.exe"));
    }

    #[test]
    fn flicker_and_ambiguous_rules_do_not_emit() {
        let rules = vec!["one.exe".to_owned(), "two.exe".to_owned()];
        let mut state = AppMatchDebounce::default();
        for i in 0..20 {
            assert_eq!(state.observe(true, Some(if i % 2 == 0 {"one.exe"} else {"two.exe"}), &rules), None);
        }
        let ambiguous = vec!["one.exe".to_owned(), "ONE.EXE".to_owned()];
        for _ in 0..4 {
            assert_eq!(state.observe(true, Some("one.exe"), &ambiguous), None);
        }
        assert_eq!(state.observe(true, Some("one.exe"), &rules), None);
        assert_eq!(state.observe(true, Some("one.exe"), &rules).as_deref(), Some("one.exe"));
    }

    #[test]
    fn verified_battery_hysteresis_unknown_and_simulation_are_independent() {
        let mut state = BatteryAlertState::new(20, 5).unwrap();
        assert_eq!(state.observe(BatterySample::Unknown, true), None);
        assert_eq!(state.observe(BatterySample::Verified(101), true), None);
        assert_eq!(state.observe(BatterySample::Verified(20), false), None);
        assert_eq!(state.observe(BatterySample::Verified(20), true), Some(BatteryAlert{percent:20, simulated:false}));
        assert_eq!(state.observe(BatterySample::Unknown, true), None);
        assert_eq!(state.observe(BatterySample::Verified(19), true), None);
        assert_eq!(state.observe(BatterySample::Verified(24), true), None);
        assert_eq!(state.observe(BatterySample::Simulated(12), true), Some(BatteryAlert{percent:12, simulated:true}));
        assert_eq!(state.observe(BatterySample::Simulated(12), true), None);
        assert_eq!(state.observe(BatterySample::Verified(18), true), None);
        assert_eq!(state.observe(BatterySample::Verified(25), true), None);
        assert_eq!(state.observe(BatterySample::Verified(17), true), Some(BatteryAlert{percent:17, simulated:false}));
        assert_eq!(state.observe(BatterySample::Simulated(0), true), None);
        assert_eq!(state.observe(BatterySample::Simulated(0), false), None);
        assert_eq!(state.observe(BatterySample::Simulated(0), true), Some(BatteryAlert{percent:0, simulated:true}));
        assert!(BatteryAlertState::new(99, 2).is_err());
        assert!(BatteryAlertState::new(0, 5).is_err());
        assert!(BatteryAlertState::new(20, 0).is_err());
    }
}

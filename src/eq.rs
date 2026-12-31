//! Pure, offline headphone EQ model and P911 payload codecs.
//! No HID handle, system audio, networking, or implicit write path.
//!
//! Protocol facts were independently derived from the public Adjust Pro bundle
//! main.893cac2bcbcde67a.js (SHA-256 3311bcea9f23e3426cc4343b2275570e003e827c087756d75e3710f18303920f).
//! EQ implementation anchors: 86150 (enums), 91735 (read), 119147 (write),
//! 149705 (commands), 258766 (stock profiles), 5782800 (share code).
//! Cross-check: https://github.com/losnoco/ajuste/blob/master/FINDINGS.md
//! (sections 5-7, external hardware observations, not local validation).
//! Important: the rate designated 44k in this protocol is calculated at 44,000 Hz,
//! not 44,100 Hz. Save and live modes differ; opening/editing this model never
//! generates hardware effects. Encoders return inert payload bytes without report ID.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};

const EQ: u8 = 0xA7;
const SET_SETTINGS: u8 = 0x01;
const SET_COEFF: u8 = 0x02;
const COMMIT: u8 = 0x03;
const GET_SETTINGS: u8 = 0x04;
const GET_COEFF: u8 = 0x05;
const SELECT_SLOT: u8 = 0x07;
const SAVE_MODE: u8 = 2;
const LIVE_MODE: u8 = 1;
const PAYLOAD_LEN: usize = 63;
pub const MAX_BANDS: usize = 5;
pub const MIN_FREQ_HZ: u16 = 20;
pub const MAX_FREQ_HZ: u16 = 20_000;
pub const MAX_GAIN_DB: f32 = 10.0;
pub const MIN_Q: f32 = 0.5;
pub const MAX_Q: f32 = 10.0;
pub const MAX_NAME_BYTES: usize = 128;
pub const SAMPLE_RATES: [(u8, u32); 3] = [(1, 44_000), (2, 48_000), (4, 96_000)];

const FACTORY_UIDS: [&str; 3] = [
    "7d1401c3-fcbc-6c29-a2t2-eba4ae4d6bd8",
    "7d1401c3-fcbc-4c29-a212-eba4ae4d6bd8",
    "61a47fd7-2d55-4d25-96cc-f7935f93eea3",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EqFilter {
    Peak,
    LowShelf,
    HighShelf,
}

impl EqFilter {
    pub fn protocol_id(&self) -> u8 {
        match self {
            Self::Peak => 0,
            Self::LowShelf => 1,
            Self::HighShelf => 2,
        }
    }

    pub fn from_protocol_id(id: u8) -> Result<Self, String> {
        match id {
            0 => Ok(Self::Peak),
            1 => Ok(Self::LowShelf),
            2 => Ok(Self::HighShelf),
            // Other P911 IDs exist, but are not exposed by the headphone editor.
            // Never silently reinterpret or rewrite an unsupported stored filter.
            _ => Err(format!("Unsupported headphone EQ filter type {id}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqBand {
    pub filter: EqFilter,
    pub freq_hz: u16,
    pub gain_db: f32,
    pub q: f32,
}

impl EqBand {
    pub fn validate(&self) -> Result<(), String> {
        if !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(&self.freq_hz) {
            return Err("Band frequency must be within 20–20000 Hz".into());
        }
        if !self.gain_db.is_finite() || self.gain_db.abs() > MAX_GAIN_DB {
            return Err("Band gain must be finite and within ±10 dB".into());
        }
        if !self.q.is_finite() || !(MIN_Q..=MAX_Q).contains(&self.q) {
            return Err("Band Q must be finite and within 0.5–10".into());
        }
        Ok(())
    }

    /// The five normalized biquad coefficients in P911 order:
    /// b0, b1, b2, a1, a2. a0 is always 1.
    pub fn coefficients(&self, rate_id: u8) -> Result<[f32; 5], String> {
        self.validate()?;
        let fs = sample_rate(rate_id)?;
        Ok(self.normalized(fs)?.map(|x| x as f32))
    }

    // Standard peaking/shelf biquads, using Q rather than shelf slope.
    fn normalized(&self, sample_hz: f64) -> Result<[f64; 5], String> {
        let w = std::f64::consts::TAU * f64::from(self.freq_hz) / sample_hz;
        let (sin, cos) = w.sin_cos();
        let a = 10.0_f64.powf(f64::from(self.gain_db) / 40.0);
        let alpha = sin / (2.0 * f64::from(self.q));
        let shelf = 2.0 * a.sqrt() * alpha;
        let (b, d) = match self.filter {
            EqFilter::Peak => (
                [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
                [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
            ),
            EqFilter::LowShelf => (
                [
                    a * (a + 1.0 - (a - 1.0) * cos + shelf),
                    2.0 * a * (a - 1.0 - (a + 1.0) * cos),
                    a * (a + 1.0 - (a - 1.0) * cos - shelf),
                ],
                [
                    a + 1.0 + (a - 1.0) * cos + shelf,
                    -2.0 * (a - 1.0 + (a + 1.0) * cos),
                    a + 1.0 + (a - 1.0) * cos - shelf,
                ],
            ),
            EqFilter::HighShelf => (
                [
                    a * (a + 1.0 + (a - 1.0) * cos + shelf),
                    -2.0 * a * (a - 1.0 + (a + 1.0) * cos),
                    a * (a + 1.0 + (a - 1.0) * cos - shelf),
                ],
                [
                    a + 1.0 - (a - 1.0) * cos + shelf,
                    2.0 * (a - 1.0 - (a + 1.0) * cos),
                    a + 1.0 - (a - 1.0) * cos - shelf,
                ],
            ),
        };
        let norm = d[0];
        let out = [
            b[0] / norm,
            b[1] / norm,
            b[2] / norm,
            d[1] / norm,
            d[2] / norm,
        ];
        if norm <= 0.0 || !out.iter().all(|v| v.is_finite()) {
            return Err("Invalid EQ coefficients".into());
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: String,
    pub bands: Vec<EqBand>,
}

impl Default for EqPreset {
    fn default() -> Self {
        Self {
            name: "Balance".into(),
            bands: Vec::new(),
        }
    }
}

pub fn factory_presets() -> [EqPreset; 3] {
    [
        EqPreset::default(),
        EqPreset {
            name: "Clarity".into(),
            bands: vec![
                band(EqFilter::LowShelf, 265, -2.3, 0.5),
                band(EqFilter::Peak, 380, 2.2, 1.45),
                band(EqFilter::HighShelf, 1470, 1.2, 1.133),
            ],
        },
        EqPreset {
            name: "Depth".into(),
            bands: vec![
                band(EqFilter::LowShelf, 120, 2.5, 0.975),
                band(EqFilter::Peak, 260, -2.0, 1.75),
            ],
        },
    ]
}

fn band(filter: EqFilter, freq_hz: u16, gain_db: f32, q: f32) -> EqBand {
    EqBand {
        filter,
        freq_hz,
        gain_db,
        q,
    }
}

fn sample_rate(id: u8) -> Result<f64, String> {
    SAMPLE_RATES
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(_, hz)| f64::from(*hz))
        .ok_or_else(|| format!("Unknown headphone EQ rate ID {id}"))
}

impl EqPreset {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty()
            || self.name.len() > MAX_NAME_BYTES
            || self.name.chars().any(|c| c.is_control())
        {
            return Err("Provide a non-empty profile name (up to 128 UTF-8 bytes)".into());
        }
        if self.bands.len() > MAX_BANDS {
            return Err("A headphone EQ profile supports at most five bands".into());
        }
        for band in &self.bands {
            band.validate()?;
        }
        Ok(())
    }

    /// Preview only: combined response of the serial filter chain at 96 kHz,
    /// the site's preview rate, in decibels. No hardware or sound playback.
    pub fn response_db(&self, freq_hz: f32) -> Result<f32, String> {
        self.validate()?;
        if !freq_hz.is_finite() || !(0.0..=f32::from(MAX_FREQ_HZ)).contains(&freq_hz) {
            return Err("Preview frequency must be finite and within 0–20000 Hz".into());
        }
        let w = std::f64::consts::TAU * f64::from(freq_hz) / 96_000.0;
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (w * 2.0).sin_cos();
        let mag = |c: [f64; 3]| (c[0] + c[1] * c1 + c[2] * c2).hypot(c[1] * s1 + c[2] * s2);
        let mut response = 0.0;
        for band in &self.bands {
            let [b0, b1, b2, a1, a2] = band.normalized(96_000.0)?;
            response += 20.0 * (mag([b0, b1, b2]).log10() - mag([1.0, a1, a2]).log10());
        }
        if !response.is_finite() {
            return Err("EQ preview is not finite".into());
        }
        Ok(response as f32)
    }

    pub fn to_share_code(&self) -> Result<String, String> {
        encode_share_code(self)
    }

    pub fn from_share_code(name: &str, code: &str) -> Result<Self, String> {
        decode_share_code(name, code)
    }

    /// The device stores an opaque preset identifier, not the friendly name.
    /// Exact stock presets retain their original ID; custom ones get a stable
    /// ASCII ID derived from their local name and binary parameter representation.
    /// FNV-1a is used solely for an identifier, not for integrity/authentication.
    pub fn preset_uid(&self) -> Result<String, String> {
        self.validate()?;
        for (i, preset) in factory_presets().iter().enumerate() {
            if self == preset {
                return Ok(FACTORY_UIDS[i].into());
            }
        }
        let mut hash = 0xcbf29ce484222325_u64;
        for byte in self
            .name
            .as_bytes()
            .iter()
            .copied()
            .chain(std::iter::once(0))
            .chain(share_bytes(self).into_iter())
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        Ok(format!("scape-local-{hash:016x}"))
    }
}

pub fn factory_name(uid: &str) -> Option<&'static str> {
    FACTORY_UIDS
        .iter()
        .position(|v| *v == uid)
        .map(|i| ["Balance", "Clarity", "Depth"][i])
}

fn validate_slot(slot: u8) -> Result<(), String> {
    if (1..=3).contains(&slot) {
        Ok(())
    } else {
        Err("Only headphone EQ slots 1–3 are writable".into())
    }
}

fn validate_read_slot(slot: u8) -> Result<(), String> {
    // Slots 4/5 are factory fallback reads for slots 2/3 respectively.
    if (1..=5).contains(&slot) {
        Ok(())
    } else {
        Err("EQ read slot must be in 1–5".into())
    }
}

fn valid_index(index: u8) -> Result<(), String> {
    if usize::from(index) < MAX_BANDS {
        Ok(())
    } else {
        Err("EQ band index must be in 0–4".into())
    }
}

fn append_block(out: &mut Vec<u8>, enabled: bool, filter: u8, freq: u16, gain: f32, q: f32) {
    out.extend([u8::from(enabled), filter]);
    out.extend(freq.to_le_bytes());
    out.extend(gain.to_le_bytes());
    out.extend(q.to_le_bytes());
}

fn coeff_packet(slot: u8, rate: u8, index: u8, values: [f32; 5]) -> Vec<u8> {
    let mut out = vec![EQ, SET_COEFF, slot, rate, index];
    for value in values {
        out.extend(value.to_le_bytes());
    }
    out
}

/// Explicit save operation: settings, coefficients for every point/rate, and
/// a final commit (mode 2). The caller must enforce connection and consent,
/// await each reply in order, and stop on failure. No I/O is performed here.
pub fn encode_save(slot: u8, preset: &EqPreset) -> Result<Vec<Vec<u8>>, String> {
    encode_mode(slot, preset, SAVE_MODE, &preset.preset_uid()?)
}

/// Explicit live update operation (mode 1), separate from save.
/// An inert packet plan only. The caller must not run this automatically
/// while the user is editing or importing a profile.
pub fn encode_live(slot: u8, preset: &EqPreset) -> Result<Vec<Vec<u8>>, String> {
    encode_mode(slot, preset, LIVE_MODE, &preset.preset_uid()?)
}

/// An explicit save retaining a previously read opaque UID, e.g. for a backup
/// restore. Validate the UID length as bytes (the hardware field is 54 bytes).
pub fn encode_save_with_uid(
    slot: u8,
    preset: &EqPreset,
    uid: &str,
) -> Result<Vec<Vec<u8>>, String> {
    encode_mode(slot, preset, SAVE_MODE, uid)
}

fn encode_mode(slot: u8, preset: &EqPreset, mode: u8, uid: &str) -> Result<Vec<Vec<u8>>, String> {
    validate_slot(slot)?;
    preset.validate()?;
    if uid.is_empty() || uid.len() > PAYLOAD_LEN - 9 || !uid.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Preset identifier must contain 1–54 printable ASCII bytes".into());
    }
    let mut packets = Vec::new();
    let mut settings = vec![EQ, SET_SETTINGS, (slot << 4) | 7];
    if preset.bands.is_empty() {
        // Hardware requires one enabled point even for a flat EQ. A 22 kHz
        // gain-zero dummy outside the editor's range is the stock convention.
        append_block(&mut settings, true, 0, 22_000, 0.0, 0.5);
    } else {
        for band in &preset.bands {
            append_block(
                &mut settings,
                true,
                band.filter.protocol_id(),
                band.freq_hz,
                band.gain_db,
                band.q,
            );
        }
    }
    let n = preset.bands.len().max(1);
    for _ in n..MAX_BANDS {
        append_block(&mut settings, false, 0, 32, 0.0, 0.5);
    }
    debug_assert_eq!(settings.len(), PAYLOAD_LEN);
    packets.push(settings);
    if preset.bands.is_empty() {
        // The observed stock flat profile uses fixed pass-through values:
        // B=[1,a1,a2] and A=[1,a1,a2], so the transfer is unity. Use
        // the factual coefficients from the static trace rather than guessed values.
        let pass = [
            [-1.8620659642666344_f64, 0.8668224138200578_f64],
            [-1.8732044159841226_f64, 0.8772236960156046_f64],
            [-1.935598177861599_f64, 0.9366350765352853_f64],
        ];
        for (i, (rate, _)) in SAMPLE_RATES.iter().enumerate() {
            let a1 = pass[i][0] as f32;
            let a2 = pass[i][1] as f32;
            packets.push(coeff_packet(slot, *rate, 0, [1.0, a1, a2, a1, a2]));
        }
    } else {
        for (index, band) in preset.bands.iter().enumerate() {
            for (rate, _) in SAMPLE_RATES {
                packets.push(coeff_packet(
                    slot,
                    rate,
                    index as u8,
                    band.coefficients(rate)?,
                ));
            }
        }
    }
    let mut commit = vec![EQ, COMMIT, slot, mode];
    commit.extend(0.0_f32.to_le_bytes());
    commit.push(uid.len() as u8);
    commit.extend(uid.as_bytes());
    packets.push(commit);
    Ok(packets)
}

pub fn encode_select_slot(slot: u8) -> Result<Vec<u8>, String> {
    validate_slot(slot)?;
    Ok(vec![EQ, SELECT_SLOT, slot])
}

pub fn encode_get_settings(slot: u8) -> Result<Vec<u8>, String> {
    validate_read_slot(slot)?;
    Ok(vec![EQ, GET_SETTINGS, slot, 0])
}

pub fn encode_get_metadata(slot: u8) -> Result<Vec<u8>, String> {
    validate_read_slot(slot)?;
    Ok(vec![EQ, GET_SETTINGS, slot, 1])
}

pub fn encode_get_coeff(slot: u8, rate: u8, index: u8) -> Result<Vec<u8>, String> {
    validate_read_slot(slot)?;
    sample_rate(rate)?;
    valid_index(index)?;
    Ok(vec![EQ, GET_COEFF, slot, rate, index])
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReadEqSettings {
    pub slot: u8,
    pub sample_mask: u8,
    /// For slots 2/3 the stock app queries the factory copy at slot+2 when
    /// this flag is true. Do not write to either factory copy.
    pub first_point_disabled: bool,
    pub bands: Vec<EqBand>,
    /// Original block indices, including positions after an inactive block.
    pub band_indices: Vec<u8>,
}

impl ReadEqSettings {
    pub fn into_preset(self, name: String) -> Result<EqPreset, String> {
        let preset = EqPreset {
            name,
            bands: self.bands,
        };
        preset.validate()?;
        Ok(preset)
    }
}

fn check_reply(payload: &[u8], cmd: u8, min_len: usize) -> Result<(), String> {
    if payload.len() < min_len
        || payload.len() > PAYLOAD_LEN
        || payload.first() != Some(&EQ)
        || payload.get(1) != Some(&cmd)
    {
        return Err("Invalid headphone EQ response header/length".into());
    }
    Ok(())
}

fn read_f32(buf: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(
        buf[offset..offset + 4]
            .try_into()
            .expect("length proved by parser"),
    )
}

/// Parse the 63-byte data response (not including report ID). The packed byte
/// is slot/rate context, not a status byte. An unassigned slot can return zero.
pub fn parse_settings(payload: &[u8], expected_slot: u8) -> Result<ReadEqSettings, String> {
    validate_read_slot(expected_slot)?;
    check_reply(payload, GET_SETTINGS, PAYLOAD_LEN)?;
    let packed = payload[2];
    let actual_slot = packed >> 4;
    let mask = packed & 15;
    if (actual_slot != expected_slot && packed != 0) || mask & !7 != 0 {
        return Err("EQ settings reply belongs to a different slot/rate".into());
    }
    let mut result = ReadEqSettings {
        slot: expected_slot,
        sample_mask: mask,
        first_point_disabled: payload[3] == 0,
        bands: Vec::new(),
        band_indices: Vec::new(),
    };
    let mut flat_dummy = false;
    for i in 0..MAX_BANDS {
        let j = 3 + i * 12;
        match payload[j] {
            0 => continue, // Ignore undefined contents of inactive blocks.
            1 => (),
            _ => return Err("Invalid EQ band enable byte".into()),
        }
        if packed == 0 || mask == 0 {
            return Err("Enabled band in an unassigned EQ slot".into());
        }
        let filter = EqFilter::from_protocol_id(payload[j + 1])?;
        let freq = u16::from_le_bytes([payload[j + 2], payload[j + 3]]);
        let gain = read_f32(payload, j + 4);
        let q = read_f32(payload, j + 8);
        if i == 0 && freq == 22_000 && filter == EqFilter::Peak && gain == 0.0 && q == 0.5 {
            flat_dummy = true;
            continue;
        }
        let band = EqBand {
            filter,
            freq_hz: freq,
            gain_db: gain,
            q,
        };
        band.validate()?;
        result.bands.push(band);
        result.band_indices.push(i as u8);
    }
    if flat_dummy && !result.bands.is_empty() {
        return Err("Flat marker mixed with normal EQ bands".into());
    }
    Ok(result)
}

/// Metadata is an opaque UID. Empty data is retained as an empty string.
pub fn parse_metadata(payload: &[u8], expected_slot: u8) -> Result<String, String> {
    validate_read_slot(expected_slot)?;
    check_reply(payload, GET_SETTINGS, 4)?;
    if payload[2] != expected_slot {
        return Err("EQ metadata reply belongs to a different slot".into());
    }
    let length = usize::from(payload[3]);
    let bytes = payload
        .get(4..4 + length)
        .ok_or("Truncated EQ preset identifier")?;
    let uid = std::str::from_utf8(bytes).map_err(|_| "Invalid UTF-8 EQ preset identifier")?;
    if uid.chars().any(|c| c.is_control()) {
        return Err("Invalid control character in EQ preset identifier".into());
    }
    Ok(uid.to_owned())
}

/// Coefficients reply echoes slot/rate/index after the status byte. Accept
/// only the expected context, status zero and finite values.
pub fn parse_coeff(payload: &[u8], slot: u8, rate: u8, index: u8) -> Result<[f32; 5], String> {
    validate_read_slot(slot)?;
    sample_rate(rate)?;
    valid_index(index)?;
    check_reply(payload, GET_COEFF, 26)?;
    if payload[2] != 0 || payload[3..6] != [slot, rate, index] {
        return Err("EQ coefficient reply status or context mismatch".into());
    }
    let out = std::array::from_fn(|i| read_f32(payload, 6 + 4 * i));
    if out.iter().all(|v: &f32| v.is_finite()) {
        Ok(out)
    } else {
        Err("Non-finite EQ coefficient in device response".into())
    }
}


/// Separate catalog of supplied configuration data; validation and decoding
/// stay in this module and use the exact same import path as before.
#[path = "community_eq_data.rs"]
mod community_eq_data;
pub use community_eq_data::COMMUNITY_EQ_NAMES;
use community_eq_data::COMMUNITY_EQ_CODES;

/// Decode a community share with the same strict checks as a normal import.
/// Invalid indices or a future corrupt catalog entry are rejected rather than
/// loading a different preset. No I/O, profile persistence or hardware access.
pub fn community_preset(index: usize) -> Result<EqPreset, String> {
    let name = COMMUNITY_EQ_NAMES.get(index)
        .ok_or("Predefinição EQ da comunidade inválida.")?;
    let code = COMMUNITY_EQ_CODES.get(index)
        .ok_or("Predefinição EQ da comunidade inválida.")?;
    decode_share_code(name, code)
}

// Adjust Pro share codes encode only band parameters, not a name or the
// sample-specific coefficients. Four reserved bytes per point are zero.
const SHARE_RECORD_LEN: usize = 15;

fn share_bytes(preset: &EqPreset) -> Vec<u8> {
    let mut out = vec![1, preset.bands.len() as u8];
    for band in &preset.bands {
        out.push(band.filter.protocol_id());
        out.extend(band.gain_db.to_le_bytes());
        out.extend(band.q.to_le_bytes());
        out.extend(band.freq_hz.to_le_bytes());
        out.extend([0; 4]);
    }
    let check = out.iter().fold(0_u8, |a, b| a ^ b);
    out.push(check);
    out
}

pub fn encode_share_code(preset: &EqPreset) -> Result<String, String> {
    preset.validate()?;
    Ok(STANDARD.encode(share_bytes(preset)))
}

pub fn decode_share_code(name: &str, code: &str) -> Result<EqPreset, String> {
    let code = code.trim();
    let max_code_len = (3 + SHARE_RECORD_LEN * MAX_BANDS).div_ceil(3) * 4;
    if code.len() > max_code_len {
        return Err("EQ share code exceeds supported maximum length".into());
    }
    let bytes = STANDARD
        .decode(code)
        .map_err(|_| "Invalid Base64 EQ share code")?;
    if bytes.len() < 3 || bytes[0] != 1 {
        return Err("Unsupported EQ share code version or truncated header".into());
    }
    let count = usize::from(bytes[1]);
    if count > MAX_BANDS || bytes.len() != 3 + SHARE_RECORD_LEN * count {
        return Err("EQ share code has the wrong length or band count".into());
    }
    if bytes.iter().fold(0_u8, |a, b| a ^ b) != 0 {
        return Err("EQ share code checksum mismatch".into());
    }
    let mut preset = EqPreset {
        name: name.into(),
        bands: Vec::with_capacity(count),
    };
    for block in bytes[2..bytes.len() - 1].chunks_exact(SHARE_RECORD_LEN) {
        if block[11..15] != [0; 4] {
            return Err("Unsupported reserved data in EQ share code".into());
        }
        let filter = EqFilter::from_protocol_id(block[0])?;
        let gain = read_f32(block, 1);
        let q = read_f32(block, 5);
        let freq = u16::from_le_bytes([block[9], block[10]]);
        preset.bands.push(EqBand {
            filter,
            freq_hz: freq,
            gain_db: gain,
            q,
        });
    }
    preset.validate()?;
    Ok(preset)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(band: EqBand) -> EqPreset {
        EqPreset {
            name: "User EQ".into(),
            bands: vec![band],
        }
    }

    #[test]
    fn stock_profiles_and_limits() {
        let all = factory_presets();
        assert_eq!(all.map(|p| p.bands.len()), [0, 3, 2]);
        for (i, preset) in factory_presets().iter().enumerate() {
            assert!(preset.validate().is_ok());
            assert_eq!(preset.preset_uid().unwrap(), FACTORY_UIDS[i]);
            assert_eq!(factory_name(FACTORY_UIDS[i]), Some(preset.name.as_str()));
        }
        for invalid in [
            band(EqFilter::Peak, 19, 0.0, 1.0),
            band(EqFilter::Peak, 20_001, 0.0, 1.0),
            band(EqFilter::Peak, 100, f32::NAN, 1.0),
            band(EqFilter::Peak, 100, 10.01, 1.0),
            band(EqFilter::Peak, 100, 0.0, f32::INFINITY),
            band(EqFilter::Peak, 100, 0.0, 0.49),
            band(EqFilter::Peak, 100, 0.0, 10.01),
        ] {
            assert!(profile(invalid).validate().is_err());
        }
        let mut p = EqPreset::default();
        p.name = " ".into();
        assert!(p.validate().is_err());
        p.name = "x".repeat(129);
        assert!(p.validate().is_err());
        p.name = "Exemplo".into();
        p.bands = vec![band(EqFilter::Peak, 500, 0.0, 1.0); 6];
        assert!(p.validate().is_err());
    }

    #[test]
    fn preview_math() {
        let flat = EqPreset::default();
        for f in [0.0, 20.0, 1000.0, 20_000.0] {
            assert_eq!(flat.response_db(f).unwrap(), 0.0);
        }
        let p = profile(band(EqFilter::Peak, 1000, 6.0, 2.0));
        assert!((p.response_db(1000.0).unwrap() - 6.0).abs() < 0.001);
        let q = profile(band(EqFilter::LowShelf, 500, -5.0, 0.7));
        assert!((q.response_db(0.0).unwrap() + 5.0).abs() < 0.001);
        let r = profile(band(EqFilter::HighShelf, 500, 4.0, 0.7));
        assert!((r.response_db(20_000.0).unwrap() - 4.0).abs() < 0.01);
        let mut double = p.clone();
        double.bands.push(p.bands[0].clone());
        assert!((double.response_db(1000.0).unwrap() - 12.0).abs() < 0.001);
        assert!(p.response_db(-1.0).is_err());
        assert!(p.response_db(f32::NAN).is_err());
    }

    #[test]
    fn coefficient_stock_reference() {
        let all = factory_presets();
        let b = &all[1].bands[0];
        let ref44 = [
            0.9950909615,
            -1.9209121466,
            0.9270267487,
            -1.9207295179,
            0.9223003983,
        ];
        let c = b.coefficients(1).unwrap();
        // Compare all five coefficients to the observed stock reference.

        for i in 0..5 {
            assert!((c[i] - ref44[i]).abs() < 3e-7);
        }
        assert!(b.coefficients(0).is_err());
        for filt in [EqFilter::Peak, EqFilter::LowShelf, EqFilter::HighShelf] {
            for (id, _) in SAMPLE_RATES {
                let v = band(filt.clone(), 150, 0.0, 0.7).coefficients(id).unwrap();
                assert!((v[0] - 1.0).abs() < 1e-6);
                assert!((v[1] - v[3]).abs() < 1e-6);
                assert!((v[2] - v[4]).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn flat_packet_plan() {
        let packets = encode_save(1, &EqPreset::default()).unwrap();
        assert_eq!(packets.len(), 5);
        assert_eq!(packets[0].len(), 63);
        assert_eq!(
            &packets[0][..7],
            &[EQ, SET_SETTINGS, 0x17, 1, 0, 0xf0, 0x55]
        );
        assert_eq!(read_f32(&packets[0], 7), 0.0);
        assert_eq!(read_f32(&packets[0], 11), 0.5);
        for j in [15, 27, 39, 51] {
            assert_eq!(&packets[0][j..j + 4], &[0, 0, 32, 0]);
        }
        for (i, id) in [1, 2, 4].into_iter().enumerate() {
            let p = &packets[i + 1];
            assert_eq!(p.len(), 25);
            assert_eq!(&p[..5], &[EQ, SET_COEFF, 1, id, 0]);
            assert_eq!(read_f32(p, 5), 1.0);
            assert_eq!(read_f32(p, 9), read_f32(p, 17));
            assert_eq!(read_f32(p, 13), read_f32(p, 21));
        }
        let commit = &packets[4];
        assert_eq!(&commit[..8], &[EQ, COMMIT, 1, 2, 0, 0, 0, 0]);
        assert_eq!(usize::from(commit[8]), FACTORY_UIDS[0].len());
        assert_eq!(&commit[9..], FACTORY_UIDS[0].as_bytes());
        assert_eq!(encode_live(1, &EqPreset::default()).unwrap()[4][3], 1);
        assert!(encode_save(0, &EqPreset::default()).is_err());
        assert!(encode_save(4, &EqPreset::default()).is_err());
    }

    #[test]
    fn multi_band_plan_and_settings_roundtrip() {
        let p = factory_presets()[1].clone();
        let payloads = encode_save(2, &p).unwrap();
        assert_eq!(payloads.len(), 11);
        assert!(!payloads.iter().any(|p| p.len() > 63));
        for (i, c) in payloads[1..10].iter().enumerate() {
            assert_eq!(
                &c[..5],
                &[EQ, SET_COEFF, 2, [1, 2, 4][i % 3], (i / 3) as u8]
            );
        }
        let mut reply = payloads[0].clone();
        reply[1] = GET_SETTINGS;
        let read = parse_settings(&reply, 2).unwrap();
        assert_eq!(read.bands, p.bands);
        assert_eq!(read.band_indices, vec![0, 1, 2]);
        assert!(!read.first_point_disabled);
        assert!(parse_settings(&reply, 1).is_err());
        assert!(parse_settings(&reply[..62], 2).is_err());
        let mut empty = encode_save(2, &EqPreset::default()).unwrap()[0].clone();
        empty[1] = GET_SETTINGS;
        assert!(parse_settings(&empty, 2).unwrap().bands.is_empty());
        empty[3] = 0;
        assert!(parse_settings(&empty, 2).unwrap().first_point_disabled);
        assert_eq!(encode_get_settings(4).unwrap(), [EQ, GET_SETTINGS, 4, 0]);
        assert_eq!(encode_get_metadata(3).unwrap(), [EQ, GET_SETTINGS, 3, 1]);
        assert_eq!(encode_select_slot(3).unwrap(), [EQ, SELECT_SLOT, 3]);
        assert!(encode_select_slot(4).is_err());
    }

    #[test]
    fn read_parsers_reject_unknown_or_mismatched() {
        let mut p = encode_save(1, &factory_presets()[2]).unwrap()[0].clone();
        p[1] = GET_SETTINGS;
        p[4] = 6;
        assert!(parse_settings(&p, 1).is_err()); // unsupported hardware band
        p[4] = 1;
        p[7..11].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(parse_settings(&p, 1).is_err());
        let meta = [EQ, GET_SETTINGS, 2, 3, b'a', b'b', b'c'];
        assert_eq!(parse_metadata(&meta, 2).unwrap(), "abc");
        assert!(parse_metadata(&meta, 3).is_err());
        assert!(parse_metadata(&meta[..6], 2).is_err());
        let req = encode_get_coeff(2, 4, 0).unwrap();
        assert_eq!(&req, &[EQ, GET_COEFF, 2, 4, 0]);
        let mut reply = vec![EQ, GET_COEFF, 0, 2, 4, 0];
        for v in [1.0_f32, -1.2, 0.8, -1.3, 0.9] {
            reply.extend(v.to_le_bytes());
        }
        assert_eq!(
            parse_coeff(&reply, 2, 4, 0).unwrap(),
            [1.0, -1.2, 0.8, -1.3, 0.9]
        );
        assert!(parse_coeff(&reply, 2, 2, 0).is_err());
        reply[2] = 1;
        assert!(parse_coeff(&reply, 2, 4, 0).is_err());
        assert!(encode_get_coeff(2, 4, 5).is_err());
    }

    #[test]
    fn uid_and_share_code() {
        let all = factory_presets();
        assert_eq!(all[0].to_share_code().unwrap(), "AQAB");
        for p in &all {
            let code = p.to_share_code().unwrap();
            assert_eq!(EqPreset::from_share_code(&p.name, &code).unwrap(), *p);
        }
        let mut custom = all[1].clone();
        custom.name = "Personalizado".into();
        let id = custom.preset_uid().unwrap();
        assert_eq!(id, custom.preset_uid().unwrap());
        assert_ne!(id, FACTORY_UIDS[1]);
        custom.bands[0].gain_db = 0.0;
        assert_ne!(id, custom.preset_uid().unwrap());
        assert!(encode_save_with_uid(2, &custom, &"x".repeat(55)).is_err());
        assert!(encode_save_with_uid(2, &custom, "á").is_err());
        assert_eq!(
            encode_save_with_uid(2, &custom, "saved-id")
                .unwrap()
                .last()
                .unwrap()[9..],
            b"saved-id"[..]
        );
    }


    #[test]
    fn community_eq_shares_are_exact_and_roundtrip_without_quantisation() {
        // Independent expected records decoded from the nine user-supplied
        // Base64 values: (filter ID, frequency Hz, gain f32 bits, Q f32 bits).
        let expected: &[&[(u8,u16,u32,u32)]] = &[
            // Curva Harman
            &[(0, 900, 0x40400000, 0x3f800000), (0, 4500, 0x40800000, 0x40800000)],
            // Balanced
            &[(0, 700, 0x40e66666, 0x3f19999a), (2, 15000, 0xc0a66666, 0x3fa66666), (0, 3000, 0xc09ccccd, 0x3f000000), (0, 118, 0x40266666, 0x40c9999a), (0, 300, 0xc0b66666, 0x3f333333)],
            // Bright
            &[(0, 700, 0x40e66666, 0x3f19999a), (0, 5000, 0x41200000, 0x41066666), (0, 3000, 0xc09ccccd, 0x3f000000), (0, 118, 0x40266666, 0x40c9999a), (0, 300, 0xc0b66666, 0x3f333333)],
            // Bass Boosted
            &[(0, 700, 0x40e66666, 0x3f19999a), (0, 5000, 0x41200000, 0x41066666), (0, 3000, 0xc09ccccd, 0x3f000000), (1, 140, 0x408ccccd, 0x3f8ccccd), (0, 300, 0xc0a66666, 0x3f333333)],
            // GadgetryTech
            &[(0, 720, 0x40400000, 0x3f333333), (0, 2900, 0xc0400000, 0x40200000), (1, 100, 0x40000000, 0x3f333333), (0, 120, 0x40400000, 0x40800000), (0, 270, 0xc0000000, 0x3f000000)],
            // Full-Body Gaming & Music
            &[(1, 483, 0x3f4ccccd, 0x3f79999a), (0, 1274, 0x40933333, 0x3f000000), (0, 30, 0x3ff33333, 0x3f333333), (0, 62, 0x404ccccd, 0x3f333333), (0, 11487, 0x40c66666, 0x3f000000)],
            // Harman 2018
            &[(0, 200, 0xc059999a, 0x3f8ccccd), (0, 710, 0x40833333, 0x3f99999a), (0, 2800, 0xc0a66666, 0x3fd9999a), (0, 4700, 0x41200000, 0x40400000), (0, 7900, 0xc0800000, 0x3f8ccccd)],
            // Fun/V-Shape
            &[(0, 32, 0x40000000, 0x3f4ccccd), (0, 210, 0xc04ccccd, 0x3fb33333), (0, 790, 0x40466666, 0x3fd9999a), (0, 2800, 0xc0400000, 0x3fa66666), (0, 4600, 0x410b3333, 0x402ccccd)],
            // FPS Competitivo
            &[(0, 9018, 0xc089999a, 0x40b224dd), (0, 2996, 0xc0066666, 0x3ff66666), (0, 743, 0x40117109, 0x3fa56042), (0, 11081, 0xc0133333, 0x40566666), (0, 4845, 0x40133333, 0x408ea7f0)],
        ];
        assert_eq!(COMMUNITY_EQ_NAMES.len(),9);
        assert_eq!(COMMUNITY_EQ_CODES.len(),expected.len());
        let names = COMMUNITY_EQ_NAMES.iter().copied().collect::<std::collections::BTreeSet<_>>();
        assert_eq!(names.len(),9);
        assert_eq!(COMMUNITY_EQ_NAMES, &[
            "Curva Harman",
            "Balanced",
            "Bright",
            "Bass Boosted",
            "GadgetryTech",
            "Full-Body Gaming & Music",
            "Harman 2018",
            "Fun/V-Shape",
            "FPS Competitivo",
        ]);
        let mut band_count=0;
        for (i,bands) in expected.iter().enumerate() {
            let preset=community_preset(i).expect("exact community share must be supported");
            assert_eq!(preset.name,COMMUNITY_EQ_NAMES[i]);
            assert_eq!(preset.bands.len(),bands.len());
            band_count+=bands.len();
            for (record,wanted) in preset.bands.iter().zip(bands.iter()) {
                assert_eq!(
                    (record.filter.protocol_id(),record.freq_hz,record.gain_db.to_bits(),record.q.to_bits()),
                    *wanted,
                    "{}: {}",COMMUNITY_EQ_NAMES[i],record.freq_hz
                );
                // The native edit field must be able to display all meaningful
                // digits, including the non-tenth-dB FPS value from the share.
                assert_eq!(record.gain_db.to_string().parse::<f32>().unwrap().to_bits(),record.gain_db.to_bits());
                assert_eq!(record.q.to_string().parse::<f32>().unwrap().to_bits(),record.q.to_bits());
            }
            assert_eq!(preset.to_share_code().unwrap(),COMMUNITY_EQ_CODES[i]);
            // All stored filters also have finite, valid preview coefficients
            // for the existing three supported sample rates.
            for band in &preset.bands {
                for (rate,_) in SAMPLE_RATES {
                    assert!(band.coefficients(rate).unwrap().iter().all(|v|v.is_finite()));
                }
            }
        }
        assert_eq!(band_count,42);
        assert!(community_preset(COMMUNITY_EQ_NAMES.len()).is_err());
        assert!(community_preset(usize::MAX).is_err());
    }

    #[test]
    fn malformed_share_code_is_rejected() {
        let p = factory_presets()[1].clone();
        let bytes = share_bytes(&p);
        assert!(decode_share_code("X", "not base64").is_err());
        assert!(decode_share_code("X", "").is_err());
        let mut bad = bytes.clone();
        bad[3] ^= 0x80; // wrong checksum
        assert!(decode_share_code("X", &STANDARD.encode(&bad)).is_err());
        let mut bad = bytes.clone();
        bad[13] = 1; // reserved field
        fix_checksum(&mut bad);
        assert!(decode_share_code("X", &STANDARD.encode(&bad)).is_err());
        let mut bad = bytes.clone();
        bad[3..7].copy_from_slice(&f32::NAN.to_le_bytes());
        fix_checksum(&mut bad);
        assert!(decode_share_code("X", &STANDARD.encode(&bad)).is_err());
        let mut bad = bytes.clone();
        bad[2] = 9;
        fix_checksum(&mut bad);
        assert!(decode_share_code("X", &STANDARD.encode(&bad)).is_err());
        let mut bad = bytes.clone();
        bad[1] = 7;
        fix_checksum(&mut bad);
        assert!(decode_share_code("X", &STANDARD.encode(&bad)).is_err());
        assert!(decode_share_code("X", &STANDARD.encode(&bytes[..bytes.len() - 1])).is_err());
    }
    fn fix_checksum(b: &mut [u8]) {
        let n = b.len() - 1;
        b[n] = b[..n].iter().fold(0, |a, v| a ^ v);
    }
}

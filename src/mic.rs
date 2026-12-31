//! Fractal Scape microphone settings and verified status fields.
//!
//! Pure protocol parsing and encoding; never opens audio endpoints or HID devices.
//! Protocol evidence: public Adjust Pro bundle main.893cac2bcbcde67a.js and the
//! independent hardware validation at https://github.com/losnoco/ajuste/blob/master/FINDINGS.md
//! (§5, §6 and §9). Hardware observations take precedence over inverted boom/mute
//! labels in the minified bundle. No testing on the user's actual device yet.

pub const HEADSET_STATUS_REQUEST: [u8; 2] = [0xF1, 0x21];
pub const DONGLE_STATUS_REQUEST: [u8; 2] = [0x11, 0x21];

const SIDETONE: u8 = 0x34;
const ENC: u8 = 0x36;

/// Desired settings only; a default is not an observation of the device.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MicSettings {
    pub sidetone_enabled: bool,
    pub sidetone_percent: u8,
    pub noise_cancellation: bool,
}

impl Default for MicSettings {
    fn default() -> Self {
        Self {
            sidetone_enabled: false,
            sidetone_percent: 0,
            noise_cancellation: false,
        }
    }
}

/// Fields observed in an accepted state reply. Missing, unsupported or
/// ambiguous values are not guessed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeadsetStatus {
    pub battery_percent: Option<u8>,
    /// Neither a radio disconnection nor the observed battery voltage proves
    /// that the headset is charging. No verified charging field is available.
    pub charging: Option<bool>,
    /// Valid headset response, or the dongle's current radio connection flag.
    pub connected: Option<bool>,
    /// Radio connection bit (false is normal for direct USB).
    pub wireless_connected: Option<bool>,
    pub boom_connected: Option<bool>,
    pub muted: Option<bool>,
    pub noise_cancellation: Option<bool>,
    pub sidetone_enabled: Option<bool>,
    pub sidetone_raw: Option<u8>,
    pub sidetone_percent: Option<u8>,
    pub active_eq_slot: Option<u8>,
    /// Selected RGB slot on/off, not proof that the LEDs emit light.
    pub lights_enabled: Option<bool>,
}

fn bit(value: u8) -> Option<bool> {
    match value {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// The public slider uses ten-percentage-point increments. The hardware
/// reference describes raw 0 and 55..100 (steps of five) and a zero-band
/// transition at raw 50 during volume changes. Other raw values are retained
/// by the status parser but deliberately have no percentage mapping.
pub fn sidetone_percent(raw: u8) -> Option<u8> {
    match raw {
        0 | 50 => Some(0),
        55..=100 if raw % 5 == 0 => Some((raw - 50) * 2),
        _ => None,
    }
}

/// Decode a response payload, excluding the HID report ID but including
/// family, command and status bytes. Accept the short dongle-only state reply
/// without inferring any headset settings. The caller must fetch a fresh F1 21
/// state before mic changes. Tail fields outside confirmed findings are ignored.
pub fn parse_status(payload: &[u8]) -> Result<HeadsetStatus, String> {
    if payload.len() < 3 || payload.len() > 63 {
        return Err("Invalid state payload length.".into());
    }
    if payload[1] != 0x21 || !matches!(payload[0], 0xF1 | 0x11) {
        return Err("Not a Scape state response.".into());
    }
    if payload[2] != 0 {
        return Err(format!(
            "State response reported error 0x{:02X}.",
            payload[2]
        ));
    }
    if payload[0] == 0x11 {
        let radio = bit(*payload.get(3).ok_or("Truncated dongle state.")?);
        return Ok(HeadsetStatus {
            connected: radio,
            wireless_connected: radio,
            ..HeadsetStatus::default()
        });
    }
    if payload.len() < 21 {
        return Err("Truncated headset state.".into());
    }

    let raw = payload[16];
    Ok(HeadsetStatus {
        battery_percent: (payload[14] <= 100).then_some(payload[14]),
        charging: None,
        connected: Some(true),
        wireless_connected: bit(payload[18]),
        boom_connected: bit(payload[3]),
        muted: bit(payload[4]),
        noise_cancellation: bit(payload[19]),
        sidetone_enabled: bit(payload[15]),
        sidetone_raw: Some(raw),
        sidetone_percent: sidetone_percent(raw),
        active_eq_slot: (1..=3).contains(&payload[5]).then_some(payload[5]),
        lights_enabled: bit(payload[6]),
    })
}

impl MicSettings {
    pub fn validate(&self) -> Result<(), String> {
        if self.sidetone_percent > 100 || self.sidetone_percent % 10 != 0 {
            return Err("Sidetone must be between 0 and 100% in steps of 10%.".into());
        }
        Ok(())
    }

    /// Compose at most ONE pending change, excluding the HID report ID.
    ///
    /// Call with a freshly read status; after any command, wait for a fresh
    /// state confirming its effect, then compute the next step. A successful
    /// ACK alone is not enough. In particular with relative sidetone commands,
    /// do not retry an uncertain write or precompute a sequence. ENC may lag its
    /// ACK (observed ~70ms over USB); bounded read-only polling is appropriate.
    /// Stop on no progress, unexpected change, disconnection or timeout.
    ///
    /// Switching the slider from raw zero to a nonzero level requires the
    /// public protocol's 50-unit bootstrap step, then another freshly observed
    /// baseline. Relative changes are never taken from an unknown byte/range.
    /// No implicit enabling is performed when both the present and desired
    /// states are disabled; adjust the volume while enabled instead.
    pub fn encode_changes(&self, status: &HeadsetStatus) -> Result<Vec<Vec<u8>>, String> {
        self.validate()?;
        if status.connected != Some(true) {
            return Err("A connected headset and fresh status are required.".into());
        }
        let enabled = status
            .sidetone_enabled
            .ok_or("Sidetone state is unknown.")?;
        let enc = status
            .noise_cancellation
            .ok_or("Microphone noise cancellation state is unknown.")?;
        let volume_change = match status.sidetone_percent {
            Some(percent) if percent <= 100 && percent % 10 == 0 => {
                percent != self.sidetone_percent
            }
            _ => return Err("Sidetone level is unknown; no relative change is safe.".into()),
        };
        let raw = status
            .sidetone_raw
            .filter(|&value| sidetone_percent(value) == status.sidetone_percent)
            .ok_or("An exact sidetone baseline is required.")?;

        if volume_change && !enabled && !self.sidetone_enabled {
            return Err("Enable sidetone before changing its stored level.".into());
        }

        // If enabling was explicitly requested, enable and confirm first.
        if self.sidetone_enabled && !enabled {
            return Ok(vec![vec![0xF1, SIDETONE, 1, 1]]);
        }

        if volume_change {
            // Use raw units, not an arbitrary/clamped approximation. In the
            // zero case, only issue the bootstrap; confirmation determines what
            // the next command (if any) will be. For 0%, the 50 boundary may be
            // represented on the device as raw 50 or normalized raw 0.
            let (op, amount) = if raw == 0 {
                (2, 50)
            } else {
                let target = 50 + self.sidetone_percent / 2;
                if target > raw {
                    (2, target - raw)
                } else {
                    (3, raw - target)
                }
            };
            if amount == 0 || amount > 50 {
                return Err("Unsupported relative sidetone change.".into());
            }
            return Ok(vec![vec![0xF1, SIDETONE, op, amount]]);
        }

        if !self.sidetone_enabled && enabled {
            return Ok(vec![vec![0xF1, SIDETONE, 0, 0]]);
        }
        if enc != self.noise_cancellation {
            return Ok(vec![vec![0xF1, ENC, u8::from(self.noise_cancellation)]]);
        }
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headset_reply() -> Vec<u8> {
        let mut reply = vec![0; 63];
        reply[0..3].copy_from_slice(&[0xF1, 0x21, 0]);
        reply[3] = 1;
        reply[4] = 0;
        reply[5] = 2;
        reply[6] = 1;
        reply[14] = 92;
        reply[15] = 1;
        reply[16] = 75;
        reply[18] = 1;
        reply[19] = 1;
        reply
    }

    fn desired(enabled: bool, level: u8, enc: bool) -> MicSettings {
        MicSettings {
            sidetone_enabled: enabled,
            sidetone_percent: level,
            noise_cancellation: enc,
        }
    }

    fn status(enabled: bool, raw: u8, enc: bool) -> HeadsetStatus {
        let mut data = headset_reply();
        data[15] = u8::from(enabled);
        data[16] = raw;
        data[19] = u8::from(enc);
        parse_status(&data).expect("synthetic status")
    }

    #[test]
    fn confirmed_fields() {
        let first = parse_status(&headset_reply()).unwrap();
        assert_eq!(first.battery_percent, Some(92));
        assert_eq!(first.charging, None);
        assert_eq!(first.connected, Some(true));
        assert_eq!(first.wireless_connected, Some(true));
        assert_eq!(first.boom_connected, Some(true));
        assert_eq!(first.muted, Some(false));
        assert_eq!(first.noise_cancellation, Some(true));
        assert_eq!(first.sidetone_enabled, Some(true));
        assert_eq!(first.sidetone_raw, Some(75));
        assert_eq!(first.sidetone_percent, Some(50));
        assert_eq!(first.active_eq_slot, Some(2));
        assert_eq!(first.lights_enabled, Some(true));

        let mut wired = headset_reply();
        wired[3] = 0;
        wired[4] = 1;
        wired[6] = 0;
        wired[18] = 0;
        let wired = parse_status(&wired).unwrap();
        assert_eq!(wired.connected, Some(true));
        assert_eq!(wired.wireless_connected, Some(false));
        assert_eq!(wired.boom_connected, Some(false));
        assert_eq!(wired.muted, Some(true));
        assert_eq!(wired.lights_enabled, Some(false));
    }

    #[test]
    fn dongle_does_not_invent_headset_data() {
        for radio in [0, 1, 2] {
            let state = parse_status(&[0x11, 0x21, 0, radio]).unwrap();
            assert_eq!(state.connected, bit(radio));
            assert_eq!(state.wireless_connected, bit(radio));
            assert_eq!(state.charging, None);
            assert_eq!(state.battery_percent, None);
            assert_eq!(state.sidetone_percent, None);
            assert!(desired(true, 20, true).encode_changes(&state).is_err());
        }
    }

    #[test]
    fn malformed_and_error_frames_are_refused() {
        for length in 0..21 {
            assert!(parse_status(&headset_reply()[..length]).is_err());
        }
        let mut wrong = headset_reply();
        wrong[2] = 7;
        assert!(parse_status(&wrong).is_err());
        wrong[2] = 0;
        wrong[1] = 0x34;
        assert!(parse_status(&wrong).is_err());
        wrong[1] = 0x21;
        wrong[0] = 0x02;
        assert!(parse_status(&wrong).is_err());
        assert!(parse_status(&[0x11, 0x21, 0]).is_err());
        let mut long = headset_reply();
        long.push(0);
        assert!(parse_status(&long).is_err());
    }

    #[test]
    fn unknown_field_values_are_not_guessed() {
        let mut data = headset_reply();
        for index in [3, 4, 5, 6, 14, 15, 16, 18, 19] {
            data[index] = 255;
        }
        let parsed = parse_status(&data).unwrap();
        assert_eq!(parsed.boom_connected, None);
        assert_eq!(parsed.muted, None);
        assert_eq!(parsed.active_eq_slot, None);
        assert_eq!(parsed.lights_enabled, None);
        assert_eq!(parsed.battery_percent, None);
        assert_eq!(parsed.sidetone_enabled, None);
        assert_eq!(parsed.sidetone_raw, Some(255));
        assert_eq!(parsed.sidetone_percent, None);
        assert_eq!(parsed.wireless_connected, None);
        assert_eq!(parsed.noise_cancellation, None);
    }

    #[test]
    fn sidetone_known_grid_and_transitional_zero() {
        for raw in 0u8..=255 {
            let expected = if raw == 0 || raw == 50 {
                Some(0)
            } else if (55..=100).contains(&raw) && raw % 5 == 0 {
                Some((raw - 50) * 2)
            } else {
                None
            };
            assert_eq!(sidetone_percent(raw), expected);
        }
        for level in 0u8..=255 {
            assert_eq!(
                desired(true, level, false).validate().is_ok(),
                level <= 100 && level % 10 == 0
            );
        }
    }

    #[test]
    fn unchanged_settings_do_not_write() {
        assert_eq!(
            desired(true, 50, true).encode_changes(&status(true, 75, true)),
            Ok(vec![])
        );
        assert_eq!(
            desired(false, 50, true).encode_changes(&status(false, 75, true)),
            Ok(vec![])
        );
        assert_eq!(
            desired(true, 0, false).encode_changes(&status(true, 0, false)),
            Ok(vec![])
        );
        assert_eq!(
            desired(true, 0, false).encode_changes(&status(true, 50, false)),
            Ok(vec![])
        );
    }

    #[test]
    fn enable_adjust_and_enc_are_individual_round_trips() {
        let target = desired(true, 60, true);
        assert_eq!(
            target.encode_changes(&status(false, 75, false)),
            Ok(vec![vec![0xF1, 0x34, 1, 1]])
        );
        assert_eq!(
            target.encode_changes(&status(true, 75, false)),
            Ok(vec![vec![0xF1, 0x34, 2, 5]])
        );
        assert_eq!(
            target.encode_changes(&status(true, 80, false)),
            Ok(vec![vec![0xF1, 0x36, 1]])
        );
        assert_eq!(target.encode_changes(&status(true, 80, true)), Ok(vec![]));
    }

    #[test]
    fn zero_bootstrap_and_relative_reduction() {
        let up = desired(true, 30, true);
        assert_eq!(
            up.encode_changes(&status(true, 0, true)),
            Ok(vec![vec![0xF1, 0x34, 2, 50]])
        );
        assert_eq!(
            up.encode_changes(&status(true, 50, true)),
            Ok(vec![vec![0xF1, 0x34, 2, 15]])
        );
        assert_eq!(
            up.encode_changes(&status(true, 80, true)),
            Ok(vec![vec![0xF1, 0x34, 3, 15]])
        );
        assert_eq!(up.encode_changes(&status(true, 65, true)), Ok(vec![]));
        let down = desired(true, 0, true);
        assert_eq!(
            down.encode_changes(&status(true, 100, true)),
            Ok(vec![vec![0xF1, 0x34, 3, 50]])
        );
        assert_eq!(down.encode_changes(&status(true, 0, true)), Ok(vec![]));
        assert_eq!(down.encode_changes(&status(true, 50, true)), Ok(vec![]));
    }

    #[test]
    fn disabling_keeps_level_and_enc_requires_its_own_round_trip() {
        let target = desired(false, 50, false);
        assert_eq!(
            target.encode_changes(&status(true, 75, true)),
            Ok(vec![vec![0xF1, 0x34, 0, 0]])
        );
        assert_eq!(
            target.encode_changes(&status(false, 75, true)),
            Ok(vec![vec![0xF1, 0x36, 0]])
        );
        assert_eq!(target.encode_changes(&status(false, 75, false)), Ok(vec![]));
    }

    #[test]
    fn unverified_or_inconsistent_baseline_cannot_encode_a_change() {
        let target = desired(true, 70, true);
        assert!(target.encode_changes(&HeadsetStatus::default()).is_err());
        assert!(target.encode_changes(&status(true, 51, false)).is_err());
        let mut state = status(true, 65, false);
        state.sidetone_percent = Some(60);
        assert!(target.encode_changes(&state).is_err());
        state.sidetone_raw = None;
        assert!(target.encode_changes(&state).is_err());
        assert!(desired(false, 60, true)
            .encode_changes(&status(false, 75, true))
            .is_err());
        assert!(desired(true, 105, true)
            .encode_changes(&status(true, 75, false))
            .is_err());
    }
}

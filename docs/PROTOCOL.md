# Scape protocol notes

These notes describe independently implemented interoperability behavior, not an official protocol specification. The project does not ship the vendor's software or original artwork. The live edition is experimental.

## Evidence and scope

- Fractal Design's [Adjust Pro](https://adjust.fractal-design.com/Audio) and [feature documentation](https://www.fractal-design.com/adjust-pro/) establish the visible controls; the [EQ help page](https://support.fractal-design.com/support/solutions/articles/4000218728-scape-audio-equalizer) describes the equalizer.
- Static analysis of the public Adjust Pro 1.0.12 application identified the relevant message formats. The inspected main bundle was `main.893cac2bcbcde67a.js` (SHA-256 `3311bcea9f23e3426cc4343b2275570e003e827c087756d75e3710f18303920f`). Neither that bundle nor its assets are included here.
- The independent Linux Rust project [Ajuste](https://github.com/losnoco/ajuste) and its [FINDINGS.md](https://github.com/losnoco/ajuste/blob/master/FINDINGS.md) provide additional hardware observations. Those are upstream results, not tests of Scape Local. No affiliation or endorsement is implied.

## Identity and connection

The implementation recognizes verified product identifiers VID 0x36BC, PIDs 0x2001 (headset USB) and 0x0001 (dongle). Other products and development identifiers are not permitted. A visible dongle does not mean the radio link is active.

The P911 control HID collection uses usage page 0xFF00, usage 0x01 and report ID 0x02; reports are 64 bytes including that ID. Discovery uses cached Windows device metadata. The live edition opens only an unambiguous supported control collection following explicit user action; the default executable does not open it. The exclusive handle ensures another configuration client is not sharing the session.

Reports start with a family and operation byte after the report ID. There is no general transaction identifier. The transport serializes requests, verifies response structure and status, and enforces a finite timeout. For radio connections, queries establish current link state. Status, lighting metadata and EQ readbacks are checked where available. A timeout, ambiguous reply or inconsistent readback ends the uncertain session rather than replaying writes. The code never sends firmware, factory reset or generic raw-command operations.

## Equalizer

The device exposes three EQ positions with at most five user-visible filters. Slot 1 is protected; only editable slots 2 or 3 may be selected or written explicitly. Wire family A7:

| Operation | Purpose |
| --- | --- |
| 01 | Set band parameters |
| 02 | Set five normalized coefficients for a band and sample-rate identifier |
| 03 | Commit: mode 1 temporary, mode 2 persistent |
| 04 | Read settings or metadata |
| 05 | Read coefficients |
| 07 | Select an editable EQ slot |

The documented sample-rate identifiers 1, 2 and 4 map to 44,000, 48,000 and 96,000 Hz respectively. Parameters are serialized separately from derived coefficients, with little-endian numeric fields. The code restricts edits to supported frequency, gain, Q and filter ranges. A commit acknowledgement is not proof of DSP effect: a successful operation requires the appropriate settings, coefficient and active-slot readbacks, plus preset metadata for a persistent save. The commit ACK does not use an undocumented slot echo. Selection can lack an ACK; fresh status determines the observed active slot.

Compatible version-1 EQ share codes are Base64-encoded band parameters, not hardware reports. The format uses a version, point count, 15-byte records and an XOR check byte. No input is implicitly sent to hardware. Factory and user-supplied community parameter catalogs have separate provenance; see [third-party notices](../THIRD_PARTY_NOTICES.md).

## Lighting

The application models one logical array of 12 LEDs; independent cup controls have not been established. Supported effect IDs are Shift (0), Still (1), Breathe (2), Lava Lamp (6), Wave Ripple (7), and Two Color Fade (8). Settings contain colors, brightness, speed and applicable wave parameters. Lighting previews are local visualizations.

A4 operations 01/02/03 prepare, upload and commit a canonical slot-1 animation; 04 selects the stored lighting or turns it off; 05 queries metadata. A 48-byte header is followed by per-frame 36-byte RGB data, normally at 20 fps. Upload length, checksum, chunk sizes, identifiers and effect parameters are checked before any write. Actual generation uses typed, independently implemented renderers. Lava Lamp uses a reproducible seeded keyframe timeline, not a byte-for-byte clone of the vendor's randomized output.

Persisting lighting is an explicit action. Windows Dynamic Lighting ownership is checked and the application never changes Windows settings to seize control; an uncertain owner blocks mutations. A readback of stored metadata plus fresh active-slot state is not a readback of every frame or a measurement of emitted light.

## Microphone and status

F1/21 provides status and 11/21 checks the dongle radio link. Some status fields require care because absent or unknown values are not proof of a physical state. F1/34 adjusts sidetone in supported relative steps; a fresh reading is needed before each change. F1/36 controls microphone noise cancellation. The application does not implement microphone equalization, audio recording, playback or firmware functions. Boom, mute, battery and available charging information are interpreted only where the device provides an understood value.

## Validation boundary

The research was static and no vendor bundle was executed. Earlier simulation candidates were tested offline. The project maintainer later reported successful manual hardware testing on one setup. That report does not establish compatibility across firmware, cabling, radios or every hardware function. The source publication preparation did not run new automated tests or hardware commands. Device acknowledgement, metadata and coefficient readback cannot by themselves verify actual acoustic response, emitted LED frames, charging, or retention across power cycles. All physical changes are made only through the user's explicit actions in the live edition; local profile changes and automation are never implicit physical writes.

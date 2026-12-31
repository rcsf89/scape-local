# Scape Local

**An independent, offline Windows configuration utility for Fractal Design Scape headsets.**

Scape Local is a native Rust application that brings headset configuration to the Windows desktop without requiring a browser or an account. It provides a visual interface for lighting, equalization, microphone settings, device status, and local profiles.

> [!IMPORTANT]
> This is an unofficial community project, not affiliated with or endorsed by Fractal Design. Live device support is experimental and may vary by firmware and connection type. See the source and build instructions below. Published Windows binaries, when available, are listed under [Releases](https://github.com/rcsf89/scape-local/releases).

## Features

| Area | Features |
| --- | --- |
| **Device overview** | Connection indicator, last confirmed battery percentage, active EQ and lighting state, microphone settings, and device diagnostics. |
| **Lighting** | Visual previews for 12 LEDs, ten Fractal lighting patterns, RGB on/off, custom colors, brightness, and effect speed. |
| **Equalizer** | Five-band parametric EQ, frequency/gain/Q controls, a logarithmic response graph, local editing, and compatible share-code import/export. |
| **Microphone** | Sidetone and microphone noise cancellation (MNC/ENC), with explicitly confirmed physical controls in the live edition. |
| **Profiles** | Local profile library, naming, saving, comparison, undo, and history. |
| **Automation** | Local application/game matching rules, manual override and pinning, and battery thresholds. Physical settings are never applied automatically. |
| **Appearance** | Three themes, six interface languages, adjustable animations, reduced-motion and high-contrast accommodations. |

## Screenshots

All images show the actual application running with synthetic demonstration data in offline simulation mode.

### Vivid Aurora

![Scape Local – Vivid Aurora dashboard](docs/screenshots/vivid-aurora.png)

### Orbit and Noir Instrument

| Orbit | Noir Instrument |
| --- | --- |
| ![Orbit dashboard](docs/screenshots/orbit.png) | ![Noir Instrument dashboard](docs/screenshots/noir-instrument.png) |

### Lighting patterns

![Visual lighting pattern cards](docs/screenshots/lighting.png)

### Parametric equalizer

![Five-band equalizer with demonstration settings](docs/screenshots/equalizer.png)

## Three visual themes

- **Vivid Aurora** — a deep blue, luminous interface with a sidebar.
- **Orbit** — a bright, clean interface with subtle orbital graphics.
- **Noir Instrument** — a high-contrast dark interface with coral accents and horizontal navigation.

Themes can be switched inside the application without changing audio or headset settings.

The interface supports **English, Portuguese (Portugal), German, Spanish, Italian and French**. Built-in preset and theme labels follow the selected language. User-created names and the underlying settings are preserved.

## Lighting

The lighting editor provides visual cards for the following ten patterns:

| | |
| --- | --- |
| Northern Lights | Pink Sapphire |
| Summer Sky | Lunar Mist |
| Sunset | Mystic Night |
| Starfall | Campfire |
| Glistening Ice | Radiant Dawn |

Custom lighting includes **Shift**, **Still**, **Breathe**, **Wave Ripple**, **Two Color Fade**, and **Lava Lamp**. Color swatches and selectors provide visual feedback without requiring hexadecimal color codes.

The live edition supports explicitly confirmed storage of compatible lighting settings. It validates the packet sequence and reads back the available metadata. Actual physical LED output still needs to be observed by the user. The generated Lava Lamp sequence is reproducible and is not an exact random-frame copy of the official app.

## Equalizer

The editor supports up to five bands with Peak, Low Shelf and High Shelf filters:

- Frequency: 20–20,000 Hz
- Gain: −10 to +10 dB
- Q: 0.5–10
- Selectable bands and a response-curve visualization
- Compatible EQ share-code import and export

The **local draft** and the **active device slot** are presented separately. The factory Balance slot (EQ 1) is protected. The other two slots can be selected explicitly, with temporary preview and persistent save as separate actions. The live edition verifies the device's reported parameters, coefficients and active slot after an operation.

Users can import their own compatible EQ codes. The built-in community catalog contains nine user-supplied share codes reported to have been found publicly. Their labels and exact numeric parameters are preserved; their original authors and redistribution licenses have not been independently established. See [Third-party notices](THIRD_PARTY_NOTICES.md). Selecting either a built-in or imported preset only changes the local draft; it does not transmit it to the headset.

## Microphone and status

- Read the device's reported battery percentage and available headset status.
- Distinguish a recent confirmed connection from a disconnected, busy or stale reading.
- Change supported sidetone and noise-cancellation settings by explicit action.
- View diagnostic information locally.

The charging state is not guessed when it is unavailable. Scape Local does not record or play audio.

## Simulation and live editions

There are two separate executables:

- **`scape-local.exe`** — simulation and local configuration; no physical HID communication.
- **`scape-local-live.exe`** — the opt-in experimental hardware edition.

In the live edition, connection and device changes require user action. There is no automatic connection or replay of uncertain writes. Where the device provides a response, the application checks it and reads back supported information; an uncertain result stops further changes.

## Getting started

1. Download the Windows executable for the edition you want from [Releases](https://github.com/rcsf89/scape-local/releases), if available, or build it from source.
2. Extract or place the executable in a folder where your user account can write its local settings. Run the application; no browser or account is required.
3. For real hardware, close other headset configuration applications to avoid connection conflicts.
4. Open the live edition and explicitly select **Connect live**.
5. Read the device state before editing. Choose settings, then use the appropriate confirmed live action.

Keep the simulator available for experimenting with profiles and settings. A local profile backup is not a full device backup. The two editions store separate JSON files next to their executables. Back up your local files before replacing the application; never upload personal configuration, exports or diagnostic details to a public issue.

## Build from source

The project uses Rust (edition 2024) with the Windows API for its native user interface. Build each edition separately, using the checked-in dependency lockfile.

Install a current stable Rust toolchain for Windows and the required MSVC build tools. From the project root:

```powershell
cargo build --release --locked --bin scape-local
```

For the separate live edition:

```powershell
cargo build --release --locked --features live-hardware --bin scape-local-live
```

After the dependencies have been downloaded and cached, `--offline` can be used for subsequent builds. The compiled application runs locally.

## Compatibility and validation

The project targets Windows and compatible Fractal Design Scape USB/dongle HID interfaces. Hardware behavior can vary by device, firmware, driver, active profile, and Windows Dynamic Lighting ownership.

Earlier simulation candidates underwent offline unit and hidden synthetic GUI checks. A user subsequently reported successful hands-on testing of a hardware candidate on one setup, after lighting and EQ fixes, and confirmed the preset label translations. This is not exhaustive or independent hardware validation: acoustic output, all emitted LED frames, charging, individual microphone functions and settings retention were not separately verified. No new automated tests were executed for the current publication preparation. The live edition is experimental; protocol acknowledgements and read-back do not certify physical output, every firmware or connection. No firmware flashing or factory reset functionality is included. See [the changelog](CHANGELOG.md) for the scope of the candidate and [protocol notes](docs/PROTOCOL.md) for interoperability evidence.

## Privacy and licensing

Scape Local stores its configuration locally and does not require an online account, telemetry service, or web application. The original Scape Local code and original artwork are offered under the [MIT License](LICENSE). Dependency notices and separate provenance for third-party configuration data are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The MIT grant does not establish a license for third-party names, parameter catalogs or user-supplied share codes. Third-party names identify compatible products and are not a claim of affiliation or endorsement.

This project is independently implemented for interoperability. It does not redistribute Fractal Design's official software, web bundles, logos or original imagery. Its screenshots show the application's own native artwork and synthetic data.

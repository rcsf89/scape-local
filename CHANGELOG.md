# Changelog

## 0.2.0 — initial public source candidate

This version supersedes the earlier local-only simulation prototypes. The separately built hardware edition remains experimental.

### Added

- Native Rust/Win32 application with an offline simulation edition and a distinct opt-in live edition.
- Six pages for device overview, lighting, equalization, microphone, profiles and local automation.
- Three interchangeable original themes (Vivid Aurora, Orbit, Noir Instrument), six interface languages, persisted appearance preferences and localized built-in preset labels.
- Ten lighting patterns, six custom effects, local color selection and previews; deterministic Lava Lamp rendering.
- Local five-band parametric EQ, compatible share codes, nine supplied community presets, profile storage, comparison and undo.
- Explicit hardware controls for supported lighting, editable EQ selection/temporary preview/persistent storage, device readings, sidetone and microphone noise cancellation.
- Local battery indications, optional tray/hotkey functionality and local-only application rules.

### Safety and fixes

- No hardware opening at startup; explicit live connection and individual confirmed operations.
- Protected factory EQ slot; independently checked parameters, derived coefficients, acknowledgements and readbacks.
- Corrected an unsupported slot-echo assumption in the EQ commit acknowledgement. Improved reporting of the initial failure and prevention of uncertain automatic retransmission.
- Explicit separation of local draft/profile values from observed physical state. Lighting upload validation and Windows Dynamic Lighting ownership checks.
- Improved native window repaint and page-transition behavior, original logo and local appearance resources.
- Third-party dependency notices and separate attribution/provenance of configuration catalogs; no proprietary web bundles, personal profiles, historical QA logs or private build artifacts included.

### Validation

The maintainer reported successful manual testing of the corrected live candidate on one setup and later confirmed the localized preset labels. Earlier simulation-only candidates passed offline and hidden synthetic checks; those historical results do not validate this exact public-source revision. No new automated tests were executed in publication preparation. Individual microphone or charging behavior, acoustic output, every LED frame, persistence over power cycles, and firmware-wide compatibility are not independently certified.

Use the simulation edition for risk-free local experimentation. The live edition performs real supported operations only on explicit instruction, but remains experimental.

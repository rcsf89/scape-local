pub mod eq;
pub mod rgb;
pub mod mic;
#[cfg(windows)] pub mod transport;
#[cfg(windows)] pub mod platform;
#[cfg(windows)] pub mod app;
#[cfg(windows)] pub mod ui;

#[cfg(windows)] pub mod appearance;
#[cfg(windows)] pub mod localization;
#[cfg(windows)] pub use localization as locale;

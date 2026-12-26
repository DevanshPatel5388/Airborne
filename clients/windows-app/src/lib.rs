//! Airborne for Windows: the Mac app's panel, settings, setup, history and
//! companion. Everything here that is not a Windows call runs and is tested
//! on any OS; the `win` module holds the calls.

pub mod buddy;
pub mod data;
pub mod model;
pub mod pages;
pub mod paint;
pub mod text;
pub mod voice;
#[cfg(windows)]
pub mod win;
pub mod worker;

//! Hardware-independent parts of the thermostat.
//!
//! Everything here runs on the host so it can be unit tested with `cargo test`:
//! the control state machine, SHT4x frame decoding, and the Home Assistant
//! MQTT discovery/command protocol. The firmware crate only does I/O.

pub mod control;
pub mod ha;
pub mod sht4x;

pub use control::{Action, Config, Controller, FanMode, Mode, Outputs, Settings};

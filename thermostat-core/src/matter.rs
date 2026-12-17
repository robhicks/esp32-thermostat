//! Matter data model: what the thermostat exposes to Matter controllers
//! (Google Home, Apple Home) and how their writes and commands reach the controller.
//!
//! This module does not depend on any Matter stack. Whichever stack the firmware uses calls
//! these functions from its cluster handlers. It only turns a `Controller` into Matter
//! attribute values and validates incoming writes and commands.
//!
//! Node layout:
//! - Endpoint 1, Thermostat device type (0x0301): the Thermostat cluster (0x0201) with the
//!   Heating, Cooling and AutoMode features, plus the Fan Control cluster (0x0202).
//! - Endpoint 2, Humidity Sensor device type (0x0307): Relative Humidity Measurement (0x0405).
//!
//! Units on the wire: temperatures are `i16` in 0.01 °C, humidity is `u16` in 0.01 %RH,
//! and calibration and deadband are `i8` in 0.1 °C. A sensor fault reports
//! `LocalTemperature` as null, which is how Matter says "no reading".

use crate::control::{Controller, FanMode, Mode};

pub mod device_type {
    pub const THERMOSTAT: u32 = 0x0301;
    pub const HUMIDITY_SENSOR: u32 = 0x0307;
}

pub mod cluster {
    pub const THERMOSTAT: u32 = 0x0201;
    pub const FAN_CONTROL: u32 = 0x0202;
    pub const RELATIVE_HUMIDITY: u32 = 0x0405;
}

pub const THERMOSTAT_ENDPOINT: u16 = 1;
pub const HUMIDITY_ENDPOINT: u16 = 2;

/// Thermostat FeatureMap: Heating (bit 0) | Cooling (bit 1) | AutoMode (bit 5).
pub const THERMOSTAT_FEATURES: u32 = 0x01 | 0x02 | 0x20;

/// ControlSequenceOfOperation: CoolingAndHeating.
pub const CONTROL_SEQUENCE: u8 = 4;

/// The spec limits LocalTemperatureCalibration to ±2.5 °C, so Matter can't set
/// the controller's full ±5 °C range.
pub const CALIBRATION_LIMIT: i8 = 25;

/// SystemMode values this thermostat supports.
pub mod system_mode {
    pub const OFF: u8 = 0;
    pub const AUTO: u8 = 1;
    pub const COOL: u8 = 3;
    pub const HEAT: u8 = 4;
    pub const FAN_ONLY: u8 = 7;
}

/// ThermostatRunningState bits.
pub mod running_state {
    pub const HEAT: u16 = 0x0001;
    pub const COOL: u16 = 0x0002;
    pub const FAN: u16 = 0x0004;
}

/// Fan Control FanMode values.
pub mod fan_mode {
    pub const OFF: u8 = 0;
    pub const LOW: u8 = 1;
    pub const MEDIUM: u8 = 2;
    pub const HIGH: u8 = 3;
    pub const ON: u8 = 4;
    pub const AUTO: u8 = 5;
    pub const SMART: u8 = 6;
}

/// FanModeSequence: Off/High/Auto. The single-speed blower is "High" when forced on.
pub const FAN_MODE_SEQUENCE: u8 = 4;

/// Why a write or command was refused. The stack turns this into an IM status code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// CONSTRAINT_ERROR (0x87): value out of range or not supported.
    Constraint,
    /// INVALID_COMMAND (0x85): malformed command fields.
    InvalidCommand,
}

impl Error {
    pub fn status(self) -> u8 {
        match self {
            Error::Constraint => 0x87,
            Error::InvalidCommand => 0x85,
        }
    }
}

pub type Result<T = ()> = core::result::Result<T, Error>;

pub fn to_centi(c: f32) -> i16 {
    (c * 100.0).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16
}

pub fn from_centi(v: i16) -> f32 {
    v as f32 / 100.0
}

pub fn mode_to_system(mode: Mode) -> u8 {
    match mode {
        Mode::Off => system_mode::OFF,
        Mode::Heat => system_mode::HEAT,
        Mode::Cool => system_mode::COOL,
        Mode::HeatCool => system_mode::AUTO,
        Mode::FanOnly => system_mode::FAN_ONLY,
    }
}

pub fn system_to_mode(v: u8) -> Result<Mode> {
    match v {
        system_mode::OFF => Ok(Mode::Off),
        system_mode::HEAT => Ok(Mode::Heat),
        system_mode::COOL => Ok(Mode::Cool),
        system_mode::AUTO => Ok(Mode::HeatCool),
        system_mode::FAN_ONLY => Ok(Mode::FanOnly),
        _ => Err(Error::Constraint),
    }
}

/// Thermostat cluster attribute values for one moment in time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thermostat {
    pub local_temperature: Option<i16>,
    pub occupied_heating_setpoint: i16,
    pub occupied_cooling_setpoint: i16,
    pub abs_min_heat_setpoint_limit: i16,
    pub abs_max_heat_setpoint_limit: i16,
    pub abs_min_cool_setpoint_limit: i16,
    pub abs_max_cool_setpoint_limit: i16,
    pub min_setpoint_dead_band: i8,
    pub local_temperature_calibration: i8,
    pub control_sequence_of_operation: u8,
    pub system_mode: u8,
    pub running_state: u16,
    /// ThermostatRunningMode: Off (0), Cool (3) or Heat (4).
    pub running_mode: u8,
}

impl Thermostat {
    pub fn from_controller(ctl: &Controller) -> Self {
        let s = ctl.settings();
        let cfg = ctl.config();
        let out = ctl.outputs();
        let mut running_state = 0;
        if out.w {
            running_state |= running_state::HEAT;
        }
        if out.y {
            running_state |= running_state::COOL;
        }
        if out.g {
            running_state |= running_state::FAN;
        }
        let running_mode = if out.w {
            system_mode::HEAT
        } else if out.y {
            system_mode::COOL
        } else {
            system_mode::OFF
        };
        let (min, max) = (to_centi(cfg.min_setpoint), to_centi(cfg.max_setpoint));
        Self {
            local_temperature: ctl.current_temperature().map(to_centi),
            occupied_heating_setpoint: to_centi(s.heat_setpoint),
            occupied_cooling_setpoint: to_centi(s.cool_setpoint),
            abs_min_heat_setpoint_limit: min,
            abs_max_heat_setpoint_limit: max,
            abs_min_cool_setpoint_limit: min,
            abs_max_cool_setpoint_limit: max,
            min_setpoint_dead_band: (cfg.min_differential * 10.0).round().clamp(0.0, 127.0) as i8,
            local_temperature_calibration: (s.temp_offset * 10.0)
                .round()
                .clamp(-CALIBRATION_LIMIT as f32, CALIBRATION_LIMIT as f32) as i8,
            control_sequence_of_operation: CONTROL_SEQUENCE,
            system_mode: mode_to_system(s.mode),
            running_state,
            running_mode,
        }
    }
}

/// Fan Control cluster attribute values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fan {
    pub fan_mode: u8,
    pub fan_mode_sequence: u8,
    /// Null in Auto: the thermostat decides.
    pub percent_setting: Option<u8>,
    pub percent_current: u8,
}

impl Fan {
    pub fn from_controller(ctl: &Controller) -> Self {
        let (fan_mode, percent_setting) = match ctl.settings().fan_mode {
            FanMode::Auto => (fan_mode::AUTO, None),
            FanMode::On => (fan_mode::HIGH, Some(100)),
        };
        Self {
            fan_mode,
            fan_mode_sequence: FAN_MODE_SEQUENCE,
            percent_setting,
            percent_current: if ctl.outputs().g { 100 } else { 0 },
        }
    }
}

/// MeasuredValue of the Relative Humidity Measurement cluster, null without a reading.
pub fn humidity(ctl: &Controller) -> Option<u16> {
    ctl.current_humidity().map(|h| (h.clamp(0.0, 100.0) * 100.0).round() as u16)
}

// ---- writes and commands ------------------------------------------------------

pub fn write_system_mode(ctl: &mut Controller, v: u8) -> Result {
    ctl.set_mode(system_to_mode(v)?);
    Ok(())
}

fn check_setpoint(ctl: &Controller, v: i16) -> Result<f32> {
    let cfg = ctl.config();
    let t = from_centi(v);
    if t < cfg.min_setpoint || t > cfg.max_setpoint {
        return Err(Error::Constraint);
    }
    Ok(t)
}

/// A setpoint that crowds the deadband pushes the other setpoint away, as it does in
/// the controller for every other source of commands.
pub fn write_heating_setpoint(ctl: &mut Controller, v: i16) -> Result {
    let t = check_setpoint(ctl, v)?;
    ctl.set_heat_setpoint(t);
    Ok(())
}

pub fn write_cooling_setpoint(ctl: &mut Controller, v: i16) -> Result {
    let t = check_setpoint(ctl, v)?;
    ctl.set_cool_setpoint(t);
    Ok(())
}

pub fn write_calibration(ctl: &mut Controller, v: i8) -> Result {
    if !(-CALIBRATION_LIMIT..=CALIBRATION_LIMIT).contains(&v) {
        return Err(Error::Constraint);
    }
    ctl.set_temp_offset(v as f32 / 10.0);
    Ok(())
}

/// SetpointRaiseLower command. `mode`: Heat (0), Cool (1) or Both (2). `amount` is in
/// 0.1 °C. Results past the limits are clamped, as the spec asks.
pub fn setpoint_raise_lower(ctl: &mut Controller, mode: u8, amount: i8) -> Result {
    let delta = amount as f32 / 10.0;
    let s = *ctl.settings();
    match mode {
        0 => ctl.set_heat_setpoint(s.heat_setpoint + delta),
        1 => ctl.set_cool_setpoint(s.cool_setpoint + delta),
        2 => {
            // Move the setpoint in the direction of travel first, so the deadband
            // doesn't push the other one back.
            if delta >= 0.0 {
                ctl.set_cool_setpoint(s.cool_setpoint + delta);
                ctl.set_heat_setpoint(s.heat_setpoint + delta);
            } else {
                ctl.set_heat_setpoint(s.heat_setpoint + delta);
                ctl.set_cool_setpoint(s.cool_setpoint + delta);
            }
        }
        _ => return Err(Error::InvalidCommand),
    }
    Ok(())
}

/// FanMode write. The blower has one speed: Low, Medium, High and On force it on. Off and
/// Auto both leave it to the thermostat, because cooling needs the fan.
pub fn write_fan_mode(ctl: &mut Controller, v: u8) -> Result {
    let mode = match v {
        fan_mode::OFF | fan_mode::AUTO | fan_mode::SMART => FanMode::Auto,
        fan_mode::LOW | fan_mode::MEDIUM | fan_mode::HIGH | fan_mode::ON => FanMode::On,
        _ => return Err(Error::Constraint),
    };
    ctl.set_fan_mode(mode);
    Ok(())
}

/// PercentSetting write: 0 is Auto, anything else forces the fan on; null changes nothing.
pub fn write_fan_percent(ctl: &mut Controller, v: Option<u8>) -> Result {
    match v {
        None => Ok(()),
        Some(p) if p > 100 => Err(Error::Constraint),
        Some(0) => write_fan_mode(ctl, fan_mode::AUTO),
        Some(_) => write_fan_mode(ctl, fan_mode::HIGH),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::{Config, Settings};

    fn ctl(mode: Mode) -> Controller {
        Controller::new(Config::default(), Settings { mode, ..Settings::default() }, 0)
    }

    #[test]
    fn system_mode_round_trips() {
        for m in [Mode::Off, Mode::Heat, Mode::Cool, Mode::HeatCool, Mode::FanOnly] {
            assert_eq!(system_to_mode(mode_to_system(m)), Ok(m));
        }
        // EmergencyHeat, Precooling, Dry, Sleep are not supported.
        for v in [2, 5, 6, 8, 9, 200] {
            assert_eq!(system_to_mode(v), Err(Error::Constraint), "{v}");
        }
    }

    #[test]
    fn attributes_from_controller() {
        let mut c = ctl(Mode::Heat);
        c.report_reading(18.04, Some(45.26), 10 * 60_000);
        c.tick(10 * 60_000);
        let t = Thermostat::from_controller(&c);
        assert_eq!(t.local_temperature, Some(1804));
        assert_eq!(t.occupied_heating_setpoint, 2000);
        assert_eq!(t.occupied_cooling_setpoint, 2400);
        assert_eq!(t.system_mode, system_mode::HEAT);
        assert_eq!(t.running_state, running_state::HEAT);
        assert_eq!(t.running_mode, system_mode::HEAT);
        assert_eq!(t.min_setpoint_dead_band, 15);
        assert_eq!((t.abs_min_heat_setpoint_limit, t.abs_max_cool_setpoint_limit), (1000, 3200));
        assert_eq!(t.control_sequence_of_operation, CONTROL_SEQUENCE);
        assert_eq!(humidity(&c), Some(4526));
    }

    #[test]
    fn cooling_runs_the_fan() {
        let mut c = ctl(Mode::Cool);
        c.report_reading(27.0, None, 10 * 60_000);
        c.tick(10 * 60_000);
        let t = Thermostat::from_controller(&c);
        assert_eq!(t.running_state, running_state::COOL | running_state::FAN);
        assert_eq!(t.running_mode, system_mode::COOL);
        let f = Fan::from_controller(&c);
        assert_eq!((f.fan_mode, f.percent_setting, f.percent_current), (fan_mode::AUTO, None, 100));
        assert_eq!(humidity(&c), None);
    }

    #[test]
    fn fault_reports_null_temperature() {
        let mut c = ctl(Mode::Heat);
        c.report_reading(20.0, Some(40.0), 0);
        c.tick(Config::default().sensor_stale_ms + 1);
        let t = Thermostat::from_controller(&c);
        assert_eq!(t.local_temperature, None);
        assert_eq!(t.system_mode, system_mode::OFF);
        assert_eq!(humidity(&c), None);
    }

    #[test]
    fn calibration_is_limited_to_spec_range() {
        let mut c = ctl(Mode::Off);
        assert_eq!(write_calibration(&mut c, -7), Ok(()));
        assert_eq!(c.settings().temp_offset, -0.7);
        assert_eq!(write_calibration(&mut c, 26), Err(Error::Constraint));
        // An offset beyond ±2.5 °C (stored by an earlier firmware) reports clamped.
        c.set_temp_offset(4.0);
        assert_eq!(Thermostat::from_controller(&c).local_temperature_calibration, 25);
    }

    #[test]
    fn setpoint_writes_are_range_checked() {
        let mut c = ctl(Mode::HeatCool);
        assert_eq!(write_heating_setpoint(&mut c, 2150), Ok(()));
        assert_eq!(c.settings().heat_setpoint, 21.5);
        assert_eq!(write_heating_setpoint(&mut c, 999), Err(Error::Constraint));
        assert_eq!(write_cooling_setpoint(&mut c, 3201), Err(Error::Constraint));
        assert_eq!(c.settings().heat_setpoint, 21.5);
        // Crowding the deadband pushes the other setpoint.
        assert_eq!(write_heating_setpoint(&mut c, 2400), Ok(()));
        assert_eq!(c.settings().cool_setpoint, 25.5);
        assert_eq!(write_cooling_setpoint(&mut c, 2000), Ok(()));
        assert_eq!(c.settings().heat_setpoint, 18.5);
    }

    #[test]
    fn raise_lower() {
        let mut c = ctl(Mode::HeatCool);
        assert_eq!(setpoint_raise_lower(&mut c, 0, 10), Ok(()));
        assert_eq!(c.settings().heat_setpoint, 21.0);
        assert_eq!(setpoint_raise_lower(&mut c, 1, -5), Ok(()));
        assert_eq!(c.settings().cool_setpoint, 23.5);
        // Both, by more than the gap: neither setpoint gets pushed back.
        assert_eq!(setpoint_raise_lower(&mut c, 2, 30), Ok(()));
        assert_eq!((c.settings().heat_setpoint, c.settings().cool_setpoint), (24.0, 26.5));
        assert_eq!(setpoint_raise_lower(&mut c, 2, -30), Ok(()));
        assert_eq!((c.settings().heat_setpoint, c.settings().cool_setpoint), (21.0, 23.5));
        // Clamped at the limit.
        assert_eq!(setpoint_raise_lower(&mut c, 1, 127), Ok(()));
        assert_eq!(c.settings().cool_setpoint, 32.0);
        assert_eq!(setpoint_raise_lower(&mut c, 3, 1), Err(Error::InvalidCommand));
    }

    #[test]
    fn fan_writes() {
        let mut c = ctl(Mode::Off);
        assert_eq!(write_fan_mode(&mut c, fan_mode::ON), Ok(()));
        assert_eq!(c.settings().fan_mode, FanMode::On);
        let f = Fan::from_controller(&c);
        assert_eq!((f.fan_mode, f.percent_setting), (fan_mode::HIGH, Some(100)));
        assert_eq!(write_fan_mode(&mut c, fan_mode::OFF), Ok(()));
        assert_eq!(c.settings().fan_mode, FanMode::Auto);
        assert_eq!(write_fan_mode(&mut c, 7), Err(Error::Constraint));
        assert_eq!(write_fan_percent(&mut c, Some(40)), Ok(()));
        assert_eq!(c.settings().fan_mode, FanMode::On);
        assert_eq!(write_fan_percent(&mut c, None), Ok(()));
        assert_eq!(c.settings().fan_mode, FanMode::On);
        assert_eq!(write_fan_percent(&mut c, Some(0)), Ok(()));
        assert_eq!(c.settings().fan_mode, FanMode::Auto);
        assert_eq!(write_fan_percent(&mut c, Some(101)), Err(Error::Constraint));
    }

    #[test]
    fn centi_conversion() {
        assert_eq!(to_centi(21.555), 2156);
        assert_eq!(to_centi(-0.004), 0);
        assert_eq!(from_centi(-150), -1.5);
    }
}

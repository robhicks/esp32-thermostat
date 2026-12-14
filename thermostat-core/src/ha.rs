//! Home Assistant MQTT protocol: discovery payloads, state, and command parsing.
//!
//! Topic layout for a unit with node id `thermostat_a1b2c3`:
//! - `thermostat/thermostat_a1b2c3/status`  availability, retained (`online`/`offline`, LWT)
//! - `thermostat/thermostat_a1b2c3/state`   JSON state, retained
//! - `thermostat/thermostat_a1b2c3/<field>/set`  commands from HA
//! - `homeassistant/<component>/thermostat_a1b2c3/<object>/config`  discovery, retained

use crate::control::{Controller, FanMode, Mode};
use serde::Serialize;
use serde_json::{json, Value};

pub const DISCOVERY_PREFIX: &str = "homeassistant";
/// HA publishes `online` here when it (re)starts; we answer by republishing discovery.
pub const HA_STATUS_TOPIC: &str = "homeassistant/status";
pub const ONLINE: &str = "online";
pub const OFFLINE: &str = "offline";

#[derive(Debug, Clone)]
pub struct Topics {
    pub node_id: String,
    pub base: String,
}

impl Topics {
    /// `mac_suffix` is the last three MAC bytes, which makes each unit's id
    /// unique and stable, so one firmware image serves every thermostat.
    pub fn new(mac_suffix: [u8; 3]) -> Self {
        let node_id = format!("thermostat_{:02x}{:02x}{:02x}", mac_suffix[0], mac_suffix[1], mac_suffix[2]);
        let base = format!("thermostat/{node_id}");
        Self { node_id, base }
    }

    pub fn status(&self) -> String {
        format!("{}/status", self.base)
    }

    pub fn state(&self) -> String {
        format!("{}/state", self.base)
    }

    pub fn set(&self, field: &str) -> String {
        format!("{}/{field}/set", self.base)
    }

    /// Wildcard to subscribe to all commands.
    pub fn command_filter(&self) -> String {
        format!("{}/+/set", self.base)
    }

    fn discovery(&self, component: &str, object: &str) -> String {
        format!("{DISCOVERY_PREFIX}/{component}/{}/{object}/config", self.node_id)
    }
}

/// Messages from the broker, decoded.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    Mode(Mode),
    FanMode(FanMode),
    Target(f32),
    TargetLow(f32),
    TargetHigh(f32),
    TempOffset(f32),
    /// Pull a firmware image from this http(s) URL and reboot into it.
    Ota(String),
    /// Home Assistant restarted: republish discovery and state.
    HaOnline,
}

pub fn parse(topics: &Topics, topic: &str, payload: &[u8]) -> Option<Incoming> {
    let text = std::str::from_utf8(payload).ok()?.trim();
    if topic == HA_STATUS_TOPIC {
        return (text == ONLINE).then_some(Incoming::HaOnline);
    }
    let field = topic.strip_prefix(&topics.base)?.strip_prefix('/')?.strip_suffix("/set")?;
    let num = || text.parse::<f32>().ok().filter(|v| v.is_finite());
    match field {
        "mode" => serde_json::from_value(Value::String(text.into())).ok().map(Incoming::Mode),
        "fan_mode" => serde_json::from_value(Value::String(text.into())).ok().map(Incoming::FanMode),
        "target_temp" => num().map(Incoming::Target),
        "target_temp_low" => num().map(Incoming::TargetLow),
        "target_temp_high" => num().map(Incoming::TargetHigh),
        "temp_offset" => num().map(Incoming::TempOffset),
        "ota" if text.starts_with("http://") || text.starts_with("https://") => Some(Incoming::Ota(text.into())),
        _ => None,
    }
}

/// Apply a control command. Returns false for commands the controller doesn't handle.
pub fn apply(ctl: &mut Controller, msg: &Incoming) -> bool {
    match *msg {
        Incoming::Mode(m) => ctl.set_mode(m),
        Incoming::FanMode(f) => ctl.set_fan_mode(f),
        Incoming::Target(t) => ctl.set_target(t),
        Incoming::TargetLow(t) => ctl.set_heat_setpoint(t),
        Incoming::TargetHigh(t) => ctl.set_cool_setpoint(t),
        Incoming::TempOffset(o) => ctl.set_temp_offset(o),
        Incoming::Ota(_) | Incoming::HaOnline => return false,
    }
    true
}

#[derive(Debug, Serialize, PartialEq)]
pub struct State {
    pub mode: Mode,
    pub fan_mode: FanMode,
    pub action: crate::control::Action,
    pub current_temperature: Option<f32>,
    pub current_humidity: Option<f32>,
    pub target_temp: Option<f32>,
    pub target_temp_low: f32,
    pub target_temp_high: f32,
    pub temp_offset: f32,
    pub fault: bool,
    pub rssi: Option<i8>,
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

impl State {
    pub fn from_controller(ctl: &Controller, rssi: Option<i8>) -> Self {
        let s = ctl.settings();
        Self {
            mode: s.mode,
            fan_mode: s.fan_mode,
            action: ctl.action(),
            current_temperature: ctl.current_temperature().map(round1),
            current_humidity: ctl.current_humidity().map(round1),
            target_temp: ctl.target(),
            target_temp_low: s.heat_setpoint,
            target_temp_high: s.cool_setpoint,
            temp_offset: round1(s.temp_offset),
            fault: ctl.fault(),
            rssi,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("state serializes")
    }
}

/// All retained discovery messages as `(topic, payload)`.
pub fn discovery(topics: &Topics, ctl: &Controller, sw_version: &str) -> Vec<(String, String)> {
    let cfg = ctl.config();
    let state = topics.state();
    let device = json!({
        "identifiers": [topics.node_id],
        "name": format!("Thermostat {}", &topics.node_id["thermostat_".len()..]),
        "manufacturer": "DIY",
        "model": "ESP32-C6 thermostat",
        "sw_version": sw_version,
    });
    let common = |unique: &str| {
        json!({
            "unique_id": format!("{}_{unique}", topics.node_id),
            "availability_topic": topics.status(),
            "device": device,
            "state_topic": state,
        })
    };
    let tpl = |field: &str| format!("{{{{ value_json.{field} }}}}");

    let mut climate = common("climate");
    merge(&mut climate, json!({
        "name": null,
        "modes": ["off", "heat", "cool", "heat_cool", "fan_only"],
        "fan_modes": ["auto", "on"],
        "mode_command_topic": topics.set("mode"),
        "mode_state_topic": state,
        "mode_state_template": tpl("mode"),
        "fan_mode_command_topic": topics.set("fan_mode"),
        "fan_mode_state_topic": state,
        "fan_mode_state_template": tpl("fan_mode"),
        "temperature_command_topic": topics.set("target_temp"),
        "temperature_state_topic": state,
        "temperature_state_template": tpl("target_temp"),
        "temperature_low_command_topic": topics.set("target_temp_low"),
        "temperature_low_state_topic": state,
        "temperature_low_state_template": tpl("target_temp_low"),
        "temperature_high_command_topic": topics.set("target_temp_high"),
        "temperature_high_state_topic": state,
        "temperature_high_state_template": tpl("target_temp_high"),
        "current_temperature_topic": state,
        "current_temperature_template": tpl("current_temperature"),
        "current_humidity_topic": state,
        "current_humidity_template": tpl("current_humidity"),
        "action_topic": state,
        "action_template": tpl("action"),
        "temperature_unit": "C",
        "min_temp": cfg.min_setpoint,
        "max_temp": cfg.max_setpoint,
        "temp_step": 0.5,
        "precision": 0.1,
    }));
    if let Some(obj) = climate.as_object_mut() {
        obj.remove("state_topic");
    }

    let mut temp = common("temperature");
    merge(&mut temp, json!({
        "name": "Temperature",
        "device_class": "temperature",
        "state_class": "measurement",
        "unit_of_measurement": "°C",
        "value_template": tpl("current_temperature"),
    }));

    let mut hum = common("humidity");
    merge(&mut hum, json!({
        "name": "Humidity",
        "device_class": "humidity",
        "state_class": "measurement",
        "unit_of_measurement": "%",
        "value_template": tpl("current_humidity"),
    }));

    let mut fault = common("sensor_fault");
    merge(&mut fault, json!({
        "name": "Sensor fault",
        "device_class": "problem",
        "entity_category": "diagnostic",
        "value_template": "{{ 'ON' if value_json.fault else 'OFF' }}",
    }));

    let mut rssi = common("rssi");
    merge(&mut rssi, json!({
        "name": "Wi-Fi signal",
        "device_class": "signal_strength",
        "state_class": "measurement",
        "unit_of_measurement": "dBm",
        "entity_category": "diagnostic",
        "value_template": tpl("rssi"),
    }));

    let mut offset = common("temp_offset");
    merge(&mut offset, json!({
        "name": "Temperature offset",
        "command_topic": topics.set("temp_offset"),
        "value_template": tpl("temp_offset"),
        "min": -cfg.max_temp_offset,
        "max": cfg.max_temp_offset,
        "step": 0.1,
        "mode": "box",
        "unit_of_measurement": "°C",
        "entity_category": "config",
    }));

    [
        ("climate", "thermostat", climate),
        ("sensor", "temperature", temp),
        ("sensor", "humidity", hum),
        ("binary_sensor", "sensor_fault", fault),
        ("sensor", "rssi", rssi),
        ("number", "temp_offset", offset),
    ]
    .into_iter()
    .map(|(component, object, payload)| (topics.discovery(component, object), payload.to_string()))
    .collect()
}

fn merge(base: &mut Value, extra: Value) {
    if let (Some(b), Value::Object(e)) = (base.as_object_mut(), extra) {
        b.extend(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::{Config, Settings};

    fn topics() -> Topics {
        Topics::new([0xa1, 0xb2, 0xc3])
    }

    #[test]
    fn topic_layout() {
        let t = topics();
        assert_eq!(t.node_id, "thermostat_a1b2c3");
        assert_eq!(t.status(), "thermostat/thermostat_a1b2c3/status");
        assert_eq!(t.set("mode"), "thermostat/thermostat_a1b2c3/mode/set");
        assert_eq!(t.command_filter(), "thermostat/thermostat_a1b2c3/+/set");
    }

    #[test]
    fn parses_commands() {
        let t = topics();
        let p = |field: &str, payload: &str| parse(&t, &t.set(field), payload.as_bytes());
        assert_eq!(p("mode", "heat_cool"), Some(Incoming::Mode(Mode::HeatCool)));
        assert_eq!(p("mode", "fan_only"), Some(Incoming::Mode(Mode::FanOnly)));
        assert_eq!(p("mode", "dry"), None);
        assert_eq!(p("fan_mode", "on"), Some(Incoming::FanMode(FanMode::On)));
        assert_eq!(p("target_temp", " 21.5 "), Some(Incoming::Target(21.5)));
        assert_eq!(p("target_temp_low", "NaN"), None);
        assert_eq!(p("target_temp_high", "abc"), None);
        assert_eq!(p("temp_offset", "-0.4"), Some(Incoming::TempOffset(-0.4)));
        assert_eq!(p("ota", "http://nas.lan/fw.bin"), Some(Incoming::Ota("http://nas.lan/fw.bin".into())));
        assert_eq!(p("ota", "file:///etc/passwd"), None);
        assert_eq!(p("bogus", "1"), None);
        assert_eq!(parse(&t, "thermostat/other/mode/set", b"heat"), None);
        assert_eq!(parse(&t, HA_STATUS_TOPIC, b"online"), Some(Incoming::HaOnline));
        assert_eq!(parse(&t, HA_STATUS_TOPIC, b"offline"), None);
    }

    #[test]
    fn state_json_shape() {
        let mut c = Controller::new(Config::default(), Settings { mode: Mode::Heat, ..Settings::default() }, 0);
        c.report_reading(21.04, Some(45.26), 0);
        c.tick(0);
        let v: Value = serde_json::from_str(&State::from_controller(&c, Some(-61)).to_json()).unwrap();
        assert_eq!(v["mode"], "heat");
        assert_eq!(v["action"], "idle");
        assert_eq!(v["fan_mode"], "auto");
        assert_eq!(v["target_temp"], 20.0);
        assert_eq!(v["current_temperature"].as_f64().unwrap(), 21.0f32 as f64);
        assert_eq!(v["rssi"], -61);
        assert_eq!(v["fault"], false);
    }

    #[test]
    fn discovery_is_consistent() {
        let t = topics();
        let c = Controller::new(Config::default(), Settings::default(), 0);
        let msgs = discovery(&t, &c, "0.1.0");
        assert_eq!(msgs.len(), 6);
        for (topic, payload) in &msgs {
            assert!(topic.starts_with("homeassistant/") && topic.ends_with("/config"), "{topic}");
            let v: Value = serde_json::from_str(payload).unwrap();
            assert_eq!(v["availability_topic"], t.status());
            assert!(v["unique_id"].as_str().unwrap().starts_with("thermostat_a1b2c3_"));
            // Every command topic must be one `parse` understands.
            for (k, val) in v.as_object().unwrap() {
                if k.ends_with("command_topic") {
                    let topic = val.as_str().unwrap();
                    let sample = if k.starts_with("mode") { "off" } else if k.starts_with("fan") { "auto" } else { "20" };
                    assert!(parse(&t, topic, sample.as_bytes()).is_some(), "{k}: {topic}");
                }
            }
        }
        let climate: Value = serde_json::from_str(&msgs[0].1).unwrap();
        assert_eq!(msgs[0].0, "homeassistant/climate/thermostat_a1b2c3/thermostat/config");
        assert!(climate.get("state_topic").is_none());
        assert_eq!(climate["temperature_unit"], "C");
    }

    #[test]
    fn apply_routes_commands() {
        let mut c = Controller::new(Config::default(), Settings::default(), 0);
        assert!(apply(&mut c, &Incoming::Mode(Mode::Cool)));
        assert!(apply(&mut c, &Incoming::Target(26.0)));
        assert_eq!(c.settings().cool_setpoint, 26.0);
        assert!(!apply(&mut c, &Incoming::HaOnline));
    }
}

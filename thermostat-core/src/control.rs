//! Thermostat state machine for a single-stage furnace (W) + AC (Y) + fan (G).
//!
//! Time is passed in explicitly as monotonic milliseconds so the logic is
//! deterministic and testable on the host.
//!
//! Safety properties (all covered by tests):
//! - W and Y are never energized together; heat <-> cool always passes through
//!   idle and waits `changeover_delay_ms`.
//! - Equipment timers: once started, a stage runs at least its minimum run time,
//!   and does not restart until its minimum off time has passed. Boot counts as
//!   "just stopped", so a reboot loop cannot short-cycle the compressor.
//! - If no plausible temperature reading arrives for `sensor_stale_ms`, the
//!   controller raises a fault and switches the mode to Off. The fault clears
//!   when readings return; the mode stays Off until a user turns it back on.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Off,
    Heat,
    Cool,
    HeatCool,
    FanOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FanMode {
    Auto,
    On,
}

/// What the equipment is doing. Serialized names match Home Assistant's `hvac_action`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Off,
    Idle,
    Heating,
    Cooling,
    Fan,
}

/// Relay outputs. `R` is switched to each of these terminals when `true`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outputs {
    pub w: bool,
    pub y: bool,
    pub g: bool,
}

/// Tuning constants. Temperatures are °C.
#[derive(Clone, Debug)]
pub struct Config {
    /// Start heating when temperature falls this far below the heat setpoint.
    pub heat_deadband: f32,
    /// Keep heating until temperature rises this far above the heat setpoint.
    pub heat_overrun: f32,
    pub cool_deadband: f32,
    pub cool_overrun: f32,
    pub min_heat_run_ms: u64,
    pub min_heat_off_ms: u64,
    pub min_cool_run_ms: u64,
    pub min_cool_off_ms: u64,
    /// Minimum time between one mode stopping and the opposite one starting.
    pub changeover_delay_ms: u64,
    pub sensor_stale_ms: u64,
    pub min_setpoint: f32,
    pub max_setpoint: f32,
    /// Minimum gap between heat and cool setpoints.
    pub min_differential: f32,
    /// Readings outside this range are treated as sensor errors.
    pub plausible_min: f32,
    pub plausible_max: f32,
    pub max_temp_offset: f32,
}

impl Default for Config {
    fn default() -> Self {
        const MIN: u64 = 60_000;
        Self {
            heat_deadband: 0.3,
            heat_overrun: 0.3,
            cool_deadband: 0.3,
            cool_overrun: 0.3,
            min_heat_run_ms: 3 * MIN,
            min_heat_off_ms: 3 * MIN,
            min_cool_run_ms: 5 * MIN,
            min_cool_off_ms: 5 * MIN,
            changeover_delay_ms: 5 * MIN,
            sensor_stale_ms: 5 * MIN,
            min_setpoint: 10.0,
            max_setpoint: 32.0,
            min_differential: 1.5,
            plausible_min: -10.0,
            plausible_max: 50.0,
            max_temp_offset: 5.0,
        }
    }
}

/// User-facing state that is persisted across reboots.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub mode: Mode,
    pub fan_mode: FanMode,
    pub heat_setpoint: f32,
    pub cool_setpoint: f32,
    /// Calibration offset (°C) added to the raw sensor reading.
    pub temp_offset: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Off,
            fan_mode: FanMode::Auto,
            heat_setpoint: 20.0,
            cool_setpoint: 24.0,
            temp_offset: 0.0,
        }
    }
}

pub struct Controller {
    cfg: Config,
    settings: Settings,
    action: Action,
    action_since: u64,
    heat_stopped_at: u64,
    cool_stopped_at: u64,
    raw_temp: Option<f32>,
    temp_at: u64,
    humidity: Option<f32>,
    fault: bool,
    settings_dirty: bool,
}

impl Controller {
    pub fn new(cfg: Config, settings: Settings, now: u64) -> Self {
        let mut c = Self {
            cfg,
            settings,
            action: Action::Off,
            action_since: now,
            // Treat boot as "everything just stopped" so restarts honor min-off times.
            heat_stopped_at: now,
            cool_stopped_at: now,
            raw_temp: None,
            temp_at: now,
            humidity: None,
            fault: false,
            settings_dirty: false,
        };
        // Re-validate persisted values in case limits changed between firmware versions.
        let s = c.settings;
        c.settings.temp_offset = s.temp_offset.clamp(-c.cfg.max_temp_offset, c.cfg.max_temp_offset);
        c.settings.heat_setpoint = c.clamp_sp(s.heat_setpoint);
        c.settings.cool_setpoint = c.clamp_sp(s.cool_setpoint);
        c.enforce_differential(true);
        c.settings_dirty = c.settings != s;
        c
    }

    // ---- inputs ----------------------------------------------------------

    /// Feed a sensor reading. Non-finite or implausible temperatures are ignored,
    /// which eventually trips the stale-sensor failsafe if they persist.
    pub fn report_reading(&mut self, temp_c: f32, humidity: Option<f32>, now: u64) {
        if !temp_c.is_finite() || temp_c < self.cfg.plausible_min || temp_c > self.cfg.plausible_max {
            return;
        }
        self.raw_temp = Some(temp_c);
        self.temp_at = now;
        self.humidity = humidity.filter(|h| h.is_finite());
        self.fault = false;
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.update(|s| s.mode = mode);
    }

    pub fn set_fan_mode(&mut self, fan_mode: FanMode) {
        self.update(|s| s.fan_mode = fan_mode);
    }

    pub fn set_heat_setpoint(&mut self, t: f32) {
        if !t.is_finite() {
            return;
        }
        let t = self.clamp_sp(t);
        self.update(|s| s.heat_setpoint = t);
        self.enforce_differential(true);
    }

    pub fn set_cool_setpoint(&mut self, t: f32) {
        if !t.is_finite() {
            return;
        }
        let t = self.clamp_sp(t);
        self.update(|s| s.cool_setpoint = t);
        self.enforce_differential(false);
    }

    /// Single-setpoint command from HA: applies to whichever setpoint the mode uses.
    /// Ignored in modes without a single target.
    pub fn set_target(&mut self, t: f32) {
        match self.settings.mode {
            Mode::Heat => self.set_heat_setpoint(t),
            Mode::Cool => self.set_cool_setpoint(t),
            _ => {}
        }
    }

    pub fn set_temp_offset(&mut self, offset: f32) {
        if !offset.is_finite() {
            return;
        }
        let o = offset.clamp(-self.cfg.max_temp_offset, self.cfg.max_temp_offset);
        self.update(|s| s.temp_offset = o);
    }

    // ---- outputs ---------------------------------------------------------

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    pub fn action(&self) -> Action {
        self.action
    }

    pub fn fault(&self) -> bool {
        self.fault
    }

    /// Calibrated temperature, or `None` if there is no valid reading.
    pub fn current_temperature(&self) -> Option<f32> {
        if self.fault {
            return None;
        }
        self.raw_temp.map(|t| t + self.settings.temp_offset)
    }

    pub fn current_humidity(&self) -> Option<f32> {
        if self.fault {
            None
        } else {
            self.humidity
        }
    }

    /// The single target HA shows in heat or cool mode.
    pub fn target(&self) -> Option<f32> {
        match self.settings.mode {
            Mode::Heat => Some(self.settings.heat_setpoint),
            Mode::Cool => Some(self.settings.cool_setpoint),
            _ => None,
        }
    }

    /// Returns true once after settings changed, so the caller can persist them.
    pub fn take_settings_dirty(&mut self) -> bool {
        std::mem::take(&mut self.settings_dirty)
    }

    /// Advance the state machine and return the relay outputs to apply.
    pub fn tick(&mut self, now: u64) -> Outputs {
        if !self.fault && now.saturating_sub(self.temp_at) > self.cfg.sensor_stale_ms {
            self.fault = true;
            self.set_mode(Mode::Off);
        }

        let desired = self.desired_action();
        self.transition(desired, now);
        self.outputs()
    }

    pub fn outputs(&self) -> Outputs {
        Outputs {
            w: self.action == Action::Heating,
            y: self.action == Action::Cooling,
            g: matches!(self.action, Action::Cooling | Action::Fan) || self.settings.fan_mode == FanMode::On,
        }
    }

    // ---- internals -------------------------------------------------------

    fn update(&mut self, f: impl FnOnce(&mut Settings)) {
        let before = self.settings;
        f(&mut self.settings);
        if self.settings != before {
            self.settings_dirty = true;
        }
    }

    fn clamp_sp(&self, t: f32) -> f32 {
        t.clamp(self.cfg.min_setpoint, self.cfg.max_setpoint)
    }

    /// Keep `cool - heat >= min_differential`, moving the setpoint the user did
    /// *not* just change, and falling back to moving the other one at the limits.
    fn enforce_differential(&mut self, heat_changed: bool) {
        let d = self.cfg.min_differential;
        let (min, max) = (self.cfg.min_setpoint, self.cfg.max_setpoint);
        let mut s = self.settings;
        if s.cool_setpoint - s.heat_setpoint >= d {
            return;
        }
        if heat_changed {
            s.cool_setpoint = (s.heat_setpoint + d).min(max);
            s.heat_setpoint = s.heat_setpoint.min(s.cool_setpoint - d);
        } else {
            s.heat_setpoint = (s.cool_setpoint - d).max(min);
            s.cool_setpoint = s.cool_setpoint.max(s.heat_setpoint + d);
        }
        self.update(|cur| *cur = s);
    }

    fn heat_demand(&self, t: f32) -> bool {
        let sp = self.settings.heat_setpoint;
        if self.action == Action::Heating {
            t < sp + self.cfg.heat_overrun
        } else {
            t <= sp - self.cfg.heat_deadband
        }
    }

    fn cool_demand(&self, t: f32) -> bool {
        let sp = self.settings.cool_setpoint;
        if self.action == Action::Cooling {
            t > sp - self.cfg.cool_overrun
        } else {
            t >= sp + self.cfg.cool_deadband
        }
    }

    fn desired_action(&self) -> Action {
        let mode = self.settings.mode;
        match mode {
            Mode::Off => return Action::Off,
            Mode::FanOnly => return Action::Fan,
            _ => {}
        }
        let Some(t) = self.current_temperature() else {
            return Action::Idle;
        };
        let heat = matches!(mode, Mode::Heat | Mode::HeatCool) && self.heat_demand(t);
        let cool = matches!(mode, Mode::Cool | Mode::HeatCool) && self.cool_demand(t);
        match (heat, cool) {
            (true, _) => Action::Heating,
            (false, true) => Action::Cooling,
            _ => Action::Idle,
        }
    }

    fn min_run_satisfied(&self, now: u64) -> bool {
        let ran = now.saturating_sub(self.action_since);
        match self.action {
            Action::Heating => ran >= self.cfg.min_heat_run_ms,
            Action::Cooling => ran >= self.cfg.min_cool_run_ms,
            _ => true,
        }
    }

    fn can_enter(&self, a: Action, now: u64) -> bool {
        let since = |t: u64| now.saturating_sub(t);
        match a {
            Action::Heating => {
                self.action != Action::Cooling
                    && since(self.heat_stopped_at) >= self.cfg.min_heat_off_ms
                    && since(self.cool_stopped_at) >= self.cfg.changeover_delay_ms
            }
            Action::Cooling => {
                self.action != Action::Heating
                    && since(self.cool_stopped_at) >= self.cfg.min_cool_off_ms
                    && since(self.heat_stopped_at) >= self.cfg.changeover_delay_ms
            }
            _ => true,
        }
    }

    fn transition(&mut self, desired: Action, now: u64) {
        if desired == self.action || !self.min_run_satisfied(now) {
            return;
        }
        if self.can_enter(desired, now) {
            self.set_action(desired, now);
        } else if self.action != Action::Idle {
            // Can't start the desired stage yet: stop whatever is running and wait.
            self.set_action(Action::Idle, now);
        }
    }

    fn set_action(&mut self, a: Action, now: u64) {
        match self.action {
            Action::Heating => self.heat_stopped_at = now,
            Action::Cooling => self.cool_stopped_at = now,
            _ => {}
        }
        self.action = a;
        self.action_since = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000;
    const MIN: u64 = 60 * S;

    fn ctl(mode: Mode) -> Controller {
        let settings = Settings { mode, ..Settings::default() };
        Controller::new(Config::default(), settings, 0)
    }

    /// Feed a reading and tick at `now`.
    fn step(c: &mut Controller, t: f32, now: u64) -> Outputs {
        c.report_reading(t, Some(40.0), now);
        c.tick(now)
    }

    #[test]
    fn boot_waits_min_off_before_heating() {
        let mut c = ctl(Mode::Heat);
        assert_eq!(step(&mut c, 18.0, 0), Outputs::default());
        assert_eq!(c.action(), Action::Idle);
        assert!(!step(&mut c, 18.0, 3 * MIN - S).w);
        // Heating also waits out the changeover delay (boot counts as cooling stopped too).
        assert!(!step(&mut c, 18.0, 3 * MIN).w);
        assert!(step(&mut c, 18.0, 5 * MIN).w);
        assert_eq!(c.action(), Action::Heating);
    }

    #[test]
    fn heat_hysteresis() {
        let mut c = ctl(Mode::Heat); // setpoint 20.0
        let t0 = 10 * MIN;
        assert!(!step(&mut c, 19.8, t0).w, "inside deadband: no call");
        assert!(step(&mut c, 19.7, t0 + S).w, "at sp - deadband: call");
        let t1 = t0 + 10 * MIN;
        assert!(step(&mut c, 20.2, t1).w, "below sp + overrun: keep running");
        assert!(!step(&mut c, 20.3, t1 + S).w, "at sp + overrun: stop");
        assert_eq!(c.action(), Action::Idle);
    }

    #[test]
    fn heat_honors_min_run_and_min_off() {
        let mut c = ctl(Mode::Heat);
        let t0 = 10 * MIN;
        assert!(step(&mut c, 19.0, t0).w);
        // Temperature overshoots immediately: still runs for min_heat_run.
        assert!(step(&mut c, 22.0, t0 + 3 * MIN - S).w);
        assert!(!step(&mut c, 22.0, t0 + 3 * MIN).w);
        let stop = t0 + 3 * MIN;
        // Drops right away: no restart until min_heat_off.
        assert!(!step(&mut c, 18.0, stop + 3 * MIN - S).w);
        assert!(step(&mut c, 18.0, stop + 3 * MIN).w);
    }

    #[test]
    fn cooling_energizes_y_and_g() {
        let mut c = ctl(Mode::Cool); // setpoint 24.0
        let o = step(&mut c, 24.5, 10 * MIN);
        assert_eq!(o, Outputs { w: false, y: true, g: true });
        assert_eq!(c.action(), Action::Cooling);
    }

    #[test]
    fn heating_does_not_force_fan() {
        let mut c = ctl(Mode::Heat);
        let o = step(&mut c, 18.0, 10 * MIN);
        assert_eq!(o, Outputs { w: true, y: false, g: false });
    }

    #[test]
    fn fan_mode_on_runs_fan_while_idle() {
        let mut c = ctl(Mode::Heat);
        c.set_fan_mode(FanMode::On);
        let o = step(&mut c, 20.0, 10 * MIN);
        assert_eq!(o, Outputs { w: false, y: false, g: true });
    }

    #[test]
    fn fan_only_mode() {
        let mut c = ctl(Mode::FanOnly);
        let o = step(&mut c, 20.0, 0);
        assert_eq!(o, Outputs { w: false, y: false, g: true });
        assert_eq!(c.action(), Action::Fan);
    }

    #[test]
    fn heat_cool_changeover_waits() {
        let mut c = ctl(Mode::HeatCool); // 20 / 24
        let t0 = 10 * MIN;
        assert!(step(&mut c, 19.0, t0).w);
        // Room swings hot (e.g., sun). After min run, heating stops...
        let t1 = t0 + 3 * MIN;
        let o = step(&mut c, 25.0, t1);
        assert_eq!(o, Outputs::default());
        // ...and cooling waits the changeover delay.
        assert!(!step(&mut c, 25.0, t1 + 5 * MIN - S).y);
        assert!(step(&mut c, 25.0, t1 + 5 * MIN).y);
    }

    #[test]
    fn turning_off_honors_min_run() {
        let mut c = ctl(Mode::Cool);
        let t0 = 10 * MIN;
        assert!(step(&mut c, 26.0, t0).y);
        c.set_mode(Mode::Off);
        assert!(step(&mut c, 26.0, t0 + MIN).y, "compressor protected by min run");
        let o = step(&mut c, 26.0, t0 + 5 * MIN);
        assert_eq!(o, Outputs::default());
        assert_eq!(c.action(), Action::Off);
    }

    #[test]
    fn stale_sensor_faults_and_turns_off() {
        let mut c = ctl(Mode::Heat);
        step(&mut c, 18.0, 10 * MIN);
        let _ = c.take_settings_dirty();
        // No readings for longer than sensor_stale_ms.
        let o = c.tick(10 * MIN + 5 * MIN + S);
        assert!(c.fault());
        assert_eq!(c.settings().mode, Mode::Off);
        assert!(c.take_settings_dirty());
        assert_eq!(c.current_temperature(), None);
        // Min run (3 min) had already elapsed, so heat is off immediately.
        assert_eq!(o, Outputs::default());
    }

    #[test]
    fn implausible_readings_count_as_missing() {
        let mut c = ctl(Mode::Heat);
        for i in 0..=6 {
            c.report_reading(f32::NAN, None, i * MIN);
            c.report_reading(-45.0, None, i * MIN); // SHT4x all-zero frame
            c.tick(i * MIN);
        }
        assert!(c.fault());
        assert_eq!(c.settings().mode, Mode::Off);
    }

    #[test]
    fn fault_clears_but_mode_stays_off() {
        let mut c = ctl(Mode::Heat);
        c.tick(6 * MIN);
        assert!(c.fault());
        step(&mut c, 18.0, 7 * MIN);
        assert!(!c.fault());
        assert_eq!(c.settings().mode, Mode::Off);
        assert!(!c.outputs().w);
    }

    #[test]
    fn setpoint_differential_and_limits() {
        let mut c = ctl(Mode::HeatCool);
        c.set_heat_setpoint(23.5);
        assert_eq!(c.settings().heat_setpoint, 23.5);
        assert_eq!(c.settings().cool_setpoint, 25.0);
        c.set_cool_setpoint(20.0);
        assert_eq!(c.settings().cool_setpoint, 20.0);
        assert_eq!(c.settings().heat_setpoint, 18.5);
        c.set_heat_setpoint(99.0);
        assert_eq!(c.settings().cool_setpoint, 32.0);
        assert_eq!(c.settings().heat_setpoint, 30.5);
        c.set_cool_setpoint(-5.0);
        assert_eq!(c.settings().heat_setpoint, 10.0);
        assert_eq!(c.settings().cool_setpoint, 11.5);
        c.set_heat_setpoint(f32::NAN);
        assert_eq!(c.settings().heat_setpoint, 10.0);
    }

    #[test]
    fn single_target_follows_mode() {
        let mut c = ctl(Mode::Cool);
        c.set_target(26.0);
        assert_eq!(c.settings().cool_setpoint, 26.0);
        assert_eq!(c.target(), Some(26.0));
        c.set_mode(Mode::HeatCool);
        c.set_target(15.0);
        assert_eq!(c.settings().heat_setpoint, 20.0, "ignored in heat_cool");
        assert_eq!(c.target(), None);
    }

    #[test]
    fn offset_is_applied_and_clamped() {
        let mut c = ctl(Mode::Heat);
        c.set_temp_offset(-1.5);
        c.report_reading(21.0, None, 0);
        assert_eq!(c.current_temperature(), Some(19.5));
        c.set_temp_offset(50.0);
        assert_eq!(c.settings().temp_offset, 5.0);
    }

    #[test]
    fn persisted_settings_are_revalidated() {
        let bad = Settings { heat_setpoint: 40.0, cool_setpoint: 5.0, temp_offset: 9.0, ..Settings::default() };
        let mut c = Controller::new(Config::default(), bad, 0);
        let s = *c.settings();
        assert!(s.cool_setpoint - s.heat_setpoint >= 1.5);
        assert!(s.heat_setpoint >= 10.0 && s.cool_setpoint <= 32.0);
        assert_eq!(s.temp_offset, 5.0);
        assert!(c.take_settings_dirty());
    }

    /// Randomized soak: whatever users and the room do, the relay trace must
    /// never violate the interlock or the compressor/furnace timers.
    #[test]
    fn randomized_safety_invariants() {
        let cfg = Config::default();
        let mut rng: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        let (mut heat_cycles, mut cool_cycles) = (0u32, 0u32);
        for _run in 0..50 {
            let mut c = Controller::new(cfg.clone(), Settings::default(), 0);
            let mut temp = 21.0f32;
            let (mut w_on, mut y_on) = (None::<u64>, None::<u64>);
            let (mut w_off, mut y_off) = (Some(0u64), Some(0u64));
            let mut now = 0u64;
            for _ in 0..20_000 {
                now += 1 + next() % 20_000;
                let r = next() % 100;
                match r {
                    0 => c.set_mode([Mode::Off, Mode::Heat, Mode::Cool, Mode::HeatCool, Mode::FanOnly][(next() % 5) as usize]),
                    1 => c.set_fan_mode(if next() % 2 == 0 { FanMode::Auto } else { FanMode::On }),
                    2 => c.set_heat_setpoint(5.0 + (next() % 300) as f32 / 10.0),
                    3 => c.set_cool_setpoint(5.0 + (next() % 300) as f32 / 10.0),
                    _ => {}
                }
                temp += ((next() % 41) as f32 - 20.0) / 100.0;
                temp = temp.clamp(5.0, 40.0);
                if next() % 50 != 0 {
                    c.report_reading(temp, None, now);
                }
                let o = c.tick(now);
                assert!(!(o.w && o.y), "W and Y energized together");
                if o.y {
                    assert!(o.g, "cooling without fan");
                }
                // Track edges and check timers.
                match (o.w, w_on) {
                    (true, None) => {
                        let off = now - w_off.unwrap();
                        assert!(off >= cfg.min_heat_off_ms, "heat restarted after {off} ms");
                        if let Some(yo) = y_off {
                            assert!(now - yo >= cfg.changeover_delay_ms, "cool->heat changeover too fast");
                        }
                        w_on = Some(now);
                        w_off = None;
                        heat_cycles += 1;
                    }
                    (false, Some(on)) => {
                        assert!(now - on >= cfg.min_heat_run_ms, "heat ran only {} ms", now - on);
                        w_on = None;
                        w_off = Some(now);
                    }
                    _ => {}
                }
                match (o.y, y_on) {
                    (true, None) => {
                        let off = now - y_off.unwrap();
                        assert!(off >= cfg.min_cool_off_ms, "compressor restarted after {off} ms");
                        if let Some(wo) = w_off {
                            assert!(now - wo >= cfg.changeover_delay_ms, "heat->cool changeover too fast");
                        }
                        y_on = Some(now);
                        y_off = None;
                        cool_cycles += 1;
                    }
                    (false, Some(on)) => {
                        assert!(now - on >= cfg.min_cool_run_ms, "compressor ran only {} ms", now - on);
                        y_on = None;
                        y_off = Some(now);
                    }
                    _ => {}
                }
            }
        }
        assert!(heat_cycles > 100 && cool_cycles > 100, "soak too weak: {heat_cycles} heat / {cool_cycles} cool cycles");
    }
}

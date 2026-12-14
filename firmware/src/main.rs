//! Thermostat firmware for a Seeed XIAO ESP32-C6.
//!
//! All decisions are made by `thermostat_core::Controller`; this crate only
//! moves data between it and the hardware, NVS and MQTT. Control never depends
//! on the network: with Wi-Fi or the broker down, the loop keeps regulating to
//! the last persisted settings.

mod net;
mod ota;
mod relays;
mod sensor;
mod storage;

use std::sync::mpsc;
use std::time::Duration;

use anyhow::Result;
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::delay::FreeRtos;
use esp_idf_svc::hal::gpio::PinDriver;
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::hal::task::watchdog::{config::Config as WdtConfig, TWDTDriver};
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::ota::EspOta;
use esp_idf_svc::sys;
use log::{error, info, warn};
use thermostat_core::ha::{self, Incoming, State, Topics};
use thermostat_core::{Action, Config, Controller};

const LOOP_PERIOD_MS: u32 = 1_000;
const SENSOR_PERIOD_MS: u64 = 15_000;
const STATE_REFRESH_MS: u64 = 60_000;
const SAVE_DEBOUNCE_MS: u64 = 5_000;
const SW_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(all(feature = "board-xiao", feature = "board-pcb"))]
compile_error!("enable exactly one board feature: board-xiao (default) or board-pcb");
#[cfg(not(any(feature = "board-xiao", feature = "board-pcb")))]
compile_error!("enable a board feature: board-xiao (default) or board-pcb");

#[toml_cfg::toml_config]
pub struct Settings {
    #[default("")]
    wifi_ssid: &'static str,
    #[default("")]
    wifi_psk: &'static str,
    #[default("mqtt://homeassistant.local:1883")]
    mqtt_url: &'static str,
    #[default("")]
    mqtt_user: &'static str,
    #[default("")]
    mqtt_pass: &'static str,
    #[default(false)]
    external_antenna: bool,
}

fn now_ms() -> u64 {
    // SAFETY: plain read of the monotonic microsecond timer.
    (unsafe { sys::esp_timer_get_time() } / 1000) as u64
}

fn main() -> Result<()> {
    sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    let p = Peripherals::take()?;

    // Relays first: every output is driven low before anything else can fail.
    // Pin maps: docs/hardware.md (XIAO build), hardware/pcb (custom board).
    #[cfg(feature = "board-xiao")]
    let (mut relays, sda, scl, mut status_led) = {
        // XIAO ESP32-C6 RF switch: GPIO3 low enables it, GPIO14 picks the antenna.
        let mut rf_enable = PinDriver::output(p.pins.gpio3)?;
        rf_enable.set_low()?;
        let mut rf_select = PinDriver::output(p.pins.gpio14)?;
        rf_select.set_level(SETTINGS.external_antenna.into())?;
        core::mem::forget((rf_enable, rf_select)); // keep driving them for the life of the program
        (
            relays::Relays::new(p.pins.gpio0, p.pins.gpio1, p.pins.gpio2, p.pins.gpio21)?, // D0-D3
            p.pins.gpio22,
            p.pins.gpio23,
            PinDriver::output(p.pins.gpio15)?, // onboard LED
        )
    };
    #[cfg(feature = "board-pcb")]
    let (mut relays, sda, scl, mut status_led) = (
        relays::Relays::new(p.pins.gpio0, p.pins.gpio1, p.pins.gpio2, p.pins.gpio3)?, // K1-K4
        p.pins.gpio6,
        p.pins.gpio7,
        PinDriver::output(p.pins.gpio23)?, // D4 via R7
    );
    let set_fault_led = |led: &mut PinDriver<'static, esp_idf_svc::hal::gpio::Output>, on: bool| {
        // XIAO LED is active low; the PCB LED is active high.
        led.set_level((on == cfg!(feature = "board-pcb")).into())
    };
    set_fault_led(&mut status_led, false)?;

    let mut wdt_driver = TWDTDriver::new(p.twdt, &WdtConfig { duration: Duration::from_secs(30), ..Default::default() })?;
    let mut wdt = wdt_driver.watch_current_task()?;

    let nvs_part = EspDefaultNvsPartition::take()?;
    let store = storage::Store::new(nvs_part.clone())?;
    let mut ctl = Controller::new(Config::default(), store.load(), now_ms());
    info!("boot: settings {:?}", ctl.settings());

    let mut sensor = sensor::Sht4x::new(p.i2c0, sda, scl)?;

    let topics = Topics::new(net::mac_suffix());
    info!("node id {}", topics.node_id);

    let (tx, rx) = mpsc::channel();
    let sysloop = EspSystemEventLoop::take()?;
    net::start_wifi(p.modem, sysloop, nvs_part, SETTINGS.wifi_ssid, SETTINGS.wifi_psk)?;
    let mut mqtt = net::Mqtt::new(&SETTINGS, &topics, tx)?;

    let mut ota_marked_valid = false;
    let mut last_sensor = 0u64;
    let mut last_publish = 0u64;
    let mut last_state = String::new();
    let mut save_due: Option<u64> = None;
    let mut first = true;

    loop {
        wdt.feed()?;
        let now = now_ms();

        while let Ok(ev) = rx.try_recv() {
            match ev {
                net::Event::Connected => {
                    info!("mqtt connected");
                    if !ota_marked_valid {
                        // Reaching the broker proves this image works; cancel rollback.
                        match EspOta::new().and_then(|mut o| o.mark_running_slot_valid()) {
                            Ok(()) => ota_marked_valid = true,
                            Err(e) => warn!("mark slot valid: {e}"),
                        }
                    }
                    mqtt.on_connected(&topics, &ctl, SW_VERSION);
                    last_state.clear(); // force a state publish
                }
                net::Event::Message(Incoming::HaOnline) => {
                    mqtt.publish_discovery(&topics, &ctl, SW_VERSION);
                    last_state.clear();
                }
                net::Event::Message(Incoming::Ota(url)) => {
                    // Never interrupt a running heat/cool cycle: a failed download would
                    // hand control back with the stage just cut, and the next tick would
                    // restart it without its minimum off time. Retry when idle.
                    if matches!(ctl.action(), Action::Heating | Action::Cooling) {
                        warn!("OTA refused: {:?} in progress, retry when idle", ctl.action());
                    } else {
                        relays.all_off(); // at most the fan, which may restart freely
                        mqtt.publish_offline(&topics);
                        if let Err(e) = ota::update(&url, &mut wdt) {
                            error!("OTA from {url} failed: {e:#}");
                            mqtt.publish_online(&topics);
                        }
                        // Success restarts the chip; on failure keep regulating.
                    }
                }
                net::Event::Message(msg) => {
                    ha::apply(&mut ctl, &msg);
                }
            }
        }

        if first || now.saturating_sub(last_sensor) >= SENSOR_PERIOD_MS {
            last_sensor = now;
            first = false;
            match sensor.read() {
                Ok(r) => ctl.report_reading(r.temperature_c, Some(r.humidity_pct), now),
                Err(e) => warn!("sensor: {e:#}"),
            }
        }

        let out = ctl.tick(now);
        relays.apply(out);
        set_fault_led(&mut status_led, ctl.fault())?; // LED lit only on fault

        if ctl.take_settings_dirty() {
            save_due = Some(now + SAVE_DEBOUNCE_MS);
        }
        if save_due.is_some_and(|t| now >= t) {
            save_due = None;
            if let Err(e) = store.save(ctl.settings()) {
                error!("saving settings: {e:#}");
            }
        }

        let state = State::from_controller(&ctl, net::rssi()).to_json();
        if (state != last_state || now.saturating_sub(last_publish) >= STATE_REFRESH_MS)
            && mqtt.publish_state(&topics, &state)
        {
            last_state = state;
            last_publish = now;
        }

        FreeRtos::delay_ms(LOOP_PERIOD_MS);
    }
}

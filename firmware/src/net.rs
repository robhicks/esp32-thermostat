//! Wi-Fi (supervised in its own thread) and the MQTT client.
//! Nothing here blocks the control loop.

use std::sync::mpsc::Sender;
use std::time::Duration;

use anyhow::Result;
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::modem::Modem;
use esp_idf_svc::mqtt::client::{EspMqttClient, EventPayload, LwtConfiguration, MqttClientConfiguration, QoS};
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::sys;
use esp_idf_svc::wifi::{AuthMethod, BlockingWifi, ClientConfiguration, Configuration, EspWifi};
use log::{info, warn};
use thermostat_core::ha::{self, Incoming, Topics};
use thermostat_core::Controller;

use crate::Settings;

pub enum Event {
    Connected,
    Message(Incoming),
}

/// Last three bytes of the Wi-Fi station MAC.
pub fn mac_suffix() -> [u8; 3] {
    let mut mac = [0u8; 6];
    // SAFETY: esp_read_mac writes exactly 6 bytes for station MACs.
    unsafe { sys::esp_read_mac(mac.as_mut_ptr(), sys::esp_mac_type_t_ESP_MAC_WIFI_STA) };
    [mac[3], mac[4], mac[5]]
}

pub fn rssi() -> Option<i8> {
    let mut info = sys::wifi_ap_record_t::default();
    // SAFETY: fills `info` when associated, returns an error otherwise.
    (unsafe { sys::esp_wifi_sta_get_ap_info(&mut info) } == sys::ESP_OK).then_some(info.rssi)
}

pub fn start_wifi(
    modem: Modem<'static>,
    sysloop: EspSystemEventLoop,
    nvs: EspDefaultNvsPartition,
    ssid: &'static str,
    psk: &'static str,
) -> Result<()> {
    let mut wifi = BlockingWifi::wrap(EspWifi::new(modem, sysloop.clone(), Some(nvs))?, sysloop)?;
    wifi.set_configuration(&Configuration::Client(ClientConfiguration {
        ssid: ssid.try_into().map_err(|_| anyhow::anyhow!("SSID too long"))?,
        password: psk.try_into().map_err(|_| anyhow::anyhow!("PSK too long"))?,
        auth_method: if psk.is_empty() { AuthMethod::None } else { AuthMethod::WPA2Personal },
        ..Default::default()
    }))?;
    wifi.start()?;

    std::thread::Builder::new().name("wifi".into()).stack_size(6144).spawn(move || loop {
        if !wifi.is_connected().unwrap_or(false) {
            info!("wifi: connecting to {ssid}");
            match wifi.connect().and_then(|_| wifi.wait_netif_up()) {
                Ok(()) => info!("wifi: up"),
                Err(e) => warn!("wifi: {e}"),
            }
        }
        std::thread::sleep(Duration::from_secs(10));
    })?;
    Ok(())
}

pub struct Mqtt {
    client: EspMqttClient<'static>,
}

impl Mqtt {
    pub fn new(cfg: &Settings, topics: &Topics, tx: Sender<Event>) -> Result<Self> {
        let status = topics.status();
        let conf = MqttClientConfiguration {
            client_id: Some(&topics.node_id),
            username: (!cfg.mqtt_user.is_empty()).then_some(cfg.mqtt_user),
            password: (!cfg.mqtt_pass.is_empty()).then_some(cfg.mqtt_pass),
            keep_alive_interval: Some(Duration::from_secs(30)),
            reconnect_timeout: Some(Duration::from_secs(10)),
            lwt: Some(LwtConfiguration { topic: &status, payload: ha::OFFLINE.as_bytes(), qos: QoS::AtLeastOnce, retain: true }),
            buffer_size: 4096,
            out_buffer_size: 4096,
            ..Default::default()
        };
        let parse_topics = topics.clone();
        let client = EspMqttClient::new_cb(cfg.mqtt_url, &conf, move |ev| match ev.payload() {
            EventPayload::Connected(_) => {
                let _ = tx.send(Event::Connected);
            }
            EventPayload::Received { topic: Some(topic), data, .. } => {
                match ha::parse(&parse_topics, topic, data) {
                    Some(msg) => {
                        let _ = tx.send(Event::Message(msg));
                    }
                    None => warn!("mqtt: ignored {topic}"),
                }
            }
            EventPayload::Disconnected => warn!("mqtt: disconnected"),
            EventPayload::Error(e) => warn!("mqtt: {e:?}"),
            _ => {}
        })?;
        Ok(Self { client })
    }

    pub fn on_connected(&mut self, topics: &Topics, ctl: &Controller, sw_version: &str) {
        for filter in [topics.command_filter(), ha::HA_STATUS_TOPIC.to_string()] {
            if let Err(e) = self.client.subscribe(&filter, QoS::AtLeastOnce) {
                warn!("mqtt: subscribe {filter}: {e}");
            }
        }
        self.publish_discovery(topics, ctl, sw_version);
        self.enqueue(&topics.status(), ha::ONLINE, true);
    }

    pub fn publish_discovery(&mut self, topics: &Topics, ctl: &Controller, sw_version: &str) {
        for (topic, payload) in ha::discovery(topics, ctl, sw_version) {
            self.enqueue(&topic, &payload, true);
        }
    }

    pub fn publish_state(&mut self, topics: &Topics, state: &str) -> bool {
        self.enqueue(&topics.state(), state, true)
    }

    pub fn publish_online(&mut self, topics: &Topics) {
        self.enqueue(&topics.status(), ha::ONLINE, true);
    }

    pub fn publish_offline(&mut self, topics: &Topics) {
        self.enqueue(&topics.status(), ha::OFFLINE, true);
    }

    fn enqueue(&mut self, topic: &str, payload: &str, retain: bool) -> bool {
        match self.client.enqueue(topic, QoS::AtLeastOnce, retain, payload.as_bytes()) {
            Ok(_) => true,
            Err(e) => {
                warn!("mqtt: publish {topic}: {e}");
                false
            }
        }
    }
}

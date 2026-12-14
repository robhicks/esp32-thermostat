//! Settings persisted in NVS as JSON. A missing or corrupt record yields defaults (mode Off).

use anyhow::Result;
use esp_idf_svc::nvs::{EspDefaultNvsPartition, EspNvs, NvsDefault};
use log::warn;
use thermostat_core::Settings;

const NAMESPACE: &str = "tstat";
const KEY: &str = "settings";

pub struct Store {
    nvs: EspNvs<NvsDefault>,
}

impl Store {
    pub fn new(part: EspDefaultNvsPartition) -> Result<Self> {
        Ok(Self { nvs: EspNvs::new(part, NAMESPACE, true)? })
    }

    pub fn load(&self) -> Settings {
        let mut buf = [0u8; 256];
        match self.nvs.get_str(KEY, &mut buf) {
            Ok(Some(s)) => serde_json::from_str(s).unwrap_or_else(|e| {
                warn!("stored settings unreadable ({e}); using defaults");
                Settings::default()
            }),
            Ok(None) => Settings::default(),
            Err(e) => {
                warn!("NVS read failed ({e}); using defaults");
                Settings::default()
            }
        }
    }

    pub fn save(&self, s: &Settings) -> Result<()> {
        self.nvs.set_str(KEY, &serde_json::to_string(s)?)?;
        Ok(())
    }
}

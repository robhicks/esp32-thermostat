//! Pull-style OTA: download an app image over HTTP(S) into the inactive slot and reboot.
//! The new image must reach the MQTT broker once or the bootloader rolls it back.

use anyhow::{bail, Result};
use esp_idf_svc::hal::task::watchdog::WatchdogSubscription;
use esp_idf_svc::http::client::{Configuration, EspHttpConnection};
use esp_idf_svc::http::Method;
use esp_idf_svc::ota::EspOta;
use esp_idf_svc::sys;
use log::info;
use std::time::Duration;

pub fn update(url: &str, wdt: &mut WatchdogSubscription<'_>) -> Result<()> {
    info!("OTA: downloading {url}");
    let mut conn = EspHttpConnection::new(&Configuration {
        buffer_size: Some(4096),
        timeout: Some(Duration::from_secs(30)),
        crt_bundle_attach: Some(sys::esp_crt_bundle_attach),
        ..Default::default()
    })?;
    conn.initiate_request(Method::Get, url, &[])?;
    conn.initiate_response()?;
    if conn.status() != 200 {
        bail!("HTTP {}", conn.status());
    }

    let mut ota = EspOta::new()?;
    let mut update = ota.initiate_update()?;
    let mut buf = [0u8; 4096];
    let mut total = 0usize;
    loop {
        let n = match conn.read(&mut buf) {
            Ok(n) => n,
            Err(e) => {
                let _ = update.abort();
                return Err(e.into());
            }
        };
        if n == 0 {
            break;
        }
        if let Err(e) = update.write(&buf[..n]) {
            let _ = update.abort();
            return Err(e.into());
        }
        total += n;
        wdt.feed()?;
    }
    info!("OTA: wrote {total} bytes, rebooting");
    update.complete()?;
    esp_idf_svc::hal::reset::restart();
}

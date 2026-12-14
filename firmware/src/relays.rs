//! Relay outputs. A high GPIO closes the relay (module must be high-level trigger).

use anyhow::Result;
use esp_idf_svc::hal::gpio::{Output, OutputPin, PinDriver};
use log::{error, info};
use thermostat_core::Outputs;

pub struct Relays {
    w: PinDriver<'static, Output>,
    y: PinDriver<'static, Output>,
    g: PinDriver<'static, Output>,
    /// Wired to relay 4, reserved for W2/Y2; held open.
    _spare: PinDriver<'static, Output>,
    current: Outputs,
}

impl Relays {
    pub fn new(
        w: impl OutputPin + 'static,
        y: impl OutputPin + 'static,
        g: impl OutputPin + 'static,
        spare: impl OutputPin + 'static,
    ) -> Result<Self> {
        let mut pins = [PinDriver::output(w)?, PinDriver::output(y)?, PinDriver::output(g)?, PinDriver::output(spare)?];
        for p in &mut pins {
            p.set_low()?;
        }
        let [w, y, g, _spare] = pins;
        Ok(Self { w, y, g, _spare, current: Outputs::default() })
    }

    pub fn apply(&mut self, out: Outputs) {
        // The controller guarantees this; refuse to drive it anyway.
        let out = if out.w && out.y {
            error!("refusing W+Y together: {out:?}");
            Outputs::default()
        } else {
            out
        };
        if out == self.current {
            return;
        }
        info!("relays: W={} Y={} G={}", out.w as u8, out.y as u8, out.g as u8);
        // Open before close so W and Y are never both closed mid-update.
        let mut ok = true;
        for (pin, on) in [(&mut self.w, out.w), (&mut self.y, out.y), (&mut self.g, out.g)] {
            if !on {
                ok &= pin.set_low().is_ok();
            }
        }
        for (pin, on) in [(&mut self.w, out.w), (&mut self.y, out.y), (&mut self.g, out.g)] {
            if on {
                ok &= pin.set_high().is_ok();
            }
        }
        if ok {
            self.current = out;
        } else {
            error!("GPIO write failed; will retry");
        }
    }

    pub fn all_off(&mut self) {
        self.apply(Outputs::default());
    }
}

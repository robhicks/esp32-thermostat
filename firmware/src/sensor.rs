//! SHT4x over I2C. Decoding and CRC checks live in thermostat_core::sht4x.

use anyhow::{anyhow, Result};
use esp_idf_svc::hal::delay::{FreeRtos, TickType};
use esp_idf_svc::hal::gpio::{InputPin, OutputPin};
use esp_idf_svc::hal::i2c::{I2c, I2cConfig, I2cDriver};
use esp_idf_svc::hal::units::Hertz;
use thermostat_core::sht4x::{self, Reading};

const TIMEOUT_MS: u64 = 50;

pub struct Sht4x {
    i2c: I2cDriver<'static>,
    consecutive_errors: u32,
}

impl Sht4x {
    pub fn new(
        i2c: impl I2c + 'static,
        sda: impl InputPin + OutputPin + 'static,
        scl: impl InputPin + OutputPin + 'static,
    ) -> Result<Self> {
        let cfg = I2cConfig::new().baudrate(Hertz(100_000));
        Ok(Self { i2c: I2cDriver::new(i2c, sda, scl, &cfg)?, consecutive_errors: 0 })
    }

    pub fn read(&mut self) -> Result<Reading> {
        let result = self.measure();
        if result.is_err() {
            self.consecutive_errors += 1;
            if self.consecutive_errors % 3 == 0 {
                // Bus or sensor wedged: try a soft reset before the next attempt.
                let _ = self.i2c.write(sht4x::ADDRESS, &[sht4x::CMD_SOFT_RESET], Self::timeout());
                FreeRtos::delay_ms(2);
            }
        } else {
            self.consecutive_errors = 0;
        }
        result
    }

    fn measure(&mut self) -> Result<Reading> {
        self.i2c.write(sht4x::ADDRESS, &[sht4x::CMD_MEASURE_HIGH], Self::timeout())?;
        FreeRtos::delay_ms(sht4x::MEASURE_HIGH_DELAY_MS);
        let mut frame = [0u8; 6];
        self.i2c.read(sht4x::ADDRESS, &mut frame, Self::timeout())?;
        sht4x::decode(&frame).map_err(|e| anyhow!("SHT4x {e:?}"))
    }

    fn timeout() -> u32 {
        TickType::new_millis(TIMEOUT_MS).ticks()
    }
}

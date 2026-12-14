//! Sensirion SHT4x frame decoding (I/O lives in the firmware).
//!
//! Protocol: write one command byte, wait for the measurement, read 6 bytes:
//! `[T_msb, T_lsb, T_crc, RH_msb, RH_lsb, RH_crc]`.

pub const ADDRESS: u8 = 0x44;
/// Measure T & RH with high repeatability, no heater. Max duration 8.3 ms.
pub const CMD_MEASURE_HIGH: u8 = 0xFD;
pub const MEASURE_HIGH_DELAY_MS: u32 = 10;
pub const CMD_SOFT_RESET: u8 = 0x94;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Crc,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    pub temperature_c: f32,
    pub humidity_pct: f32,
}

/// CRC-8, polynomial 0x31, init 0xFF (Sensirion standard).
pub fn crc8(data: &[u8]) -> u8 {
    let mut crc: u8 = 0xFF;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x31 } else { crc << 1 };
        }
    }
    crc
}

pub fn decode(frame: &[u8; 6]) -> Result<Reading, Error> {
    if crc8(&frame[0..2]) != frame[2] || crc8(&frame[3..5]) != frame[5] {
        return Err(Error::Crc);
    }
    let t_raw = u16::from_be_bytes([frame[0], frame[1]]) as f32;
    let rh_raw = u16::from_be_bytes([frame[3], frame[4]]) as f32;
    Ok(Reading {
        temperature_c: -45.0 + 175.0 * t_raw / 65535.0,
        humidity_pct: (-6.0 + 125.0 * rh_raw / 65535.0).clamp(0.0, 100.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_datasheet_example() {
        assert_eq!(crc8(&[0xBE, 0xEF]), 0x92);
    }

    fn frame(t: u16, rh: u16) -> [u8; 6] {
        let [t0, t1] = t.to_be_bytes();
        let [h0, h1] = rh.to_be_bytes();
        [t0, t1, crc8(&[t0, t1]), h0, h1, crc8(&[h0, h1])]
    }

    #[test]
    fn decodes_values() {
        // 25 °C -> raw = (25 + 45) / 175 * 65535 = 26214
        let r = decode(&frame(26214, 32767)).unwrap();
        assert!((r.temperature_c - 25.0).abs() < 0.01, "{r:?}");
        assert!((r.humidity_pct - 56.5).abs() < 0.01, "{r:?}");
    }

    #[test]
    fn clamps_humidity() {
        assert_eq!(decode(&frame(26214, 0)).unwrap().humidity_pct, 0.0);
        assert_eq!(decode(&frame(26214, 65535)).unwrap().humidity_pct, 100.0);
    }

    #[test]
    fn rejects_bad_crc() {
        let mut f = frame(26214, 32767);
        f[2] ^= 1;
        assert_eq!(decode(&f), Err(Error::Crc));
        let mut f = frame(26214, 32767);
        f[4] ^= 1;
        assert_eq!(decode(&f), Err(Error::Crc));
    }
}

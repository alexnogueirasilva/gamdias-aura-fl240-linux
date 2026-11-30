//! HID feature reports do Gamdias Aura FL240 (CHIONE STN).
//! Pacote de 9 bytes. O byte 0 é o report id (o dispositivo não tem id).
//! O byte 8 é o checksum SCE: (0xFF - soma dos bytes 0..7) & 0xFF.

pub const VENDOR_ID: u16 = 0x1b80;
pub const PRODUCT_ID: u16 = 0xb533;

/// Codificação de 7 segmentos usada pelo firmware (NoToBy do ZEUS CAST).
const SEG: [u8; 10] = [0xF7, 0x91, 0xEB, 0xBB, 0x9D, 0xBE, 0xFE, 0x97, 0xFF, 0xBF];
const SEG_BLANK: u8 = 0x88;

pub fn checksum(data: &[u8; 9]) -> u8 {
    let sum: u16 = data[..8].iter().map(|b| u16::from(*b)).sum();
    (0xFFu16.wrapping_sub(sum) & 0xFF) as u8
}

fn finish(mut data: [u8; 9]) -> [u8; 9] {
    data[8] = checksum(&data);
    data
}

fn digit(n: u8) -> u8 {
    SEG.get(usize::from(n)).copied().unwrap_or(SEG_BLANK)
}

/// Percentual 0–100 vira a máscara de 20 segmentos (5% cada), bit alto primeiro.
pub fn ring_bytes(pct: u8) -> [u8; 5] {
    let seg = u32::from(pct.min(100)) / 5;
    let mut out = [0u8; 5];
    for i in 0..seg {
        let bi = (i / 8) as usize;
        let bit = 7 - (i % 8);
        out[bi] |= 1 << bit;
    }
    out
}

pub fn encode_init() -> [u8; 9] {
    finish([0, 0x30, 0, 0, 0, 0, 0, 0, 0])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lights {
    pub fan: bool,
    pub pump: bool,
    pub white: bool,
    pub blue: bool,
    pub light: bool,
}

impl Default for Lights {
    fn default() -> Self {
        Self {
            fan: true,
            pump: true,
            white: true,
            blue: true,
            light: true,
        }
    }
}

pub fn encode_lights(lights: Lights) -> [u8; 9] {
    let bit = |on| u8::from(on);
    finish([
        0,
        0x60,
        0,
        bit(lights.fan),
        bit(lights.pump),
        bit(lights.white),
        bit(lights.blue),
        bit(lights.light),
        0,
    ])
}

pub fn encode_fan_ring(pct: u8) -> [u8; 9] {
    let r = ring_bytes(pct);
    finish([0, 0x61, r[0], r[1], r[2], r[3], r[4], 0, 0])
}

pub fn encode_pump_ring(pct: u8) -> [u8; 9] {
    let r = ring_bytes(pct);
    finish([0, 0x62, r[0], r[1], r[2], r[3], r[4], 0, 0])
}

/// Temperatura em °C no formato XX.X do visor. Fora de 0.0–99.9 é cortado.
pub fn encode_temp(temp_c: f32) -> [u8; 9] {
    let val = (temp_c.clamp(0.0, 99.9) * 10.0).round() as u32;
    let tens = digit((val / 100) as u8);
    let units = digit(((val % 100) / 10) as u8);
    let tenth = digit((val % 10) as u8);
    finish([0, 0x63, tens, units, tenth, 1, 0, 0, 0])
}

pub fn firmware_from_init(buf: &[u8]) -> Option<(u8, u8)> {
    if buf.len() >= 4 {
        Some((buf[2], buf[3]))
    } else {
        None
    }
}

pub fn rpm_percent(rpm: u32, max_rpm: u32) -> u8 {
    if rpm == 0 || max_rpm == 0 {
        return 0;
    }
    ((rpm.saturating_mul(100)) / max_rpm).min(100) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_checksum_matches_the_python_controller() {
        assert_eq!(encode_init()[8], 0xCF);
    }

    #[test]
    fn ring_fills_from_the_high_bit() {
        assert_eq!(ring_bytes(0), [0, 0, 0, 0, 0]);
        assert_eq!(ring_bytes(5), [0x80, 0, 0, 0, 0]);
        assert_eq!(ring_bytes(50), [0xFF, 0xC0, 0, 0, 0]);
        assert_eq!(ring_bytes(100), [0xFF, 0xFF, 0xF0, 0, 0]);
    }

    #[test]
    fn temperature_uses_zeus_cast_segments() {
        let pkt = encode_temp(32.2);
        assert_eq!(&pkt[..8], &[0, 0x63, 0xBB, 0xEB, 0xEB, 1, 0, 0]);
        assert_eq!(pkt[8], checksum(&pkt));
    }

    #[test]
    fn temperature_clamps_to_the_display() {
        assert_eq!(encode_temp(140.0)[2], SEG[9]);
        assert_eq!(encode_temp(-4.0)[2], SEG[0]);
    }

    #[test]
    fn percent_truncates_like_the_python_int_cast() {
        assert_eq!(rpm_percent(1506, 1800), 83);
        assert_eq!(rpm_percent(0, 1800), 0);
        assert_eq!(rpm_percent(3000, 1800), 100);
    }
}

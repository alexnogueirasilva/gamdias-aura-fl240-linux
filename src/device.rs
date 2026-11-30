//! Acesso ao CHIONE STN por feature report HID.

use crate::protocol::{self, Lights, PRODUCT_ID, VENDOR_ID};
use hidapi::HidDevice;

pub struct Device {
    dev: HidDevice,
    pub path: String,
    pub firmware: Option<(u8, u8)>,
}

impl Device {
    pub fn open() -> Result<Self, String> {
        let api = hidapi::HidApi::new().map_err(|e| e.to_string())?;
        let info = api
            .device_list()
            .find(|d| d.vendor_id() == VENDOR_ID && d.product_id() == PRODUCT_ID)
            .ok_or_else(|| "cooler 1b80:b533 não encontrado".to_string())?;
        let path = info.path().to_string_lossy().into_owned();
        let dev = info
            .open_device(&api)
            .map_err(|e| format!("não abri {path}: {e}"))?;
        let mut device = Self {
            dev,
            path,
            firmware: None,
        };
        device.init()?;
        Ok(device)
    }

    fn init(&mut self) -> Result<(), String> {
        let mut buf = protocol::encode_init();
        self.dev
            .get_feature_report(&mut buf)
            .map_err(|e| format!("init: {e}"))?;
        self.firmware = protocol::firmware_from_init(&buf);
        Ok(())
    }

    pub fn lights(&self, lights: Lights) -> Result<(), String> {
        self.set(protocol::encode_lights(lights))
    }

    pub fn show(&self, temp_c: f32, fan_pct: u8, pump_pct: u8) -> Result<(), String> {
        self.set(protocol::encode_temp(temp_c))?;
        self.set(protocol::encode_fan_ring(fan_pct))?;
        self.set(protocol::encode_pump_ring(pump_pct))
    }

    fn set(&self, data: [u8; 9]) -> Result<(), String> {
        self.dev
            .send_feature_report(&data)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

//! Configuração em ~/.config/gamdias/config.toml.

use crate::protocol::Lights;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub interval_ms: u64,
    pub fan_max_rpm: u32,
    pub pump_max_rpm: u32,
    /// `None` usa o padrão da placa (it8689 fan3).
    pub fan_sensor: Option<String>,
    /// `None` usa o padrão da placa (it8689 fan1).
    pub pump_sensor: Option<String>,
    /// `None` mostra a temperatura da CPU (k10temp/coretemp).
    pub digit_sensor: Option<String>,
    pub manual: bool,
    pub manual_temp: f32,
    pub manual_fan_pct: u8,
    pub manual_pump_pct: u8,
    pub hot_c: f32,
    pub lights: LightFlags,
    /// A tela só grava no visor quando isto está ligado. O modo `run` liga sempre.
    pub drive: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LightFlags {
    pub fan: bool,
    pub pump: bool,
    pub white: bool,
    pub blue: bool,
    pub light: bool,
}

impl From<LightFlags> for Lights {
    fn from(v: LightFlags) -> Self {
        Self {
            fan: v.fan,
            pump: v.pump,
            white: v.white,
            blue: v.blue,
            light: v.light,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            interval_ms: 2000,
            fan_max_rpm: 1800,
            pump_max_rpm: 2300,
            fan_sensor: None,
            pump_sensor: None,
            digit_sensor: None,
            manual: false,
            manual_temp: 36.0,
            manual_fan_pct: 40,
            manual_pump_pct: 60,
            hot_c: 80.0,
            lights: LightFlags {
                fan: true,
                pump: true,
                white: true,
                blue: true,
                light: true,
            },
            drive: false,
        }
    }
}

impl Config {
    pub fn sanitized(mut self) -> Self {
        self.interval_ms = self.interval_ms.clamp(500, 10_000);
        self.fan_max_rpm = self.fan_max_rpm.clamp(100, 10_000);
        self.pump_max_rpm = self.pump_max_rpm.clamp(100, 10_000);
        self.manual_temp = self.manual_temp.clamp(0.0, 99.9);
        self.manual_fan_pct = self.manual_fan_pct.min(100);
        self.manual_pump_pct = self.manual_pump_pct.min(100);
        self.hot_c = self.hot_c.clamp(40.0, 110.0);
        self
    }

    pub fn path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from(".config"));
        base.join("gamdias/config.toml")
    }

    pub fn load() -> Self {
        let path = Self::path();
        fs::read_to_string(&path)
            .ok()
            .and_then(|text| toml::from_str::<Config>(&text).ok())
            .unwrap_or_default()
            .sanitized()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, text).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }
}

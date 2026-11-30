//! Leitura de temperatura e RPM em /sys/class/hwmon.

use std::fs;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Sensor {
    pub id: String,
    pub label: String,
    pub kind: Kind,
    pub value: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Temp,
    Fan,
}

pub fn scan() -> Vec<Sensor> {
    let root = Path::new("/sys/class/hwmon");
    let mut entries: Vec<_> = fs::read_dir(root)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.file_name());

    let mut name_count: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut out = Vec::new();

    for entry in entries {
        let dir = entry.path();
        let raw_name = read_trim(&dir.join("name")).unwrap_or_else(|| "hwmon".into());
        let n = name_count.entry(raw_name.clone()).or_insert(0);
        *n += 1;
        let chip = if *n == 1 {
            raw_name
        } else {
            format!("{raw_name}#{n}")
        };

        let mut inputs: Vec<_> = fs::read_dir(&dir)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with("_input") && (n.starts_with("temp") || n.starts_with("fan")))
            .collect();
        inputs.sort();

        for input in inputs {
            let kind = if input.starts_with("temp") {
                Kind::Temp
            } else {
                Kind::Fan
            };
            let Some(raw) = read_trim(&dir.join(&input)) else {
                continue;
            };
            let Ok(num) = raw.parse::<f32>() else {
                continue;
            };
            let value = if kind == Kind::Temp {
                num / 1000.0
            } else {
                num
            };
            let label_file = input.replace("_input", "_label");
            let extra = read_trim(&dir.join(label_file)).unwrap_or_default();
            let short = input.trim_end_matches("_input");
            let label = if extra.is_empty() {
                format!("{chip} {short}")
            } else {
                format!("{chip} {extra}")
            };
            out.push(Sensor {
                id: format!("{chip}:{input}"),
                label,
                kind,
                value,
            });
        }
    }
    out
}

pub fn cpu_temp(sensors: &[Sensor]) -> Option<f32> {
    sensors
        .iter()
        .find(|s| {
            s.kind == Kind::Temp && s.id.starts_with("k10temp:") && s.id.ends_with("temp1_input")
        })
        .or_else(|| {
            sensors.iter().find(|s| {
                s.kind == Kind::Temp
                    && s.id.starts_with("coretemp:")
                    && s.id.ends_with("temp1_input")
            })
        })
        .map(|s| s.value)
}

pub fn by_id<'a>(sensors: &'a [Sensor], id: &str) -> Option<&'a Sensor> {
    sensors.iter().find(|s| s.id == id)
}

/// fan3 do it8689 é o ventilador do radiador nesta placa. fan1 é a bomba.
pub fn default_fan_id(sensors: &[Sensor]) -> Option<String> {
    preferred(sensors, Kind::Fan, &["it8689:fan3_input"])
}

pub fn default_pump_id(sensors: &[Sensor]) -> Option<String> {
    preferred(sensors, Kind::Fan, &["it8689:fan1_input"])
}

fn preferred(sensors: &[Sensor], kind: Kind, ids: &[&str]) -> Option<String> {
    for id in ids {
        if sensors.iter().any(|s| s.id == *id) {
            return Some((*id).to_string());
        }
    }
    sensors
        .iter()
        .find(|s| s.kind == kind)
        .map(|s| s.id.clone())
}

fn read_trim(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

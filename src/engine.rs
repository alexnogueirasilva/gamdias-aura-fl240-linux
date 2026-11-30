//! Lê os sensores e, quando `drive` está ligado, empurra os frames ao visor.
//! A tela e o modo `run` compartilham este fio. O dispositivo HID fica só nele.

use crate::config::Config;
use crate::device::Device;
use crate::protocol::rpm_percent;
use crate::sensors::{self, Kind, Sensor};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub sensors: Vec<Sensor>,
    pub cpu_c: f32,
    pub fan_rpm: u32,
    pub pump_rpm: u32,
    pub fan_pct: u8,
    pub pump_pct: u8,
    pub shown_c: f32,
    pub shown_label: String,
    pub fan_label: String,
    pub pump_label: String,
    pub device_path: Option<String>,
    pub firmware: Option<(u8, u8)>,
    pub device_error: Option<String>,
    pub driving: bool,
    pub python_active: bool,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            sensors: Vec::new(),
            cpu_c: 0.0,
            fan_rpm: 0,
            pump_rpm: 0,
            fan_pct: 0,
            pump_pct: 0,
            shown_c: 0.0,
            shown_label: "CPU".into(),
            fan_label: "—".into(),
            pump_label: "—".into(),
            device_path: None,
            firmware: None,
            device_error: None,
            driving: false,
            python_active: false,
        }
    }
}

pub enum Msg {
    Config(Config),
    Shutdown,
}

pub struct Engine {
    pub snapshot: Arc<Mutex<Snapshot>>,
    tx: Sender<Msg>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn start(config: Config) -> Self {
        let snapshot = Arc::new(Mutex::new(Snapshot::default()));
        let (tx, rx) = mpsc::channel();
        let snap = Arc::clone(&snapshot);
        let thread = thread::spawn(move || worker(rx, snap, config));
        Self {
            snapshot,
            tx,
            thread: Some(thread),
        }
    }

    pub fn push(&self, config: Config) {
        let _ = self.tx.send(Msg::Config(config));
    }

    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn worker(rx: Receiver<Msg>, snapshot: Arc<Mutex<Snapshot>>, mut config: Config) {
    let mut device: Option<Device> = None;
    let mut last_error: Option<String> = None;
    let mut next_write = Instant::now();
    let mut next_open = Instant::now();
    let mut python_active = python_service_active();
    let mut next_python = Instant::now() + Duration::from_secs(2);

    publish(
        &snapshot,
        &config,
        device.as_ref(),
        last_error.clone(),
        python_active,
    );

    loop {
        match rx.recv_timeout(Duration::from_millis(400)) {
            Ok(Msg::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Msg::Config(next)) => {
                let lights_changed = next.lights != config.lights;
                let turned_off = config.drive && !next.drive;
                config = next.sanitized();
                if turned_off {
                    device = None;
                    last_error = None;
                }
                if config.drive && lights_changed {
                    if let Some(dev) = device.as_ref() {
                        if let Err(err) = dev.lights(config.lights.clone().into()) {
                            device = None;
                            last_error = Some(err);
                        }
                    }
                }
                touch_device(
                    &mut device,
                    &config,
                    &mut last_error,
                    &mut next_write,
                    &mut next_open,
                    true,
                );
                refresh_python(&mut python_active, &mut next_python);
                publish(
                    &snapshot,
                    &config,
                    device.as_ref(),
                    last_error.clone(),
                    python_active,
                );
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                touch_device(
                    &mut device,
                    &config,
                    &mut last_error,
                    &mut next_write,
                    &mut next_open,
                    false,
                );
                refresh_python(&mut python_active, &mut next_python);
                publish(
                    &snapshot,
                    &config,
                    device.as_ref(),
                    last_error.clone(),
                    python_active,
                );
            }
        }
    }
}

fn touch_device(
    device: &mut Option<Device>,
    config: &Config,
    last_error: &mut Option<String>,
    next_write: &mut Instant,
    next_open: &mut Instant,
    immediate: bool,
) {
    if !config.drive {
        return;
    }
    if device.is_none() {
        if !immediate && Instant::now() < *next_open {
            return;
        }
        match Device::open() {
            Ok(dev) => {
                if let Err(err) = dev
                    .lights(config.lights.clone().into())
                    .and_then(|_| write_gauges(&dev, config))
                {
                    *last_error = Some(err);
                    *next_open = Instant::now() + Duration::from_secs(2);
                    return;
                }
                *last_error = None;
                *next_write = Instant::now() + Duration::from_millis(config.interval_ms);
                *device = Some(dev);
            }
            Err(err) => {
                *last_error = Some(err);
                *next_open = Instant::now() + Duration::from_secs(2);
            }
        }
        return;
    }

    if !immediate && Instant::now() < *next_write {
        return;
    }
    let Some(dev) = device.as_ref() else { return };
    match write_gauges(dev, config) {
        Ok(()) => {
            *last_error = None;
            *next_write = Instant::now() + Duration::from_millis(config.interval_ms);
        }
        Err(err) => {
            *last_error = Some(err);
            *device = None;
            *next_open = Instant::now() + Duration::from_secs(2);
        }
    }
}

fn write_gauges(dev: &Device, config: &Config) -> Result<(), String> {
    let sensors = sensors::scan();
    let view = view_from(config, &sensors);
    dev.show(view.shown_c, view.fan_pct, view.pump_pct)?;
    eprintln!(
        "{:.1}°C  fan {}%  pump {}%",
        view.shown_c, view.fan_pct, view.pump_pct
    );
    Ok(())
}

struct View {
    shown_c: f32,
    fan_pct: u8,
    pump_pct: u8,
}

fn view_from(config: &Config, sensors: &[Sensor]) -> View {
    if config.manual {
        return View {
            shown_c: config.manual_temp,
            fan_pct: config.manual_fan_pct,
            pump_pct: config.manual_pump_pct,
        };
    }
    let fan_rpm = rpm_of(
        sensors,
        config.fan_sensor.as_deref(),
        sensors::default_fan_id(sensors).as_deref(),
    );
    let pump_rpm = rpm_of(
        sensors,
        config.pump_sensor.as_deref(),
        sensors::default_pump_id(sensors).as_deref(),
    );
    View {
        shown_c: shown_temp(config, sensors).1,
        fan_pct: rpm_percent(fan_rpm, config.fan_max_rpm),
        pump_pct: rpm_percent(pump_rpm, config.pump_max_rpm),
    }
}

fn refresh_python(active: &mut bool, next: &mut Instant) {
    if Instant::now() < *next {
        return;
    }
    *active = python_service_active();
    *next = Instant::now() + Duration::from_secs(2);
}

fn publish(
    snapshot: &Mutex<Snapshot>,
    config: &Config,
    device: Option<&Device>,
    device_error: Option<String>,
    python_active: bool,
) {
    let sensors = sensors::scan();
    let cpu_c = sensors::cpu_temp(&sensors).unwrap_or(0.0);
    let fan_id = config
        .fan_sensor
        .clone()
        .or_else(|| sensors::default_fan_id(&sensors));
    let pump_id = config
        .pump_sensor
        .clone()
        .or_else(|| sensors::default_pump_id(&sensors));
    let fan = fan_id
        .as_deref()
        .and_then(|id| sensors::by_id(&sensors, id))
        .cloned();
    let pump = pump_id
        .as_deref()
        .and_then(|id| sensors::by_id(&sensors, id))
        .cloned();
    let view = view_from(config, &sensors);
    let shown_label = if config.manual {
        "manual".to_string()
    } else {
        shown_temp(config, &sensors).0
    };
    if let Ok(mut slot) = snapshot.lock() {
        *slot = Snapshot {
            sensors,
            cpu_c,
            fan_rpm: fan.as_ref().map(|s| s.value.round() as u32).unwrap_or(0),
            pump_rpm: pump.as_ref().map(|s| s.value.round() as u32).unwrap_or(0),
            fan_pct: view.fan_pct,
            pump_pct: view.pump_pct,
            shown_c: view.shown_c,
            shown_label,
            fan_label: fan.map(|s| s.label).unwrap_or_else(|| "—".into()),
            pump_label: pump.map(|s| s.label).unwrap_or_else(|| "—".into()),
            device_path: device.map(|d| d.path.clone()),
            firmware: device.and_then(|d| d.firmware),
            device_error,
            driving: config.drive && device.is_some(),
            python_active,
        };
    }
}

fn shown_temp(config: &Config, sensors: &[Sensor]) -> (String, f32) {
    if let Some(id) = config.digit_sensor.as_deref() {
        if let Some(sensor) = sensors::by_id(sensors, id) {
            return (sensor.label.clone(), sensor.value);
        }
    }
    ("CPU".into(), sensors::cpu_temp(sensors).unwrap_or(0.0))
}

fn rpm_of(sensors: &[Sensor], chosen: Option<&str>, fallback: Option<&str>) -> u32 {
    chosen
        .or(fallback)
        .and_then(|id| sensors::by_id(sensors, id))
        .filter(|s| s.kind == Kind::Fan)
        .map(|s| s.value.round() as u32)
        .unwrap_or(0)
}

pub fn python_service_active() -> bool {
    std::process::Command::new("systemctl")
        .args(["is-active", "--quiet", "gamdias-display"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

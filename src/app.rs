//! Tela interativa. O visor físico continua com o serviço Python até o usuário assumir.

use crate::config::Config;
use crate::engine::{self, Engine};
use crate::face::{self, FaceView};
use crate::sensors::Kind;
use eframe::egui::{self, Color32, RichText, ScrollArea, Slider, Ui};

pub fn launch() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([980.0, 680.0])
            .with_min_inner_size([860.0, 560.0])
            .with_title("Gamdias"),
        ..Default::default()
    };
    eframe::run_native(
        "Gamdias",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

struct App {
    config: Config,
    engine: Engine,
    status: String,
    python: bool,
    python_checked: std::time::Instant,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(10, 13, 18);
        visuals.window_fill = Color32::from_rgb(10, 13, 18);
        visuals.extreme_bg_color = Color32::from_rgb(16, 20, 28);
        cc.egui_ctx.set_visuals(visuals);
        let mut config = Config::load();
        let python = engine::python_service_active();
        if python {
            config.drive = false;
        }
        let engine = Engine::start(config.clone());
        Self {
            config,
            engine,
            status: String::new(),
            python,
            python_checked: std::time::Instant::now(),
        }
    }

    fn push(&mut self) {
        self.config = self.config.clone().sanitized();
        match self.config.save() {
            Ok(()) => self.status.clear(),
            Err(err) => self.status = format!("não gravei a configuração: {err}"),
        }
        self.engine.push(self.config.clone());
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(std::time::Duration::from_millis(400));
        let snap = self.engine.snapshot();
        if self.python_checked.elapsed() >= std::time::Duration::from_secs(1) {
            self.python = engine::python_service_active();
            self.python_checked = std::time::Instant::now();
        }
        let python = self.python;

        egui::CentralPanel::default().show(ctx, |ui| {
            let full = ui.available_width();
            let width = full.min(1080.0);
            let pad = ((full - width) * 0.5).max(0.0);
            ui.horizontal_top(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.set_max_width(width);
                    ui.set_min_width(width.min(full));
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.add_space(8.0);
                            ui.label(RichText::new("Aura FL240").size(18.0).strong());
                            ui.label(
                                RichText::new(
                                    "CHIONE STN  ·  o número e os anéis seguem os sensores",
                                )
                                .weak()
                                .size(12.0),
                            );
                            ui.add_space(8.0);
                            face::show(
                                ui,
                                &FaceView {
                                    temp_c: snap.shown_c,
                                    fan_pct: snap.fan_pct,
                                    pump_pct: snap.pump_pct,
                                    hot: snap.shown_c >= self.config.hot_c,
                                },
                            );
                            ui.add_space(6.0);
                            ui.label(format!(
                                "{:.1}°C   fan {} RPM ({}%)   bomba {} RPM ({}%)",
                                snap.shown_c,
                                snap.fan_rpm,
                                snap.fan_pct,
                                snap.pump_rpm,
                                snap.pump_pct
                            ));
                        });

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(8.0);

                        ScrollArea::vertical()
                            .id_salt("controles")
                            .max_height(ui.available_height())
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width().max(420.0));
                                ui.vertical(|ui| self.controls(ui, &snap, python));
                            });
                    });
                });
            });
        });
    }
}

impl App {
    fn controls(&mut self, ui: &mut Ui, snap: &crate::engine::Snapshot, python: bool) {
        ui.label(RichText::new("Visor").strong());
        ui.add_space(4.0);
        if snap.driving {
            let fw = snap
                .firmware
                .map(|(a, b)| format!("{a}.{b}"))
                .unwrap_or_else(|| "—".into());
            ui.label(format!(
                "Gravando em {}  ·  firmware {fw}",
                snap.device_path.as_deref().unwrap_or("—")
            ));
        } else if python {
            ui.label("O serviço Python está gravando no visor. Esta tela mostra a mesma leitura.");
        } else if let Some(err) = &snap.device_error {
            ui.colored_label(Color32::from_rgb(255, 170, 90), err);
        } else {
            ui.label("Pré-visualização. O visor físico não está sendo gravado por este app.");
        }
        if !self.status.is_empty() {
            ui.colored_label(Color32::from_rgb(255, 170, 90), &self.status);
        }

        ui.add_space(8.0);
        let mut drive = self.config.drive;
        let can_drive = !python;
        ui.add_enabled_ui(can_drive, |ui| {
            if ui.checkbox(&mut drive, "Assumir o visor físico").changed() {
                self.config.drive = drive;
                self.push();
            }
        });
        if python {
            ui.label(
                RichText::new(
                    "Pare o serviço antes de assumir:  sudo systemctl stop gamdias-display",
                )
                .weak()
                .size(12.0),
            );
        } else if !drive {
            ui.label(RichText::new("A sessão precisa do grupo input para abrir /dev/hidraw. O serviço systemd já entra com esse grupo.").weak().size(12.0));
        }

        ui.add_space(14.0);
        ui.label(RichText::new("Número").strong());
        ui.label(
            RichText::new(format!("Mostrando {}", snap.shown_label))
                .weak()
                .size(12.0),
        );
        let mut manual = self.config.manual;
        if ui.checkbox(&mut manual, "Valor manual").changed() {
            self.config.manual = manual;
            self.push();
        }
        if self.config.manual {
            let mut temp = self.config.manual_temp;
            if ui
                .add(
                    Slider::new(&mut temp, 0.0..=99.9)
                        .text("°C")
                        .fixed_decimals(1),
                )
                .changed()
            {
                self.config.manual_temp = temp;
                self.push();
            }
            let mut fan_pct = self.config.manual_fan_pct;
            let mut pump_pct = self.config.manual_pump_pct;
            let fan_changed = pct_slider(ui, "Anel do fan", &mut fan_pct);
            let pump_changed = pct_slider(ui, "Anel da bomba", &mut pump_pct);
            if fan_changed || pump_changed {
                self.config.manual_fan_pct = fan_pct;
                self.config.manual_pump_pct = pump_pct;
                self.push();
            }
        } else {
            self.temp_picker(ui, snap);
        }
        let mut hot = self.config.hot_c;
        if ui
            .add(
                Slider::new(&mut hot, 40.0..=100.0)
                    .text("alerta °C")
                    .fixed_decimals(0),
            )
            .changed()
        {
            self.config.hot_c = hot;
            self.push();
        }

        ui.add_space(14.0);
        ui.label(RichText::new("Anéis").strong());
        ui.label(format!("Fan: {}  ·  {}", snap.fan_rpm, snap.fan_label));
        self.fan_picker(ui, snap, true);
        let mut fan_max = self.config.fan_max_rpm;
        if ui
            .add(Slider::new(&mut fan_max, 500..=4000).text("máx fan"))
            .changed()
        {
            self.config.fan_max_rpm = fan_max;
            self.push();
        }
        ui.label(format!("Bomba: {}  ·  {}", snap.pump_rpm, snap.pump_label));
        self.fan_picker(ui, snap, false);
        let mut pump_max = self.config.pump_max_rpm;
        if ui
            .add(Slider::new(&mut pump_max, 500..=5000).text("máx bomba"))
            .changed()
        {
            self.config.pump_max_rpm = pump_max;
            self.push();
        }

        ui.add_space(14.0);
        ui.label(RichText::new("Seções do bloco").strong());
        self.light(ui, "Anel do fan", |c| &mut c.lights.fan);
        self.light(ui, "Anel da bomba", |c| &mut c.lights.pump);
        self.light(ui, "Branco", |c| &mut c.lights.white);
        self.light(ui, "Azul", |c| &mut c.lights.blue);
        self.light(ui, "Luz", |c| &mut c.lights.light);

        ui.add_space(14.0);
        ui.label(RichText::new("Ritmo").strong());
        let mut secs = self.config.interval_ms as f32 / 1000.0;
        if ui
            .add(
                Slider::new(&mut secs, 0.5..=5.0)
                    .text("intervalo s")
                    .fixed_decimals(1),
            )
            .changed()
        {
            self.config.interval_ms = (secs * 1000.0).round() as u64;
            self.push();
        }
        ui.add_space(8.0);
        ui.label(
            RichText::new("O bloco só desenha temperatura e dois anéis. Não recebe imagem.")
                .weak()
                .size(12.0),
        );
    }

    fn light(&mut self, ui: &mut Ui, label: &str, slot: impl Fn(&mut Config) -> &mut bool) {
        let mut on = *slot(&mut self.config);
        if ui.checkbox(&mut on, label).changed() {
            *slot(&mut self.config) = on;
            self.push();
        }
    }

    fn temp_picker(&mut self, ui: &mut Ui, snap: &crate::engine::Snapshot) {
        let current = self
            .config
            .digit_sensor
            .clone()
            .unwrap_or_else(|| "cpu".into());
        let mut picked = current.clone();
        egui::ComboBox::from_id_salt("temp")
            .selected_text(if current == "cpu" {
                "CPU (k10temp)".to_string()
            } else {
                snap.shown_label.clone()
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut picked,
                    "cpu".into(),
                    format!("CPU (k10temp)  {:.1}°C", snap.cpu_c),
                );
                for sensor in snap
                    .sensors
                    .iter()
                    .filter(|s| s.kind == Kind::Temp && !s.id.starts_with("k10temp:temp1"))
                {
                    ui.selectable_value(
                        &mut picked,
                        sensor.id.clone(),
                        format!("{}  {:.1}°C", sensor.label, sensor.value),
                    );
                }
            });
        if picked != current {
            self.config.digit_sensor = if picked == "cpu" { None } else { Some(picked) };
            self.push();
        }
    }

    fn fan_picker(&mut self, ui: &mut Ui, snap: &crate::engine::Snapshot, fan: bool) {
        let chosen = if fan {
            &self.config.fan_sensor
        } else {
            &self.config.pump_sensor
        };
        let current = chosen.clone().unwrap_or_else(|| "padrao".into());
        let mut picked = current.clone();
        let label = if fan {
            snap.fan_label.as_str()
        } else {
            snap.pump_label.as_str()
        };
        egui::ComboBox::from_id_salt(if fan { "fan" } else { "pump" })
            .selected_text(if current == "padrao" {
                format!("padrão  ·  {label}")
            } else {
                label.to_string()
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut picked, "padrao".into(), "Padrão da placa");
                for sensor in snap.sensors.iter().filter(|s| s.kind == Kind::Fan) {
                    ui.selectable_value(
                        &mut picked,
                        sensor.id.clone(),
                        format!("{}  {} RPM", sensor.label, sensor.value.round() as u32),
                    );
                }
            });
        if picked != current {
            let slot = if fan {
                &mut self.config.fan_sensor
            } else {
                &mut self.config.pump_sensor
            };
            *slot = if picked == "padrao" {
                None
            } else {
                Some(picked)
            };
            self.push();
        }
    }
}

fn pct_slider(ui: &mut Ui, text: &str, value: &mut u8) -> bool {
    let mut pct = f32::from(*value);
    let changed = ui
        .add(
            Slider::new(&mut pct, 0.0..=100.0)
                .text(text)
                .fixed_decimals(0),
        )
        .changed();
    if changed {
        *value = pct.round() as u8;
    }
    changed
}

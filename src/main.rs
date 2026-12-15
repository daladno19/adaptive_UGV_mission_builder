//! P1 desktop UI. The parser, mission data, undo and macro logic are in lib.rs.
use eframe::egui::{self, Color32, RichText, Stroke};
use natrix_mission_builder::MissionModel;

const BG: Color32 = Color32::from_rgb(19, 21, 24);
const PANEL: Color32 = Color32::from_rgb(28, 31, 35);
const LINE: Color32 = Color32::from_rgb(57, 63, 70);
const TEXT: Color32 = Color32::from_rgb(228, 233, 239);
const MUTED: Color32 = Color32::from_rgb(158, 169, 180);
const ACCENT: Color32 = Color32::from_rgb(75, 135, 188);
const GREEN: Color32 = Color32::from_rgb(140, 209, 165);
const RED: Color32 = Color32::from_rgb(255, 139, 130);

fn main() -> eframe::Result<()> {
    let db_path = dirs::data_local_dir()
        .expect("Application data directory unavailable")
        .join("NatrixMissionBuilder")
        .join("mission_builder.sqlite3");

    let model = match MissionModel::open(db_path) {
        Ok(model) => model,
        Err(error) => {
            eprintln!("Neizdevās atvērt misijas datubāzi: {error}");
            std::process::exit(1);
        }
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 770.0])
            .with_min_inner_size([780.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "UGV Mission Builder | P1",
        options,
        Box::new(move |cc| {
            configure_style(&cc.egui_ctx);
            Box::new(MissionApp { model, ..MissionApp::default() })
        }),
    )
}

fn configure_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(15, 17, 20);
    v.faint_bg_color = Color32::from_rgb(34, 38, 42);
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = Color32::from_rgb(42, 87, 124);
    v.window_rounding = egui::Rounding::same(0.0);
    v.menu_rounding = egui::Rounding::same(0.0);
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.inactive.bg_fill = Color32::from_rgb(39, 44, 49);
    v.widgets.hovered.bg_fill = Color32::from_rgb(52, 62, 71);
    v.widgets.active.bg_fill = Color32::from_rgb(48, 85, 115);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = egui::Rounding::same(0.0);
        w.bg_stroke = Stroke::new(1.0, LINE);
    }
    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    ctx.set_style(style);
}

fn panel() -> egui::Frame {
    egui::Frame::none()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, LINE))
        .inner_margin(egui::Margin::same(12.0))
}

fn heading(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).size(16.0).strong());
}

struct MissionApp {
    model: MissionModel,
    input: String,
    result: String,
    is_error: bool,
}

impl Default for MissionApp {
    fn default() -> Self {
        Self {
            model: MissionModel::default(),
            input: String::new(),
            result: "Gatavs. Ievadiet komandu, lai sāktu darbu.".to_owned(),
            is_error: false,
        }
    }
}

impl MissionApp {
    fn message(&mut self, text: impl Into<String>, error: bool) {
        self.result = text.into();
        self.is_error = error;
    }

    fn execute(&mut self) {
        match self.model.execute_text(&self.input) {
            Ok(text) => {
                self.input.clear();
                self.message(text, false);
            }
            Err(error) => self.message(error.to_string(), true),
        }
    }

    fn command_panel(&mut self, ui: &mut egui::Ui) {
        panel().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            heading(ui, "Komandas ievade");
            let mut execute = false;
            let mut undo = false;
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 208.0).max(100.0);
                let edit = ui.add_sized(
                    [width, 34.0],
                    egui::TextEdit::singleline(&mut self.input)
                        .font(egui::TextStyle::Monospace)
                        .hint_text(RichText::new("ADD GO_TO WP1").monospace()
                            .color(Color32::from_rgba_unmultiplied(158, 169, 180, 95))),
                );
                execute = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                execute |= ui.add(
                    egui::Button::new(RichText::new("Izpildīt").strong().color(Color32::WHITE))
                        .fill(Color32::from_rgb(39, 95, 140))
                        .min_size(egui::vec2(96.0, 34.0)),
                ).clicked();
                undo = ui.add_enabled(
                    self.model.can_undo(),
                    egui::Button::new("Atsaukt").min_size(egui::vec2(96.0, 34.0)),
                ).on_disabled_hover_text("Nav atsaucamu darbību vai notiek makro ieraksts.").clicked();
                if execute { edit.request_focus(); }
            });
            ui.label(RichText::new("ADD GO_TO WP1   |   ADD WAIT 10   |   ADD RETURN_HOME   |   LIST   |   DELETE 2").monospace().size(12.0).color(MUTED));
            if execute { self.execute(); }
            if undo {
                match self.model.undo() {
                    Ok(Some(text)) => self.message(text, false),
                    Ok(None) => {},
                    Err(error) => self.message(error.to_string(), true),
                }
            }
        });
    }

    fn result_panel(&self, ui: &mut egui::Ui) {
        panel().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                heading(ui, "Rezultāts");
                ui.label(RichText::new(if self.is_error { "KĻŪDA" } else { "INFORMĀCIJA" })
                    .size(11.0).color(if self.is_error { RED } else { GREEN }));
            });
            egui::ScrollArea::vertical().id_source("result").max_height(105.0).show(ui, |ui| {
                ui.set_min_height(42.0);
                ui.label(RichText::new(&self.result).monospace().color(if self.is_error { RED } else { TEXT }));
            });
        });
    }

    fn mission_panel(&self, ui: &mut egui::Ui) {
        panel().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            heading(ui, "Misijas komandas");
            ui.label(RichText::new(format!("Ieraksti: {}", self.model.entries().len())).color(MUTED));
            ui.separator();
            egui::ScrollArea::vertical().id_source("mission").max_height(285.0).show(ui, |ui| {
                ui.set_min_height(230.0);
                if self.model.entries().is_empty() {
                    ui.label(RichText::new("Saraksts ir tukšs.").color(MUTED));
                    return;
                }
                egui::Grid::new("mission_table").num_columns(2).striped(true)
                    .spacing([22.0, 8.0]).show(ui, |ui| {
                    ui.label(RichText::new("Nr.").strong().color(MUTED));
                    ui.label(RichText::new("Darbība").strong().color(MUTED));
                    ui.end_row();
                    for entry in self.model.entries() {
                        ui.label(RichText::new(format!("#{}", entry.id)).monospace().color(ACCENT));
                        ui.label(RichText::new(entry.step.to_string()).monospace());
                        ui.end_row();
                    }
                });
            });
        });
    }

    fn macro_panel(&mut self, ui: &mut egui::Ui) {
        panel().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            heading(ui, "Makro");
            let recording = self.model.recording();
            ui.horizontal(|ui| {
                if recording {
                    ui.label(RichText::new("IERAKSTS").strong().color(RED));
                } else {
                    ui.label(RichText::new("Gatavs").color(MUTED));
                }
                ui.label(format!("{} darbības", self.model.macro_steps().len()));
            });
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!recording, egui::Button::new("Sākt ierakstu")).clicked() {
                    self.model.start_recording();
                    self.message("Makro ieraksts sākts. Izpildiet vismaz divas datu izmaiņas.", false);
                }
                if ui.add_enabled(recording, egui::Button::new("Beigt ierakstu")).clicked() {
                    self.model.stop_recording();
                    let count = self.model.macro_steps().len();
                    self.message(format!("Makro ieraksts pabeigts. Saglabātas {count} darbības."), false);
                }
                if ui.add_enabled(self.model.can_play(), egui::Button::new("Palaist makro"))
                    .on_disabled_hover_text("Makro ir tukšs vai notiek ieraksts.").clicked() {
                    if let Some(report) = self.model.play_macro() {
                        if let Some(error) = report.error {
                            self.message(format!("Makro apturēts {}. solī: {}. Izpildītas {}/{} darbības; tās var atsaukt.", report.completed + 1, error, report.completed, report.total), true);
                        } else {
                            self.message(format!("Makro pabeigts: {}/{} darbības.", report.completed, report.total), false);
                        }
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().id_source("macro_steps").max_height(105.0).show(ui, |ui| {
                ui.set_min_height(58.0);
                if self.model.macro_steps().is_empty() {
                    ui.label(RichText::new("Nav ierakstītu darbību.").color(MUTED));
                }
                for (i, step) in self.model.macro_steps().iter().enumerate() {
                    ui.label(RichText::new(format!("{}. {}", i + 1, step)).monospace());
                }
            });
        });
    }

    fn history_panel(&self, ui: &mut egui::Ui) {
        panel().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            heading(ui, "Darbību vēsture");
            ui.label(RichText::new(format!("Atsaucamas izmaiņas: {}", self.model.history_len())).color(MUTED));
            egui::ScrollArea::vertical().id_source("history").max_height(100.0).show(ui, |ui| {
                ui.set_min_height(48.0);
                if self.model.history_len() == 0 {
                    ui.label(RichText::new("Vēsture ir tukša.").color(MUTED));
                }
                for line in self.model.history_lines() {
                    ui.label(RichText::new(line).monospace());
                }
            });
        });
    }
}

impl eframe::App for MissionApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("header").frame(
            egui::Frame::none().fill(PANEL).inner_margin(egui::Margin::same(14.0)),
        ).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("UGV").size(21.0).strong().color(ACCENT));
                ui.label(RichText::new("MISSION BUILDER").size(21.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("P1 / BEZSAISTES REŽĪMS").size(12.0).color(MUTED));
                });
            });
            ui.label(RichText::new("Misijas komandu konstruktors · lokāls demonstrācijas prototips").size(12.0).color(MUTED));
        });
        egui::CentralPanel::default().frame(
            egui::Frame::none().fill(BG).inner_margin(egui::Margin::same(14.0)),
        ).show(ctx, |ui| {
            egui::ScrollArea::vertical().id_source("main_scroll").show(ui, |ui| {
                self.command_panel(ui);
                self.result_panel(ui);
                ui.columns(2, |columns| {
                    self.mission_panel(&mut columns[0]);
                    self.macro_panel(&mut columns[1]);
                    self.history_panel(&mut columns[1]);
                });
                ui.label(RichText::new("Misija tiek saglabāta SQLite datubāzē. Vēsture un makro — tikai šajā sesijā.")
                    .size(12.0).color(MUTED));
            });
        });
    }
}

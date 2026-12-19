//! Barcode-Leser – Fenster (entspricht `barcode.py`, `mainwindow/m_window.py`,
//! `find_json_file/search_json.py` und `info/i_window.py`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod edit_menu;

use barcode_rust::barcode::{BarcodeProcessor, Decoded};
use barcode_rust::config::ConfigFile;
use barcode_rust::logging;
use barcode_rust::search::ArticleSearch;
use eframe::egui::{
    self, Align, Color32, Id, Layout, Pos2, Rect, Stroke, StrokeKind, UiBuilder, vec2,
};
use log::{error, info, warn};

const LOG_MAIN: &str = "MainWindow";
const LOG_DIALOG: &str = "FileOpenDialog";

const WINDOW_WIDTH: f32 = 700.0;
const MENU_HEIGHT: f32 = 24.0;
const CONTENT_HEIGHT: f32 = 294.0;
const STATUS_HEIGHT: f32 = 22.0;

const INFO_TEXT: &str = "Der Barcode-Leser ist eine Desktop-Anwendung, die in Rust entwickelt wurde und es \
Benutzern ermöglicht, Barcode-Daten einzugeben und zu verarbeiten. Die Anwendung kann verschiedene \
Barcode-Informationen wie GTIN, Seriennummern, Referenznummern und Ablaufdaten extrahieren und anzeigen.\n\n(C) 2025 Brady";

const FILTERS: [&str; 5] = [
    "Alle Dateien (*.*)",
    "Textdateien (*.txt)",
    "Python-Dateien (*.py)",
    "JSON-Dateien (*.json)",
    "CSV-Dateien (*.csv)",
];

/// Welcher Wert nach dem Lesen in die Zwischenablage kommt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CopyChoice {
    Ref,
    Gtin,
}

/// Zustand des Dialogs „json-Datei auswählen“ (bleibt zwischen zwei Aufrufen erhalten).
struct FileDialog {
    open: bool,
    selected: Option<String>,
    filter: usize,
    status: &'static str,
}

struct BarcodeApp {
    barcode: String,
    gtin: String,
    serial: String,
    expire: String,
    ref_nr: String,
    valid_visible: bool,
    copy_choice: CopyChoice,
    processor: BarcodeProcessor,
    search: ArticleSearch,
    data_file: String,
    config: ConfigFile,
    show_info: bool,
    file_dialog: FileDialog,
    focus_barcode: bool,
}

impl BarcodeApp {
    fn new(config: ConfigFile) -> Self {
        let (data_file, search) = match config.read() {
            Ok(path) => {
                let search = ArticleSearch::load(&path);
                (path, search)
            }
            Err(e) => {
                error!(target: LOG_MAIN, "Konfigurationsdatei {} nicht lesbar: {e}", config.path.display());
                (String::new(), ArticleSearch::empty())
            }
        };
        BarcodeApp {
            barcode: String::new(),
            gtin: String::new(),
            serial: String::new(),
            expire: String::new(),
            ref_nr: String::new(),
            valid_visible: false,
            copy_choice: CopyChoice::Ref,
            processor: BarcodeProcessor::new(),
            search,
            data_file,
            config,
            show_info: false,
            file_dialog: FileDialog {
                open: false,
                selected: None,
                filter: 0,
                status: "Bereit",
            },
            focus_barcode: true,
        }
    }

    fn clear_fields(&mut self) {
        self.gtin.clear();
        self.expire.clear();
        self.serial.clear();
        self.ref_nr.clear();
        self.valid_visible = false;
    }

    fn copy_to_clipboard(&self, ctx: &egui::Context) {
        let value = match self.copy_choice {
            CopyChoice::Ref => &self.ref_nr,
            CopyChoice::Gtin => &self.gtin,
        };
        if !value.is_empty() {
            ctx.copy_text(value.clone());
        }
    }

    /// Knopf „Lesen“.
    fn barcode_decode(&mut self, ctx: &egui::Context) {
        self.clear_fields();
        let barcode = self.barcode.clone();
        if barcode.is_empty() {
            warn!(target: LOG_MAIN, "Kein Barcode eingegeben");
            return;
        }
        info!(target: LOG_MAIN, "Verarbeite Barcode: {barcode}");
        match self.processor.process_barcode(&barcode) {
            Ok(decoded) => self.update_with_barcode_data(decoded, ctx),
            Err(e) => error!(target: LOG_MAIN, "Fehler bei der Barcode-Verarbeitung: {e}"),
        }
    }

    fn update_with_barcode_data(&mut self, d: Decoded, ctx: &egui::Context) {
        self.gtin = d.gtin.clone();
        self.expire = d.expires.clone();
        self.serial = d.serial.clone();
        self.barcode.clear();
        match self.search.search_refnumber(&d.gtin) {
            Ok(r) => self.ref_nr = r,
            Err(e) => {
                error!(target: LOG_MAIN, "Fehler bei der Barcode-Verarbeitung: {e}");
                return;
            }
        }
        self.valid_visible = d.valid;
        self.copy_to_clipboard(ctx);
        self.focus_barcode = true;
        info!(
            target: LOG_MAIN,
            "Barcode erfolgreich verarbeitet - GTIN: {}, Ablauf: {}, Serial: {}", d.gtin, d.expires, d.serial
        );
    }

    /// Knopf „<<“: GTIN zur eingegebenen Ref-Nummer suchen.
    fn reverse_search(&mut self, ctx: &egui::Context) {
        let reference = self.ref_nr.clone();
        self.clear_fields();
        if reference.is_empty() {
            warn!(target: LOG_MAIN, "Keine Ref-Nr. eingegeben");
            return;
        }
        info!(target: LOG_MAIN, "Verarbeite Ref-Nr.: {reference}");
        let gtin = match self.search.search_gtin(&reference) {
            Ok(g) => g,
            Err(e) => {
                error!(target: LOG_MAIN, "Fehler bei der Ref-Nr-Verarbeitung: {e}");
                return;
            }
        };
        match self.processor.gtin_validator.validate_gtin(&gtin) {
            Ok(true) => {
                self.gtin = gtin;
                self.valid_visible = true;
                info!(target: LOG_MAIN, "Ref-Nr. erfolgreich verarbeitet - Ref: {reference}");
                self.copy_to_clipboard(ctx);
            }
            Ok(false) => {
                info!(target: LOG_MAIN, "Ref-Nr. nicht gefunden - Ref: {reference}");
                self.valid_visible = false;
            }
            Err(e) => error!(target: LOG_MAIN, "Fehler bei der Ref-Nr-Verarbeitung: {e}"),
        }
    }

    /// Neue json-Datei aus dem Dialog übernehmen.
    fn handle_file_opened(&mut self, path: String) {
        match ArticleSearch::try_load(&path) {
            Ok(search) => {
                self.search = search;
                self.data_file = path.clone();
                info!(target: LOG_MAIN, "Daten erfolgreich aus Datei geladen: {path}");
            }
            Err(e) => {
                self.search = ArticleSearch::empty();
                self.data_file = path.clone();
                error!(target: LOG_MAIN, "Fehler beim Laden der Datei {path}: {e}");
            }
        }
    }

    fn browse_file(&mut self) {
        let mut dialog = rfd::FileDialog::new().set_title("Datei auswählen");
        // Unter macOS würde ein Filter die Auswahl auf .json beschränken; dort wie im Original alle Dateien.
        if !cfg!(target_os = "macos") {
            dialog = dialog
                .add_filter("Alle Dateien (*.*)", &["*"])
                .add_filter("JSON-Dateien (*.json)", &["json"]);
        }
        if let Some(path) = dialog.pick_file() {
            let path = path.to_string_lossy().into_owned();
            self.file_dialog.selected = Some(path.clone());
            self.file_dialog.status = "Datei ausgewählt";
            if let Err(e) = self.config.write(&path) {
                error!(target: LOG_DIALOG, "{} konnte nicht geschrieben werden: {e}", self.config.path.display());
            }
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Datei", |ui| {
                if ui.button("json-Datei auswählen").clicked() {
                    self.file_dialog.open = true;
                    ui.close();
                }
                ui.separator();
                if ui.button("Beenden").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("?", |ui| {
                if ui.button("Über Barcode-Leser").clicked() {
                    self.show_info = true;
                    ui.close();
                }
            });
        });
    }

    fn main_form(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let origin = ui.max_rect().min;
        let at =
            |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(origin + vec2(x, y), vec2(w, h));
        let label = |ui: &mut egui::Ui, rect: Rect, text: &str| {
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.label(text);
                },
            );
        };
        let line_edit = |ui: &mut egui::Ui, rect: Rect, text: &mut String, id: &str| {
            edit_menu::field(ui, Some(rect), id, text)
        };

        // Barcode
        label(ui, at(40.0, 70.0, 91.0, 21.0), "Barcode:");
        let barcode_resp = line_edit(
            ui,
            at(150.0, 70.0, 371.0, 21.0),
            &mut self.barcode,
            "barcode",
        );
        if barcode_resp.changed() && !self.barcode.is_empty() {
            self.clear_fields();
        }
        if self.focus_barcode {
            barcode_resp.request_focus();
            self.focus_barcode = false;
        }
        if ui
            .put(at(540.0, 50.0, 131.0, 61.0), egui::Button::new("Lesen"))
            .clicked()
        {
            self.barcode_decode(&ctx);
        }

        // Ref-Nummer mit Auswahl „in die Zwischenablage“
        label(ui, at(40.0, 130.0, 91.0, 21.0), "Ref-Nummer:");
        ui.put(
            at(130.0, 130.0, 16.0, 20.0),
            egui::RadioButton::new(self.copy_choice == CopyChoice::Ref, ""),
        )
        .on_hover_text("Ref-Nummer in die Zwischenablage kopieren")
        .clicked()
        .then(|| self.copy_choice = CopyChoice::Ref);
        line_edit(ui, at(150.0, 130.0, 301.0, 21.0), &mut self.ref_nr, "ref");
        if ui
            .put(at(460.0, 120.0, 51.0, 41.0), egui::Button::new("<<"))
            .clicked()
        {
            self.reverse_search(&ctx);
        }

        // GTIN
        label(ui, at(40.0, 170.0, 58.0, 21.0), "GTIN:");
        ui.put(
            at(130.0, 170.0, 16.0, 20.0),
            egui::RadioButton::new(self.copy_choice == CopyChoice::Gtin, ""),
        )
        .on_hover_text("GTIN in die Zwischenablage kopieren")
        .clicked()
        .then(|| self.copy_choice = CopyChoice::Gtin);
        line_edit(ui, at(150.0, 170.0, 301.0, 21.0), &mut self.gtin, "gtin");
        if self.valid_visible {
            let rect = at(470.0, 170.0, 31.0, 21.0);
            let visuals = ui.visuals().clone();
            ui.painter().rect_stroke(
                rect,
                0.0,
                Stroke::new(1.0, visuals.weak_text_color()),
                StrokeKind::Inside,
            );
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "i.O.",
                egui::TextStyle::Body.resolve(ui.style()),
                visuals.text_color(),
            );
        }

        // Seriennummer, Ablaufdatum
        label(ui, at(40.0, 210.0, 111.0, 21.0), "Seriennummer:");
        line_edit(
            ui,
            at(150.0, 210.0, 301.0, 21.0),
            &mut self.serial,
            "serial",
        );
        label(ui, at(40.0, 250.0, 101.0, 21.0), "Ablaufdatum:");
        line_edit(
            ui,
            at(150.0, 250.0, 151.0, 21.0),
            &mut self.expire,
            "expire",
        );

        if ui
            .put(at(570.0, 240.0, 101.0, 32.0), egui::Button::new("Fertig"))
            .clicked()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn info_window(&mut self, ctx: &egui::Context) {
        if !self.show_info {
            return;
        }
        let modal = egui::Modal::new(Id::unique("info")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.strong("Info");
            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(360.0);
                ui.set_min_height(180.0);
                ui.add(egui::Label::new(INFO_TEXT).wrap());
            });
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_sized([101.0, 32.0], egui::Button::new("Fertig"))
                    .clicked()
            })
            .inner
        });
        if modal.inner || modal.should_close() {
            self.show_info = false;
        }
    }

    fn file_open_dialog(&mut self, ctx: &egui::Context) {
        if !self.file_dialog.open {
            return;
        }
        let mut browse = false;
        let mut accept = false;
        let mut cancel = false;
        let modal = egui::Modal::new(Id::unique("file_open")).show(ctx, |ui| {
            ui.set_width(580.0);
            ui.strong("json-Datei auswählen");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_sized([40.0, 30.0], egui::Label::new("Pfad:"));
                let mut shown: &str = self.file_dialog.selected.as_deref().unwrap_or("");
                edit_menu::field(ui, None, "path", &mut shown);
                browse = ui
                    .add_sized([100.0, 30.0], egui::Button::new("Durchsuchen..."))
                    .clicked();
            });
            ui.add_space(6.0);
            ui.group(|ui| {
                ui.set_width(560.0);
                ui.label("Dateifilter");
                egui::ComboBox::from_id_salt("filter")
                    .width(540.0)
                    .selected_text(FILTERS[self.file_dialog.filter])
                    .show_index(ui, &mut self.file_dialog.filter, FILTERS.len(), |i| {
                        FILTERS[i]
                    });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.colored_label(Color32::GRAY, self.file_dialog.status);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    cancel = ui
                        .add_sized([80.0, 30.0], egui::Button::new("Abbrechen"))
                        .clicked();
                    accept = ui
                        .add_enabled(
                            self.file_dialog.selected.is_some(),
                            egui::Button::new("Auswählen").min_size(vec2(80.0, 30.0)),
                        )
                        .clicked();
                });
            });
        });
        if browse {
            self.browse_file();
        }
        if accept {
            self.file_dialog.open = false;
            if let Some(path) = self.file_dialog.selected.clone() {
                self.handle_file_opened(path);
            }
        } else if cancel || modal.should_close() {
            self.file_dialog.open = false;
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            let text = if self.search.article_count() > 0 {
                format!("{} Artikel geladen", self.search.article_count())
            } else if self.data_file.is_empty() {
                "Keine json-Datei eingestellt".to_string()
            } else {
                "json-Datei konnte nicht geladen werden".to_string()
            };
            ui.small(text).on_hover_text(&self.data_file);
        });
    }
}

impl eframe::App for BarcodeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("status")
            .exact_size(STATUS_HEIGHT)
            .show(ui, |ui| self.status_bar(ui));
        egui::CentralPanel::default_margins()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(0.0))
            .show(ui, |ui| self.main_form(ui));
        self.info_window(&ctx);
        self.file_open_dialog(&ctx);
    }
}

/// Programmsymbol (Fenster, Dock unter macOS, Taskleiste unter Windows).
fn app_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default()
}

fn main() -> eframe::Result {
    let config = ConfigFile::locate();
    logging::init(config.path.with_file_name(logging::LOG_FILE));
    let app = BarcodeApp::new(config);

    let size = [WINDOW_WIDTH, MENU_HEIGHT + CONTENT_HEIGHT + STATUS_HEIGHT];
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Barcode-Leser")
            .with_inner_size(size)
            .with_min_inner_size(size)
            .with_max_inner_size(size)
            .with_resizable(false)
            .with_position(Pos2::new(200.0, 200.0))
            .with_icon(app_icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("Barcode-Leser", options, Box::new(|_cc| Ok(Box::new(app))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, pos2};

    #[test]
    fn lesen_per_mausklick_und_naechster_scan() {
        let ctx = egui::Context::default();
        let mut app = BarcodeApp::new(ConfigFile::at("tests/fixtures/ohne-konfiguration.cfg"));
        let frame = |app: &mut BarcodeApp, events| {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(700., 340.))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::Panel::top("menu").show(ui, |ui| app.menu_bar(ui));
                    egui::Panel::bottom("status")
                        .exact_size(STATUS_HEIGHT)
                        .show(ui, |ui| app.status_bar(ui));
                    egui::CentralPanel::default_margins()
                        .frame(egui::Frame::central_panel(ui.style()).inner_margin(0.0))
                        .show(ui, |ui| app.main_form(ui));
                },
            )
        };
        frame(&mut app, vec![]);
        frame(
            &mut app,
            vec![Event::Text("01040265752473701729113021240606/3768".into())],
        );
        let click = |pos, pressed| {
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]
        };
        for pos in [pos2(138., 204.), pos2(605., 104.)] {
            frame(&mut app, click(pos, true));
            frame(&mut app, click(pos, false));
        }
        assert_eq!(app.copy_choice, CopyChoice::Gtin);
        assert!(app.barcode.is_empty() && app.valid_visible);
        assert_eq!(app.gtin, "04026575247370");
        assert_eq!(app.serial, "240606/3768");
        assert_eq!(app.expire, "2029-11-30");
        frame(&mut app, vec![]);
        frame(&mut app, vec![Event::Text("01".into())]);
        assert_eq!(app.barcode, "01");
        assert!(app.gtin.is_empty() && app.serial.is_empty() && app.expire.is_empty());
        assert!(!app.valid_visible);
    }
}

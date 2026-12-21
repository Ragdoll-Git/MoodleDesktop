#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Moodle Desktop en Rust: tray + Alt+Shift+Z -> captura -> overlay -> IA con fallback.
mod capture;
mod config;
mod hotkey;
mod providers;
mod system;
#[cfg_attr(windows, path = "win.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
mod plat;

use eframe::egui::{self, Color32, Key, RichText};
use global_hotkey::GlobalHotKeyManager;
use serde_json::json;
use std::cell::RefCell;
use std::sync::{Arc, Mutex, OnceLock};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

/// Captura lista para mostrar. El PNG+base64 se codifica en segundo plano mientras el
/// usuario escribe (Python lo hace antes de mostrar el overlay).
struct Shot {
    theme: &'static str,
    b64: Arc<OnceLock<String>>,
}

pub enum Pos {
    BottomCenter,
    BottomLeft,
    Center,
}

#[derive(Default)]
struct Inbox {
    shot: Option<Shot>,
    open_settings: bool,
    result: Option<Result<(String, String), String>>,
    update_check: Option<Result<Option<(String, String)>, String>>,
    update_installed: Option<Result<(), String>>,
    capture_error: Option<String>,
}

/// Lo que comparten el hilo de UI, el hotkey, el tray y los hilos de trabajo (uno por proceso).
struct Shared {
    ctx: egui::Context,
    inbox: Mutex<Inbox>,
}
static SHARED: OnceLock<Shared> = OnceLock::new();
fn shared() -> &'static Shared {
    SHARED.get().expect("Shared se inicializa en App::new")
}

impl Shared {
    fn on_hotkey(&'static self) {
        if plat::is_visible() {
            plat::hide();
            return;
        }
        std::thread::spawn(move || {
            let img = match capture::grab() {
                Ok(i) => i,
                Err(e) => {
                    self.inbox.lock().unwrap().capture_error = Some(format!("No se pudo capturar la pantalla: {e}"));
                    return plat::place(420.0, 260.0, Pos::BottomCenter);
                }
            };
            let b64 = Arc::new(OnceLock::new());
            self.inbox.lock().unwrap().shot = Some(Shot { theme: capture::theme(&img), b64: b64.clone() });
            plat::place(400.0, 150.0, Pos::BottomCenter);
            self.ctx.request_repaint();
            let _ = b64.set(capture::b64(&capture::png(&img)));
        });
    }
    fn open_settings(&self) {
        self.inbox.lock().unwrap().open_settings = true;
        plat::place(460.0, 540.0, Pos::Center);
        self.ctx.request_repaint();
    }
}

/// OVERLAY_OPACITY (compartida con Python): porcentaje 30-100 del fondo del overlay.
fn opacity() -> u8 {
    config::get("OVERLAY_OPACITY").and_then(|v| v.as_f64()).unwrap_or(85.0).clamp(30.0, 100.0) as u8
}

#[derive(PartialEq, Clone, Copy, Default)]
enum Mode {
    #[default]
    Hidden,
    Ask,
    Pill,
    Answer,
    Settings,
}

#[derive(Default)]
struct App {
    _hotkeys: Option<GlobalHotKeyManager>, // vivo mientras viva la app
    mode: Mode,
    shot: Option<Shot>,
    focus_input: bool,
    // overlay
    prompts: Vec<config::Prompt>,
    prompt_idx: usize, // 0 = "Prompt..."
    provider: String,
    use_mcp: bool,
    question: String,
    answer: Option<Result<(String, String), String>>,
    opacity: u8, // en Settings es borrador con preview en vivo
    // settings (borrador)
    keys: [String; 3],
    mcp_enabled: bool,
    mcp_mode: String,
    mcp_url: String,
    edit_prompts: Vec<config::Prompt>,
    sel_prompt: Option<usize>,
    tab: u8,
    autostart: bool,
    // actualizaciones
    update_status: String,
    update_url: Option<String>,
    update_busy: bool,
}

thread_local! {
    static TRAY: RefCell<Option<TrayIcon>> = const { RefCell::new(None) };
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        plat::init(cc)?;
        let _ = SHARED.set(Shared { ctx: cc.egui_ctx.clone(), inbox: Default::default() });
        let hotkeys = hotkey::start(|| shared().on_hotkey())?;

        let settings_item = MenuItem::new("Configuración", true, None);
        let quit_item = MenuItem::new("Salir", true, None);
        let menu = Menu::new();
        menu.append_items(&[&settings_item, &PredefinedMenuItem::separator(), &quit_item])?;
        let (sid, qid) = (settings_item.id().clone(), quit_item.id().clone());
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            if e.id == qid {
                TRAY.with(|t| t.borrow_mut().take()); // quita el ícono antes de salir
                std::process::exit(0);
            } else if e.id == sid {
                shared().open_settings();
            }
        })));
        let png = image::load_from_memory(include_bytes!("../../PC/images/icon48.png"))?.into_rgba8();
        let (w, h) = png.dimensions();
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Moodle Desktop IA")
            .with_icon(Icon::from_rgba(png.into_raw(), w, h)?)
            .build();
        match tray {
            Ok(t) => TRAY.with(|c| *c.borrow_mut() = Some(t)),
            // Linux sin bandeja (sin sesión D-Bus o sin host StatusNotifier): sigue andando el hotkey.
            Err(e) => {
                eprintln!("[WARN] Sin ícono en la bandeja ({e}). Configuración: --settings");
                if std::env::args().all(|a| a != "--settings") && cfg!(target_os = "linux") {
                    shared().open_settings(); // si no, no habría forma de llegar a Configuración
                }
            }
        }
        if std::env::args().any(|a| a == "--settings") {
            shared().open_settings();
        }

        cc.egui_ctx.set_theme(egui::Theme::Dark);
        Ok(App { _hotkeys: hotkeys, ..Default::default() })
    }

    fn hide(&mut self) {
        self.mode = Mode::Hidden;
        plat::hide();
    }

    fn take_inbox(&mut self, ctx: &egui::Context) {
        let mut inbox = shared().inbox.lock().unwrap();
        if let Some(shot) = inbox.shot.take() {
            ctx.set_theme(if shot.theme == "light" { egui::Theme::Light } else { egui::Theme::Dark });
            self.shot = Some(shot);
            self.prompts = config::prompts();
            self.provider = Some(config::get_str("preferredProvider")).filter(|p| providers::PROVIDERS.contains(&p.as_str())).unwrap_or("gemini".into());
            self.use_mcp = config::get_bool("MCP_ENABLED");
            self.answer = None;
            // Auto-selecciona el primer prompt, como la versión Python.
            self.prompt_idx = if self.prompts.is_empty() { 0 } else { 1 };
            self.question = self.prompts.first().map(|p| p.text.clone()).unwrap_or_default();
            self.mode = Mode::Ask;
            self.focus_input = true;
            self.opacity = opacity();
        }
        if std::mem::take(&mut inbox.open_settings) {
            self.keys = providers::PROVIDERS.map(|p| config::secret(providers::key_name(p)));
            self.mcp_enabled = config::get_bool("MCP_ENABLED");
            self.mcp_mode = Some(config::get_str("MCP_MODE")).filter(|m| !m.is_empty()).unwrap_or("local".into());
            self.mcp_url = config::get_str("MCP_URL");
            self.edit_prompts = config::prompts();
            self.sel_prompt = None;
            self.mode = Mode::Settings;
            self.opacity = opacity();
            self.autostart = system::autostart_enabled();
        }
        if let Some(r) = inbox.result.take() {
            self.answer = Some(r);
        }
        if let Some(e) = inbox.capture_error.take() {
            (self.answer, self.mode, self.opacity) = (Some(Err(e)), Mode::Answer, opacity());
        }
        if let Some(r) = inbox.update_check.take() {
            self.update_busy = false;
            (self.update_status, self.update_url) = match r {
                Ok(Some((tag, url))) => (format!("Hay una versión nueva: {tag}"), Some(url)),
                Ok(None) => ("Ya tenés la última versión.".into(), None),
                Err(e) => (format!("No se pudo buscar: {e}"), None),
            };
        }
        match inbox.update_installed.take() {
            Some(Ok(())) => {
                TRAY.with(|t| t.borrow_mut().take());
                std::process::exit(0); // la versión nueva ya se está abriendo
            }
            Some(Err(e)) => (self.update_busy, self.update_status) = (false, format!("Error al actualizar: {e}")),
            None => {}
        }
    }

    fn send(&mut self) {
        let q = self.question.trim().to_string();
        if q.is_empty() {
            return;
        }
        let Some(shot) = &self.shot else {
            self.answer = Some(Err("No hay captura de pantalla en memoria.".into()));
            self.mode = Mode::Answer;
            return;
        };
        let (b64, provider, mcp) = (shot.b64.clone(), self.provider.clone(), self.use_mcp);
        self.answer = None;
        self.mode = Mode::Pill;
        plat::place(44.0, 44.0, Pos::BottomLeft);
        std::thread::spawn(move || {
            let r = providers::process_question(&q, Some(b64.wait()), &provider, mcp);
            shared().inbox.lock().unwrap().result = Some(r);
            shared().ctx.request_repaint();
        });
    }

    fn header_close(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("x").on_hover_text("Cerrar").clicked() {
                self.hide();
            }
        });
    }

    fn ask_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let sel = if self.prompt_idx == 0 { "Prompt...".to_string() } else { self.prompts[self.prompt_idx - 1].title.clone() };
            egui::ComboBox::from_id_salt("prompt").selected_text(sel).width(120.0).show_ui(ui, |ui| {
                for (i, p) in self.prompts.iter().enumerate() {
                    if ui.selectable_label(self.prompt_idx == i + 1, &p.title).clicked() {
                        self.prompt_idx = i + 1;
                        self.question = p.text.clone();
                        self.focus_input = true;
                    }
                }
            });
            let before = self.provider.clone();
            egui::ComboBox::from_id_salt("provider").selected_text(&self.provider).show_ui(ui, |ui| {
                for p in providers::PROVIDERS {
                    ui.selectable_value(&mut self.provider, p.to_string(), p);
                }
            });
            if before != self.provider {
                config::set("preferredProvider", json!(self.provider));
            }
            ui.checkbox(&mut self.use_mcp, "MCP");
            self.header_close(ui);
        });
        // Enter envía, Shift+Enter agrega línea: sacamos el Enter antes de que lo vea el TextEdit.
        let id = egui::Id::unique("question");
        let enter = ui.memory(|m| m.has_focus(id))
            && ui.input_mut(|i| {
                let n = i.events.len();
                i.events.retain(|e| !matches!(e, egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if !modifiers.shift));
                n != i.events.len()
            });
        ui.horizontal(|ui| {
            let te = egui::TextEdit::multiline(&mut self.question)
                .id(id)
                .hint_text("Escribe tu pregunta... (Shift+Enter para nueva línea, Enter para enviar)")
                .desired_rows(3)
                .desired_width(ui.available_width() - 60.0);
            let r = egui::ScrollArea::vertical().max_height(64.0).show(ui, |ui| ui.add(te)).inner;
            if std::mem::take(&mut self.focus_input) {
                r.request_focus();
            }
            if ui.add_sized([50.0, 40.0], egui::Button::new("Enviar")).clicked() || enter {
                self.send();
            }
        });
    }

    fn pill_ui(&mut self, ui: &mut egui::Ui) {
        ui.centered_and_justified(|ui| match &self.answer {
            None => {
                ui.spinner().on_hover_text(format!("Analizando con {}...", self.provider));
            }
            Some(r) => {
                // Círculo dibujado: el "●" no está en las fuentes por defecto de egui.
                let resp = ui.allocate_response(ui.available_size(), egui::Sense::click());
                let color = if r.is_ok() { Color32::from_rgb(0x22, 0xc5, 0x5e) } else { Color32::from_rgb(0xef, 0x44, 0x44) };
                ui.painter().circle_filled(resp.rect.center(), 8.0, color);
                if resp.on_hover_text("Respuesta lista — Click para ver").clicked() {
                    self.mode = Mode::Answer;
                    plat::place(420.0, 260.0, Pos::BottomCenter);
                }
            }
        });
    }

    fn answer_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| self.header_close(ui));
        egui::ScrollArea::vertical().show(ui, |ui| match &self.answer {
            Some(Ok((text, model))) => {
                ui.label(format!("[{model}]\n\n{text}"));
            }
            Some(Err(e)) => {
                ui.label(RichText::new(format!("Error: {e}")).color(Color32::from_rgb(0xef, 0x44, 0x44)).strong());
            }
            None => {}
        });
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, 0, "General / APIs");
            ui.selectable_value(&mut self.tab, 1, "Mis Prompts");
            ui.selectable_value(&mut self.tab, 2, "Actualizaciones");
            ui.label(format!("v{}", env!("CARGO_PKG_VERSION")));
            self.header_close(ui);
        });
        ui.separator();
        let bottom = 36.0;
        egui::ScrollArea::vertical().max_height(ui.available_height() - bottom).show(ui, |ui| {
            if self.tab == 0 {
                for (label, k) in ["Google Gemini API Key:", "Groq API Key:", "Nvidia API Key:"].iter().zip(&mut self.keys) {
                    ui.label(*label);
                    ui.add(egui::TextEdit::singleline(k).password(true).desired_width(f32::INFINITY));
                }
                ui.separator();
                ui.label("Contexto MCP");
                ui.checkbox(&mut self.mcp_enabled, "Activar MCP");
                ui.horizontal(|ui| {
                    ui.label("Modo MCP:");
                    ui.selectable_value(&mut self.mcp_mode, "local".into(), "local");
                    ui.selectable_value(&mut self.mcp_mode, "online".into(), "online");
                });
                ui.label("URL MCP:");
                ui.add(egui::TextEdit::singleline(&mut self.mcp_url).desired_width(f32::INFINITY));
                ui.separator();
                ui.add(egui::Slider::new(&mut self.opacity, 30..=100).suffix("%").text("Opacidad del overlay"));
                if !config::is_portable() {
                    let label = if cfg!(windows) { "Iniciar automáticamente con Windows" } else { "Iniciar automáticamente al iniciar sesión" };
                    ui.checkbox(&mut self.autostart, label);
                }
            } else if self.tab == 2 {
                self.updates_ui(ui);
            } else {
                egui::ScrollArea::vertical().id_salt("plist").max_height(120.0).show(ui, |ui| {
                    for (i, p) in self.edit_prompts.iter().enumerate() {
                        if ui.selectable_label(self.sel_prompt == Some(i), &p.title).clicked() {
                            self.sel_prompt = Some(i);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Añadir Nuevo").clicked() {
                        self.edit_prompts.push(config::Prompt { title: "Nuevo Prompt".into(), text: "...".into() });
                        self.sel_prompt = Some(self.edit_prompts.len() - 1);
                    }
                    if ui.button("Eliminar Seleccionado").clicked() {
                        if let Some(i) = self.sel_prompt.take() {
                            self.edit_prompts.remove(i);
                        }
                    }
                });
                if let Some(p) = self.sel_prompt.and_then(|i| self.edit_prompts.get_mut(i)) {
                    ui.label("Título:");
                    ui.add(egui::TextEdit::singleline(&mut p.title).desired_width(f32::INFINITY));
                    ui.label("Contenido del Prompt:");
                    ui.add(egui::TextEdit::multiline(&mut p.text).desired_rows(8).desired_width(f32::INFINITY));
                }
            }
        });
        ui.separator();
        if ui.add_sized([ui.available_width(), 28.0], egui::Button::new("Guardar Todo y Cerrar")).clicked() {
            for (p, v) in providers::PROVIDERS.iter().zip(&self.keys) {
                let name = providers::key_name(p);
                if config::secret(name) != v.trim() {
                    config::set_secret(name, v.trim());
                }
            }
            config::set("MCP_ENABLED", json!(self.mcp_enabled));
            config::set("MCP_MODE", json!(self.mcp_mode));
            config::set("MCP_URL", json!(self.mcp_url.trim()));
            config::set("OVERLAY_OPACITY", json!(self.opacity));
            config::set_prompts(self.edit_prompts.iter().map(|p| config::Prompt { title: p.title.trim().into(), text: p.text.trim().into() }).collect());
            if !config::is_portable() && self.autostart != system::autostart_enabled() {
                system::set_autostart(self.autostart);
            }
            self.hide();
        }
    }
}

impl App {
    fn updates_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(format!("Versión actual: {}", env!("CARGO_PKG_VERSION")));
        ui.add_enabled_ui(!self.update_busy, |ui| {
            if ui.button("Buscar actualizaciones").clicked() {
                (self.update_busy, self.update_status, self.update_url) = (true, "Buscando...".into(), None);
                std::thread::spawn(|| {
                    shared().inbox.lock().unwrap().update_check = Some(system::check());
                    shared().ctx.request_repaint();
                });
            }
            if let Some(url) = self.update_url.clone() {
                if ui.button("Descargar e instalar").clicked() {
                    (self.update_busy, self.update_status) = (true, "Descargando...".into());
                    std::thread::spawn(move || {
                        shared().inbox.lock().unwrap().update_installed = Some(system::install(&url));
                        shared().ctx.request_repaint();
                    });
                }
            }
        });
        if self.update_busy {
            ui.spinner();
        }
        ui.label(&self.update_status);
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4] // la ventana es transparente: el fondo lo pone el panel (con alpha)
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.take_inbox(&ctx);
        // eframe hace set_visible(true) tras el primer frame aunque se pida with_visible(false):
        // re-ocultamos en el frame siguiente.
        if self.mode == Mode::Hidden && plat::is_visible() {
            plat::hide();
            ctx.request_repaint();
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide();
        }
        if self.mode != Mode::Settings && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.hide();
        }
        let c = ui.visuals().panel_fill;
        let fill = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (self.opacity as u32 * 255 / 100) as u8);
        let frame = egui::Frame::central_panel(ui.style()).fill(fill).corner_radius(10);
        egui::CentralPanel::default().frame(frame).show(ui, |ui| match self.mode {
            Mode::Hidden => {}
            Mode::Ask => self.ask_ui(ui),
            Mode::Pill => self.pill_ui(ui),
            Mode::Answer => self.answer_ui(ui),
            Mode::Settings => self.settings_ui(ui),
        });
    }
}

fn main() -> eframe::Result {
    system::after_start();
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--portable") {
        unsafe { std::env::set_var("MOODLE_DESKTOP_PORTABLE", "1") }; // un solo hilo todavía
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Moodle Desktop IA")
            .with_inner_size([400.0, 150.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_visible(false)
            .with_position([-10000.0, -10000.0]), // el primer frame (que eframe muestra) cae fuera de pantalla
        ..Default::default()
    };
    eframe::run_native("Moodle Desktop IA", options, Box::new(|cc| Ok(Box::new(App::new(cc)?))))
}

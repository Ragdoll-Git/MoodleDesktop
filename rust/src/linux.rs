//! Ventana en Linux con comandos de viewport de eframe: con la ventana oculta eframe sigue
//! corriendo `logic()` y procesa los comandos, así que se puede mostrar desde el hotkey/tray.
//! En Wayland el compositor decide la posición (OuterPosition se ignora).
use eframe::egui::{self, ViewportCommand as Cmd, pos2, vec2};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

pub use crate::Pos;

static CTX: OnceLock<egui::Context> = OnceLock::new();
// eframe muestra la ventana tras el primer frame: arranca "visible" para que ui() la oculte.
static VISIBLE: AtomicBool = AtomicBool::new(true);

pub fn init(cc: &eframe::CreationContext<'_>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = CTX.set(cc.egui_ctx.clone());
    Ok(())
}

pub fn place(w: f32, h: f32, pos: Pos) {
    let ctx = CTX.get().expect("init");
    // ponytail: sin área de trabajo real (paneles), margen fijo; X11 no la expone de forma portable.
    let m = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
    let p = match pos {
        Pos::BottomCenter => pos2((m.x - w) / 2.0, m.y - h - 60.0),
        Pos::BottomLeft => pos2(12.0, m.y - h - 52.0),
        Pos::Center => pos2((m.x - w) / 2.0, (m.y - h) / 2.0),
    };
    for c in [Cmd::InnerSize(vec2(w, h)), Cmd::OuterPosition(p), Cmd::Visible(true), Cmd::Focus] {
        ctx.send_viewport_cmd(c);
    }
    VISIBLE.store(true, Ordering::Relaxed);
    ctx.request_repaint();
}

pub fn hide() {
    let ctx = CTX.get().expect("init");
    ctx.send_viewport_cmd(Cmd::Visible(false));
    VISIBLE.store(false, Ordering::Relaxed);
    ctx.request_repaint();
}

pub fn is_visible() -> bool {
    VISIBLE.load(Ordering::Relaxed)
}

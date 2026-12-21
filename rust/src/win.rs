//! Control directo de la ventana con Win32: eframe no llama a ui() mientras la ventana
//! está oculta, así que mostrarla desde el hotkey/tray tiene que hacerse por fuera.
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub enum Pos {
    BottomCenter,
    BottomLeft,
    Center,
}

/// Tamaño en puntos lógicos (se escala por DPI), posiciona en el área de trabajo y muestra.
pub fn place(hwnd: isize, w: f32, h: f32, pos: Pos) {
    unsafe {
        let hwnd = hwnd as HWND;
        let s = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
        let mut wa: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as _, 0);
        let (pw, ph) = ((w * s) as i32, (h * s) as i32);
        let m = |v: f32| (v * s) as i32;
        let (x, y) = match pos {
            Pos::BottomCenter => (wa.left + (wa.right - wa.left - pw) / 2, wa.bottom - ph - m(20.0)),
            Pos::BottomLeft => (wa.left + m(12.0), wa.bottom - ph - m(12.0)),
            Pos::Center => (wa.left + (wa.right - wa.left - pw) / 2, wa.top + (wa.bottom - wa.top - ph) / 2),
        };
        tool_window(hwnd as isize); // winit re-escribe el estilo: reaplicar antes de cada show
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, pw, ph, SWP_SHOWWINDOW | SWP_FRAMECHANGED);
        SetForegroundWindow(hwnd);
    }
}

/// Como Qt.Tool: sin botón en la barra de tareas ni entrada en Alt+Tab
/// (with_taskbar(false) de winit no sobrevive a ShowWindow/SetWindowPos manuales).
/// Hay que aplicarlo antes de que la ventana pase a visible para que el shell no le cree botón.
pub fn tool_window(hwnd: isize) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd as HWND, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd as HWND, GWL_EXSTYLE, (ex | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize));
    }
}

pub fn hide(hwnd: isize) {
    unsafe { ShowWindow(hwnd as HWND, SW_HIDE) };
}

pub fn is_visible(hwnd: isize) -> bool {
    unsafe { IsWindowVisible(hwnd as HWND) != 0 }
}

/// Para el modo --bench (sin winit): capturar en píxeles físicos, como hace mss.
pub fn dpi_aware() {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

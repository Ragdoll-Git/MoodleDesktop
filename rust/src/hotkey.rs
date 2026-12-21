//! Alt+Shift+Z global. Windows y Linux X11: global-hotkey. Linux Wayland: no hay atajos
//! globales para apps comunes, así que se lee /dev/input con evdev como la versión Python
//! (requiere estar en el grupo `input`).
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

/// Lo devuelto tiene que vivir mientras viva la app.
pub fn start(on_press: fn()) -> Result<Option<GlobalHotKeyManager>, Box<dyn std::error::Error + Send + Sync>> {
    #[cfg(target_os = "linux")]
    if std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland") {
        evdev_listen(on_press);
        return Ok(None);
    }
    let m = GlobalHotKeyManager::new()?;
    m.register(HotKey::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyZ))?;
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        if e.state == HotKeyState::Pressed {
            on_press();
        }
    }));
    Ok(Some(m))
}

#[cfg(target_os = "linux")]
fn evdev_listen(on_press: fn()) {
    use evdev::{EventSummary, KeyCode as K};
    let mut n = 0;
    for (_, mut dev) in evdev::enumerate() {
        if !dev.supported_keys().is_some_and(|k| k.contains(K::KEY_Z)) {
            continue;
        }
        n += 1;
        std::thread::spawn(move || {
            let (mut alt, mut shift) = (0u8, 0u8); // bits: izquierda/derecha
            while let Ok(events) = dev.fetch_events() {
                for ev in events {
                    let EventSummary::Key(_, key, value) = ev.destructure() else { continue };
                    let down = value != 0;
                    let set = |b: &mut u8, bit: u8| if down { *b |= bit } else { *b &= !bit };
                    match key {
                        K::KEY_LEFTALT => set(&mut alt, 1),
                        K::KEY_RIGHTALT => set(&mut alt, 2),
                        K::KEY_LEFTSHIFT => set(&mut shift, 1),
                        K::KEY_RIGHTSHIFT => set(&mut shift, 2),
                        K::KEY_Z if value == 1 && alt != 0 && shift != 0 => on_press(),
                        _ => {}
                    }
                }
            }
        });
    }
    eprintln!("evdev: escuchando Alt+Shift+Z en {n} dispositivo(s){}", if n == 0 { " (¿estás en el grupo 'input'?)" } else { "" });
}

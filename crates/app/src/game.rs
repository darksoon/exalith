//! Der einzige Kontakt zum Spiel: ein Tastendruck des Spielers löst genau ein "Item kopieren"
//! (Strg+C) aus, und nur, wenn das Spiel im Vordergrund ist. Kein Speicherzugriff, keine Automatik.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const TITLE: &str = "Path of Exile 2";
const COPY_WAIT: Duration = Duration::from_millis(600);

/// Kopiert das Item unter der Maus. Außerhalb des Spiels wird nur die Zwischenablage gelesen:
/// Strg+C könnte dort etwas anderes auslösen, in einem Terminal zum Beispiel einen Abbruch.
pub fn copied_item() -> Option<String> {
    // Prüfen und Merken laufen in eigenen Threads und dürfen sich die Zwischenablage nicht wegnehmen.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut clipboard = arboard::Clipboard::new()
        .inspect_err(|e| tracing::warn!("Zwischenablage: {e}"))
        .ok()?;
    if !in_front() {
        return clipboard.get_text().ok();
    }
    // Leeren, sonst sähe ein leerer Platz im Inventar aus wie das vorige Item.
    let _ = clipboard.clear();
    if let Err(e) = send_copy() {
        tracing::warn!("Kopieren: {e}");
        return None;
    }
    let start = Instant::now();
    while start.elapsed() < COPY_WAIT {
        std::thread::sleep(Duration::from_millis(25));
        if let Ok(text) = clipboard.get_text()
            && !text.trim().is_empty()
        {
            return Some(text);
        }
    }
    None
}

#[cfg(target_os = "linux")]
mod os {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
    use x11rb::protocol::xtest::ConnectionExt as _;

    type Error = Box<dyn std::error::Error>;

    /// Titel des aktiven Fensters. Unter Wayland läuft das Spiel als XWayland-Fenster und ist hier sichtbar.
    pub fn active_title() -> Result<String, Error> {
        let (c, screen) = x11rb::connect(None)?;
        let root = c.setup().roots[screen].root;
        let atom = |name: &str| -> Result<u32, Error> { Ok(c.intern_atom(false, name.as_bytes())?.reply()?.atom) };
        let active = c
            .get_property(false, root, atom("_NET_ACTIVE_WINDOW")?, AtomEnum::WINDOW, 0, 1)?
            .reply()?
            .value32()
            .and_then(|mut v| v.next())
            .ok_or("kein aktives Fenster")?;
        let title = c
            .get_property(false, active, atom("_NET_WM_NAME")?, atom("UTF8_STRING")?, 0, 256)?
            .reply()?
            .value;
        Ok(String::from_utf8_lossy(&title).into_owned())
    }

    pub fn send_copy() -> Result<(), Error> {
        const CONTROL_L: u32 = 0xffe3;
        const C: u32 = 0x63;
        let (c, _) = x11rb::connect(None)?;
        let (min, max) = (c.setup().min_keycode, c.setup().max_keycode);
        let map = c.get_keyboard_mapping(min, max - min + 1)?.reply()?;
        let code = |sym: u32| -> Result<u8, Error> {
            let at = map
                .keysyms
                .chunks(usize::from(map.keysyms_per_keycode).max(1))
                .position(|syms| syms.contains(&sym))
                .ok_or("Taste nicht belegt")?;
            Ok(min + u8::try_from(at)?)
        };
        let (ctrl, key) = (code(CONTROL_L)?, code(C)?);
        for (event, code) in [
            (KEY_PRESS_EVENT, ctrl),
            (KEY_PRESS_EVENT, key),
            (KEY_RELEASE_EVENT, key),
            (KEY_RELEASE_EVENT, ctrl),
        ] {
            c.xtest_fake_input(event, code, 0, x11rb::NONE, 0, 0, 0)?;
        }
        // Erst nach der Antwort trennen, sonst gehen die Tasten verloren.
        c.get_input_focus()?.reply()?;
        Ok(())
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod os {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_C, VK_CONTROL,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};

    type Error = Box<dyn std::error::Error>;

    pub fn active_title() -> Result<String, Error> {
        let mut buf = [0u16; 256];
        // SAFETY: der Puffer lebt über den Aufruf hinaus, seine Länge wird mitgegeben.
        let n = unsafe { GetWindowTextW(GetForegroundWindow(), buf.as_mut_ptr(), buf.len() as i32) };
        Ok(String::from_utf16_lossy(&buf[..usize::try_from(n)?]))
    }

    pub fn send_copy() -> Result<(), Error> {
        let key = |vk, flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let inputs = [
            key(VK_CONTROL, 0),
            key(VK_C, 0),
            key(VK_C, KEYEVENTF_KEYUP),
            key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        // SAFETY: `inputs` ist ein gültiges Feld mit der angegebenen Länge und Elementgröße.
        let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
        if sent as usize == inputs.len() {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error().into())
        }
    }
}

fn in_front() -> bool {
    os::active_title().is_ok_and(|t| t.trim() == TITLE)
}

fn send_copy() -> Result<(), Box<dyn std::error::Error>> {
    os::send_copy()
}

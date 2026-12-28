//! Der einzige Kontakt zum Spiel: ein Tastendruck des Spielers löst genau ein "Item kopieren"
//! (Strg+C) aus, und nur, wenn das Spiel im Vordergrund ist. Kein Speicherzugriff, keine Automatik.
//! Beim Merken von Währung kommt ein Foto des Spielfensters dazu. Es bleibt im Arbeitsspeicher.

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use arboard::{Clipboard, ImageData};
use exalith_core::tab::Shot;

const TITLE: &str = "Path of Exile 2";
const COPY_WAIT: Duration = Duration::from_millis(600);
/// So schnell antwortet das Spiel normalerweise. Danach macht ein leerer Platz dem nächsten Tastendruck Platz.
const COPY_USUAL: Duration = Duration::from_millis(200);
/// Älter darf ein Tastendruck nicht sein: später läge etwas anderes unter der Maus.
const PRESS_FRESH: Duration = Duration::from_millis(300);

/// Was vor dem Kopieren in der Zwischenablage lag.
enum Before {
    Files(Vec<PathBuf>),
    /// Formatierter Text und derselbe ohne Formate.
    Html(String, String),
    Text(String),
    Image(ImageData<'static>),
}

impl Before {
    fn read(clipboard: &mut Clipboard) -> Option<Self> {
        if let Ok(files) = clipboard.get().file_list()
            && !files.is_empty()
        {
            return Some(Self::Files(files));
        }
        let text = clipboard.get_text().map(|text| match clipboard.get().html() {
            Ok(html) if !html.trim().is_empty() => Self::Html(html, text),
            _ => Self::Text(text),
        });
        text.or_else(|_| clipboard.get_image().map(Self::Image)).ok()
    }

    fn put_back(self, clipboard: &mut Clipboard) {
        let done = match self {
            Self::Files(files) => clipboard.set().file_list(&files),
            Self::Html(html, text) => clipboard.set_html(html, Some(text)),
            Self::Text(text) => clipboard.set_text(Cow::Owned(text)),
            Self::Image(image) => clipboard.set_image(image),
        };
        if let Err(e) = done {
            tracing::warn!("Zwischenablage zurücklegen: {e}");
        }
    }
}

/// Was gerade im Spielfenster zu sehen ist. `None` außerhalb des Spiels.
pub fn shot() -> Option<Shot> {
    if !in_front() {
        return None;
    }
    let shot = os::shot().inspect_err(|e| tracing::warn!("Bildschirmfoto: {e}")).ok()?;
    if shot.blank() {
        tracing::warn!("Bildschirmfoto: das Spielfenster ist schwarz");
        return None;
    }
    Some(shot)
}

/// Kopiert das Item unter der Maus und legt danach zurück, was in der Zwischenablage lag. Außerhalb des Spiels wird nur die Zwischenablage gelesen:
/// Strg+C könnte dort etwas anderes auslösen, in einem Terminal zum Beispiel einen Abbruch.
pub fn copied_item(pressed: Instant) -> Option<String> {
    // Prüfen und Merken laufen in eigenen Threads und dürfen sich die Zwischenablage nicht wegnehmen.
    // Unter X11 gehört das Zurückgelegte diesem Objekt und wäre ohne es weg, darum lebt es weiter.
    static CLIPBOARD: Mutex<Option<Clipboard>> = Mutex::new(None);
    static WAITING: AtomicU32 = AtomicU32::new(0);
    WAITING.fetch_add(1, Ordering::Relaxed);
    let mut clipboard = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
    WAITING.fetch_sub(1, Ordering::Relaxed);
    if clipboard.is_none() {
        *clipboard = Clipboard::new()
            .inspect_err(|e| tracing::warn!("Zwischenablage: {e}"))
            .ok();
    }
    let clipboard = clipboard.as_mut()?;
    if !in_front() {
        return clipboard.get_text().ok();
    }
    if pressed.elapsed() > PRESS_FRESH {
        tracing::info!("Tastendruck zu alt, nichts kopiert");
        return None;
    }
    let before = Before::read(clipboard);
    // Das Lesen kann dauern. Wer inzwischen das Fenster gewechselt hat, bekommt dort kein Strg+C.
    if !in_front() {
        return None;
    }
    let item = copy(clipboard, || WAITING.load(Ordering::Relaxed) > 0);
    // Hat inzwischen jemand anderes kopiert, gehört die Zwischenablage ihm.
    let now = clipboard.get_text().ok().filter(|t| !t.trim().is_empty());
    if now == item
        && let Some(before) = before
    {
        before.put_back(clipboard);
    }
    item
}

fn copy(clipboard: &mut Clipboard, next_waits: impl Fn() -> bool) -> Option<String> {
    // Leeren, sonst sähe ein leerer Platz im Inventar aus wie das vorige Item.
    let _ = clipboard.clear();
    if let Err(e) = send_copy() {
        tracing::warn!("Kopieren: {e}");
        return None;
    }
    let start = Instant::now();
    while start.elapsed() < if next_waits() { COPY_USUAL } else { COPY_WAIT } {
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
    use exalith_core::tab::Shot;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{
        AtomEnum, ConnectionExt as _, ImageFormat, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, Window,
    };
    use x11rb::protocol::xtest::ConnectionExt as _;

    type Error = Box<dyn std::error::Error>;

    fn active(c: &impl x11rb::connection::Connection, screen: usize) -> Result<Window, Error> {
        let property = c.intern_atom(false, b"_NET_ACTIVE_WINDOW")?.reply()?.atom;
        let found = c
            .get_property(false, c.setup().roots[screen].root, property, AtomEnum::WINDOW, 0, 1)?
            .reply()?
            .value32()
            .and_then(|mut v| v.next());
        Ok(found.ok_or("kein aktives Fenster")?)
    }

    pub fn shot() -> Result<Shot, Error> {
        let (c, screen) = x11rb::connect(None)?;
        let window = active(&c, screen)?;
        let size = c.get_geometry(window)?.reply()?;
        let root = &c.setup().roots[screen];
        let at = c.translate_coordinates(window, root.root, 0, 0)?.reply()?;
        // Was über den Bildschirm hinausragt, gibt X11 nicht heraus. Es bleibt schwarz.
        let part = |at: i16, size: u16, screen: u16| {
            let (at, size, screen) = (i32::from(at), i32::from(size), i32::from(screen));
            let (from, to) = ((-at).max(0), (screen - at).min(size));
            (to > from).then_some((from, to - from))
        };
        let (left, wide) = part(at.dst_x, size.width, root.width_in_pixels).ok_or("Fenster nicht im Bild")?;
        let (top, tall) = part(at.dst_y, size.height, root.height_in_pixels).ok_or("Fenster nicht im Bild")?;
        let image = c
            .get_image(
                ImageFormat::Z_PIXMAP,
                window,
                i16::try_from(left)?,
                i16::try_from(top)?,
                u16::try_from(wide)?,
                u16::try_from(tall)?,
                !0,
            )?
            .reply()?;
        // Üblich sind vier Bytes je Bildpunkt: Blau, Grün, Rot, frei.
        if !matches!(image.depth, 24 | 32)
            || c.setup().image_byte_order != x11rb::protocol::xproto::ImageOrder::LSB_FIRST
        {
            return Err(format!("unbekanntes Bildformat, Tiefe {}", image.depth).into());
        }
        let (left, top, wide) = (usize::try_from(left)?, usize::try_from(top)?, usize::try_from(wide)?);
        let full = usize::from(size.width);
        let mut rgb = vec![0; full * usize::from(size.height) * 3];
        for (y, line) in image.data.chunks_exact(wide * 4).enumerate() {
            let start = ((top + y) * full + left) * 3;
            let row = rgb[start..start + wide * 3].as_chunks_mut::<3>().0;
            for (to, p) in row.iter_mut().zip(line.as_chunks::<4>().0) {
                *to = [p[2], p[1], p[0]];
            }
        }
        Shot::new(size.width.into(), size.height.into(), rgb).ok_or_else(|| "Bildgröße passt nicht".into())
    }

    /// Titel des aktiven Fensters. Unter Wayland läuft das Spiel als XWayland-Fenster und ist hier sichtbar.
    pub fn active_title() -> Result<String, Error> {
        let (c, screen) = x11rb::connect(None)?;
        let atom = |name: &str| -> Result<u32, Error> { Ok(c.intern_atom(false, name.as_bytes())?.reply()?.atom) };
        let active = active(&c, screen)?;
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
    use exalith_core::tab::Shot;
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_C, VK_CONTROL,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetForegroundWindow, GetWindowTextW};

    type Error = Box<dyn std::error::Error>;

    /// Fotografiert vom Bildschirm, nicht aus dem Fenster: dort liefert ein 3D-Spiel nur Schwarz.
    pub fn shot() -> Result<Shot, Error> {
        let failed = || -> Error { std::io::Error::last_os_error().into() };
        let mut area = RECT::default();
        let mut corner = POINT::default();
        // SAFETY: beide Zeiger zeigen auf lebende Werte. Ein ungültiges Fenster melden die Aufrufe mit 0.
        unsafe {
            let window = GetForegroundWindow();
            if GetClientRect(window, &mut area) == 0 || ClientToScreen(window, &mut corner) == 0 {
                return Err(failed());
            }
        }
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        if !(1..=16_384).contains(&width) || !(1..=16_384).contains(&height) {
            return Err("Fenstergröße".into());
        }
        let (wide, tall) = (usize::try_from(width)?, usize::try_from(height)?);
        let mut bgra = vec![0u8; wide * tall * 4];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Negativ: die oberste Zeile zuerst.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: alle Handles stammen von hier und werden in jedem Fall wieder freigegeben. `bgra` fasst genau
        // `height` Zeilen zu je `width` Bildpunkten mit 4 Bytes, so wie `info` es angibt.
        let copied = unsafe {
            let screen = GetDC(std::ptr::null_mut());
            let memory = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let before = SelectObject(memory, bitmap);
            let drawn = BitBlt(memory, 0, 0, width, height, screen, corner.x, corner.y, SRCCOPY) != 0;
            SelectObject(memory, before);
            let lines = GetDIBits(
                memory,
                bitmap,
                0,
                height as u32,
                bgra.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            );
            DeleteObject(bitmap);
            DeleteDC(memory);
            ReleaseDC(std::ptr::null_mut(), screen);
            drawn && lines == height
        };
        if !copied {
            return Err("das Bild kam nicht an".into());
        }
        let rgb = bgra
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[2], p[1], p[0]])
            .collect();
        Shot::new(wide, tall, rgb).ok_or_else(|| "Bildgröße passt nicht".into())
    }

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

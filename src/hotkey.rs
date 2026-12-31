//! The mute keybind. On Windows it is read while another program has the
//! keyboard, by looking at the keys a few times a second during a call only.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bind {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    /// The Windows virtual-key code; zero means no keybind.
    pub key: u16,
}

impl Default for Bind {
    fn default() -> Self {
        Self {
            ctrl: true,
            shift: true,
            alt: false,
            key: 0x4D,
        }
    }
}

/// The keys a bind can end on, with their Windows codes.
const KEYS: &[(egui::Key, u16)] = {
    use egui::Key as K;
    &[
        (K::A, 0x41),
        (K::B, 0x42),
        (K::C, 0x43),
        (K::D, 0x44),
        (K::E, 0x45),
        (K::F, 0x46),
        (K::G, 0x47),
        (K::H, 0x48),
        (K::I, 0x49),
        (K::J, 0x4A),
        (K::K, 0x4B),
        (K::L, 0x4C),
        (K::M, 0x4D),
        (K::N, 0x4E),
        (K::O, 0x4F),
        (K::P, 0x50),
        (K::Q, 0x51),
        (K::R, 0x52),
        (K::S, 0x53),
        (K::T, 0x54),
        (K::U, 0x55),
        (K::V, 0x56),
        (K::W, 0x57),
        (K::X, 0x58),
        (K::Y, 0x59),
        (K::Z, 0x5A),
        (K::Num0, 0x30),
        (K::Num1, 0x31),
        (K::Num2, 0x32),
        (K::Num3, 0x33),
        (K::Num4, 0x34),
        (K::Num5, 0x35),
        (K::Num6, 0x36),
        (K::Num7, 0x37),
        (K::Num8, 0x38),
        (K::Num9, 0x39),
        (K::F1, 0x70),
        (K::F2, 0x71),
        (K::F3, 0x72),
        (K::F4, 0x73),
        (K::F5, 0x74),
        (K::F6, 0x75),
        (K::F7, 0x76),
        (K::F8, 0x77),
        (K::F9, 0x78),
        (K::F10, 0x79),
        (K::F11, 0x7A),
        (K::F12, 0x7B),
        (K::Space, 0x20),
        (K::Quote, 0xDE),
        (K::Semicolon, 0xBA),
        (K::Comma, 0xBC),
        (K::Period, 0xBE),
        (K::Slash, 0xBF),
        (K::Backslash, 0xDC),
        (K::Minus, 0xBD),
        (K::Equals, 0xBB),
        (K::OpenBracket, 0xDB),
        (K::CloseBracket, 0xDD),
        (K::Backtick, 0xC0),
    ]
};

impl Bind {
    pub fn label(self) -> String {
        let Some((key, _)) = KEYS.iter().find(|(_, code)| *code == self.key) else {
            return "None".to_owned();
        };
        let mut text = String::new();
        for (held, name) in [
            (self.ctrl, "Ctrl+"),
            (self.shift, "Shift+"),
            (self.alt, "Alt+"),
        ] {
            if held {
                text.push_str(name);
            }
        }
        text + key.symbol_or_name()
    }

    /// The bind the reader is pressing now, for recording one.
    pub fn pressed(ctx: &egui::Context) -> Option<Self> {
        ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => KEYS
                    .iter()
                    .find(|(known, _)| known == key)
                    .map(|(_, code)| Self {
                        ctrl: modifiers.ctrl,
                        shift: modifiers.shift,
                        alt: modifiers.alt,
                        key: *code,
                    }),
                _ => None,
            })
        })
    }
}

/// How many times the bind was pressed since the last call here, watching
/// for it while `bind` is given.
#[cfg(windows)]
pub fn presses(bind: Option<Bind>, ctx: &egui::Context) -> u32 {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

    static PRESSES: AtomicU32 = AtomicU32::new(0);
    // Dropping the sender ends the watching thread.
    static WATCH: Mutex<Option<(Bind, Sender<()>)>> = Mutex::new(None);

    let mut watch = WATCH
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let bind = bind.filter(|bind| bind.key != 0);
    if watch.as_ref().map(|(watched, _)| *watched) != bind {
        *watch = bind.map(|bind| {
            let (stop, stopped) = channel::<()>();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                // SAFETY: the call takes a key code and only reads its state.
                let down = |code: u16| unsafe { GetAsyncKeyState(i32::from(code)) } < 0;
                let held = || {
                    down(bind.key)
                        && down(0x11) == bind.ctrl
                        && down(0x10) == bind.shift
                        && down(0x12) == bind.alt
                };
                let mut was = held();
                while matches!(
                    stopped.recv_timeout(std::time::Duration::from_millis(30)),
                    Err(RecvTimeoutError::Timeout)
                ) {
                    let is = held();
                    if is && !was {
                        PRESSES.fetch_add(1, Ordering::Relaxed);
                        ctx.request_repaint();
                    }
                    was = is;
                }
            });
            (bind, stop)
        });
        PRESSES.store(0, Ordering::Relaxed);
    }
    PRESSES.swap(0, Ordering::Relaxed)
}

/// Elsewhere the bind works while the window has the keyboard.
#[cfg(not(windows))]
pub fn presses(bind: Option<Bind>, ctx: &egui::Context) -> u32 {
    u32::from(bind.is_some_and(|bind| Bind::pressed(ctx) == Some(bind)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bind_reads_as_its_keys() {
        assert_eq!(Bind::default().label(), "Ctrl+Shift+M");
        let none = Bind {
            key: 0,
            ..Bind::default()
        };
        assert_eq!(none.label(), "None");
    }
}

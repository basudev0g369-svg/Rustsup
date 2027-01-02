//! Emoji Kitchen: Google's pictures of two emoji mixed into one, fetched
//! from the address Google's keyboard uses. It is not a published service, so
//! a pair may be missing and the address may change.

use std::io::Read as _;
use std::sync::{Arc, Mutex};

pub const CHOICES: &[&str] = &[
    "😀", "😂", "🥹", "😊", "😍", "🥰", "😘", "😎", "🤩", "🥳", "😏", "😒", "😢", "😭", "😤", "😡",
    "🤯", "😳", "🥺", "😱", "🤔", "🤫", "🙄", "😴", "🤤", "🤢", "🤮", "🥶", "🥵", "😵", "🤠", "🤡",
    "👻", "💀", "👽", "🤖", "💩", "😺", "🐶", "🐱", "🐼", "🐸", "🦄", "🐙", "🌵", "🌸", "🔥", "⭐",
    "🌈", "❤", "💔", "🎉", "🎂", "🍕", "🌭", "🍓", "🥑", "☕", "👑", "💎",
];

/// The days Google released sets of mixes; a pair lives under one of them.
const DATES: &[&str] = &[
    "20201001", "20210218", "20210521", "20210831", "20211115", "20220110", "20220203", "20220406",
    "20220506", "20220815", "20230113", "20230216", "20230301", "20230405", "20230418", "20230803",
    "20231113", "20240206",
];

#[derive(Clone)]
pub enum Mix {
    Working,
    Missing,
    Ready(Arc<[u8]>),
}

static MIXES: Mutex<Vec<((String, String), Mix)>> = Mutex::new(Vec::new());

fn code(emoji: &str) -> String {
    let mut parts: Vec<String> = emoji
        .chars()
        .map(|c| format!("u{:x}", u32::from(c)))
        .collect();
    // Google's names keep the selector that asks for the colour form.
    if emoji == "❤" {
        parts.push("ufe0f".to_owned());
    }
    parts.join("-")
}

fn addresses(a: &str, b: &str) -> Vec<String> {
    let (a, b) = (code(a), code(b));
    DATES
        .iter()
        .rev()
        .flat_map(|date| {
            [(&a, &b), (&b, &a)].map(|(first, second)| {
                format!(
                    "https://www.gstatic.com/android/keyboard/emojikitchen/{date}/{first}/{first}_{second}.png"
                )
            })
        })
        .collect()
}

fn download(url: &str) -> Option<Vec<u8>> {
    let mut response = crate::proxy::agent()
        .get(url)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(8)))
        .build()
        .call()
        .ok()?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(4 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;
    bytes.starts_with(b"\x89PNG").then_some(bytes)
}

fn set(key: &(String, String), mix: Mix) {
    let mut mixes = MIXES.lock().unwrap_or_else(|p| p.into_inner());
    mixes.retain(|(known, _)| known != key);
    mixes.push((key.clone(), mix));
}

/// The mix of two emoji, starting the search for it on the first call.
pub fn mix(a: &str, b: &str, ctx: &egui::Context) -> Mix {
    let key = (a.to_owned(), b.to_owned());
    {
        let mixes = MIXES.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((_, mix)) = mixes.iter().find(|(known, _)| *known == key) {
            return mix.clone();
        }
    }
    set(&key, Mix::Working);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let found = addresses(&key.0, &key.1).chunks(6).find_map(|group| {
            std::thread::scope(|scope| {
                let tries: Vec<_> = group
                    .iter()
                    .map(|url| scope.spawn(|| download(url)))
                    .collect();
                tries.into_iter().find_map(|t| t.join().ok().flatten())
            })
        });
        let mix = found.map_or(Mix::Missing, |bytes| Mix::Ready(bytes.into()));
        set(&key, mix);
        ctx.request_repaint();
    });
    Mix::Working
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pair_is_asked_for_in_both_orders() {
        let urls = addresses("😀", "❤");
        assert_eq!(urls.len(), DATES.len() * 2);
        assert!(urls[0].ends_with("/u1f600/u1f600_u2764-ufe0f.png"));
        assert!(urls[1].ends_with("/u2764-ufe0f/u2764-ufe0f_u1f600.png"));
    }
}

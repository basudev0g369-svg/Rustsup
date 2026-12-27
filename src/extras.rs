//! Work done off the UI thread for the fork: GIPHY stickers, animated
//! stickers made from pictures, and YouTube pictures for bare link previews.

use std::collections::HashMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const SIDE: u32 = 512;
const LIMIT: usize = 500 * 1024;
const MAX_DOWNLOAD: u64 = 8 * 1024 * 1024;

/// Stickers ready to send, each with the chat it was asked for in.
static READY: Mutex<Vec<(String, Result<PathBuf, String>)>> = Mutex::new(Vec::new());
static VIDEOS: Mutex<Option<HashMap<String, Option<Arc<[u8]>>>>> = Mutex::new(None);

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn take_ready() -> Vec<(String, Result<PathBuf, String>)> {
    std::mem::take(&mut *locked(&READY))
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut response = crate::proxy::agent()
        .get(url)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        .build()
        .call()
        .map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(MAX_DOWNLOAD)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// Frames of a picture with how long each shows, in milliseconds.
fn frames(bytes: &[u8]) -> Result<Vec<(image::RgbaImage, i32)>, String> {
    use image::AnimationDecoder as _;
    let cursor = std::io::Cursor::new(bytes);
    let animated = match image::guess_format(bytes) {
        Ok(image::ImageFormat::Gif) => image::codecs::gif::GifDecoder::new(cursor)
            .ok()
            .map(|decoder| decoder.into_frames()),
        Ok(image::ImageFormat::WebP) => image::codecs::webp::WebPDecoder::new(cursor)
            .ok()
            .filter(|decoder| decoder.has_animation())
            .map(|decoder| decoder.into_frames()),
        _ => None,
    };
    if let Some(animated) = animated {
        let mut out = Vec::new();
        for frame in animated.take(60) {
            let frame = frame.map_err(|error| error.to_string())?;
            let (n, d) = frame.delay().numer_denom_ms();
            out.push((frame.into_buffer(), (n / d.max(1)).clamp(20, 1000) as i32));
        }
        return Ok(out);
    }
    let still = image::load_from_memory(bytes).map_err(|error| error.to_string())?;
    Ok(vec![(still.to_rgba8(), 450)])
}

/// Fits each frame into WhatsApp's square and writes an animated WebP,
/// lowering the quality until it is small enough to send.
fn sticker(frames: &[(image::RgbaImage, i32)]) -> Result<Vec<u8>, String> {
    if frames.is_empty() {
        return Err("no pictures".to_owned());
    }
    let squares: Vec<_> = frames
        .iter()
        .map(|(frame, time)| {
            let fitted = image::DynamicImage::ImageRgba8(frame.clone())
                .resize(SIDE, SIDE, image::imageops::FilterType::Triangle)
                .to_rgba8();
            let mut square = image::RgbaImage::new(SIDE, SIDE);
            image::imageops::overlay(
                &mut square,
                &fitted,
                i64::from((SIDE - fitted.width()) / 2),
                i64::from((SIDE - fitted.height()) / 2),
            );
            (square, *time)
        })
        .collect();
    let mut smallest = Vec::new();
    for quality in [70.0, 45.0, 25.0, 10.0] {
        let options = webp_animation::EncoderOptions {
            encoding_config: Some(webp_animation::EncodingConfig {
                encoding_type: webp_animation::EncodingType::Lossy(Default::default()),
                quality,
                method: 2,
            }),
            ..Default::default()
        };
        let mut encoder = webp_animation::Encoder::new_with_options((SIDE, SIDE), options)
            .map_err(|error| format!("{error:?}"))?;
        let mut at = 0;
        for (square, time) in &squares {
            encoder
                .add_frame(square.as_raw(), at)
                .map_err(|error| format!("{error:?}"))?;
            at += time;
        }
        smallest = encoder
            .finalize(at)
            .map_err(|error| format!("{error:?}"))?
            .to_vec();
        if smallest.len() <= LIMIT {
            break;
        }
    }
    Ok(smallest)
}

fn finish(chat: String, dir: &Path, made: Result<Vec<u8>, String>, ctx: &egui::Context) {
    let written = made.and_then(|bytes| {
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos());
        let path = dir.join(format!("made-{stamp}.webp"));
        std::fs::write(&path, bytes).map_err(|error| error.to_string())?;
        Ok(path)
    });
    locked(&READY).push((chat, written));
    ctx.request_repaint();
}

pub fn giphy_sticker(chat: String, id: String, dir: PathBuf, ctx: egui::Context) {
    std::thread::spawn(move || {
        let made = download(&format!("https://media.giphy.com/media/{id}/200.webp"))
            .and_then(|bytes| frames(&bytes))
            .and_then(|frames| sticker(&frames));
        finish(chat, &dir, made, &ctx);
    });
}

/// Asks for pictures or a GIF and makes one animated sticker of them.
pub fn animated_from_files(chat: String, dir: PathBuf, ctx: egui::Context) {
    std::thread::spawn(move || {
        let Some(paths) = rfd::FileDialog::new()
            .add_filter("Pictures and GIFs", &["png", "jpg", "jpeg", "webp", "gif"])
            .pick_files()
        else {
            return;
        };
        let made = paths
            .iter()
            .take(30)
            .try_fold(Vec::new(), |mut all, path| {
                let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
                all.extend(frames(&bytes)?);
                Ok(all)
            })
            .and_then(|all: Vec<_>| sticker(&all));
        finish(chat, &dir, made, &ctx);
    });
}

/// The video a YouTube link points at.
pub fn youtube_id(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let rest = rest
        .strip_prefix("www.")
        .or_else(|| rest.strip_prefix("m."))
        .unwrap_or(rest);
    let tail = rest
        .strip_prefix("youtu.be/")
        .or_else(|| rest.strip_prefix("youtube.com/shorts/"))
        .or_else(|| rest.strip_prefix("youtube.com/live/"))
        .or_else(|| {
            let query = rest.strip_prefix("youtube.com/watch?")?;
            query.split('&').find_map(|pair| pair.strip_prefix("v="))
        })?;
    let id = tail.split(['?', '&', '#', '/']).next()?;
    let valid = id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    valid.then_some(id)
}

/// The video's picture once fetched. The first call starts the download.
pub fn youtube_picture(url: &str, ctx: &egui::Context) -> Option<(String, Arc<[u8]>)> {
    let id = youtube_id(url)?.to_owned();
    let mut videos = locked(&VIDEOS);
    let videos = videos.get_or_insert_with(HashMap::new);
    if let Some(found) = videos.get(&id) {
        return found.clone().map(|bytes| (id, bytes));
    }
    videos.insert(id.clone(), None);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        if let Ok(bytes) = download(&format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")) {
            locked(&VIDEOS)
                .get_or_insert_with(HashMap::new)
                .insert(id, Some(bytes.into()));
            ctx.request_repaint();
        }
    });
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_links_name_their_video() {
        for url in [
            "https://youtube.com/shorts/mYyt-XsXENU?si=abc",
            "https://www.youtube.com/watch?x=1&v=mYyt-XsXENU",
            "https://youtu.be/mYyt-XsXENU",
        ] {
            assert_eq!(youtube_id(url), Some("mYyt-XsXENU"));
        }
        assert_eq!(youtube_id("https://youtube.com/post/abc"), None);
        assert_eq!(youtube_id("https://example.com/watch?v=mYyt-XsXENU"), None);
    }

    #[test]
    fn pictures_become_an_animated_sticker() {
        let picture = |shade| {
            (
                image::RgbaImage::from_pixel(40, 20, image::Rgba([shade, 0, 0, 255])),
                200,
            )
        };
        let bytes = sticker(&[picture(10), picture(240)]).unwrap();
        let decoded = frames(&bytes).unwrap();
        assert_eq!(decoded.len(), 2);
        assert_eq!(decoded[0].0.dimensions(), (SIDE, SIDE));
    }
}

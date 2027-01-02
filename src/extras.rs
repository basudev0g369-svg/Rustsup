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
/// GIFs ready to send: the chat, then the file with its width and height.
type MadeGif = (String, Result<(PathBuf, u32, u32), String>);
static GIFS: Mutex<Vec<MadeGif>> = Mutex::new(Vec::new());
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
    locked(&PREPARING).push(chat.clone());
    ctx.request_repaint();
    std::thread::spawn(move || {
        let made = download(&format!("https://media.giphy.com/media/{id}/200.webp"))
            .and_then(|bytes| frames(&bytes))
            .and_then(|frames| sticker(&frames));
        {
            let mut preparing = locked(&PREPARING);
            if let Some(at) = preparing.iter().position(|waiting| *waiting == chat) {
                preparing.remove(at);
            }
        }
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

pub fn take_gifs() -> Vec<MadeGif> {
    std::mem::take(&mut *locked(&GIFS))
}

/// Encodes frames as the silent H.264 video WhatsApp plays as a GIF.
fn gif_video(frames: &[(image::RgbaImage, i32)]) -> Result<(Vec<u8>, u32, u32), String> {
    let text = |error: &dyn std::fmt::Display| error.to_string();
    let first = &frames.first().ok_or("no pictures")?.0;
    let scale = (480.0 / first.width().max(first.height()) as f32).min(1.0);
    // The encoder needs even sides.
    let side = |length: u32| ((length as f32 * scale) as u32).clamp(16, 480) & !1;
    let (width, height) = (side(first.width()), side(first.height()));

    let mut encoder = openh264::encoder::Encoder::new().map_err(|e| text(&e))?;
    let (mut sps, mut pps) = (Vec::new(), Vec::new());
    let mut samples = Vec::new();
    // A short clip is repeated so that it lasts at least a second.
    let length: i32 = frames.iter().map(|(_, time)| time).sum();
    let repeats = (1000 / length.max(1)).clamp(1, 10);
    for _ in 0..repeats {
        for (frame, time) in frames {
            let fitted = image::DynamicImage::ImageRgba8(frame.clone())
                .resize(width, height, image::imageops::FilterType::Triangle)
                .to_rgba8();
            let mut rgb = image::RgbImage::from_pixel(width, height, image::Rgb([255; 3]));
            let left = (width - fitted.width().min(width)) / 2;
            let top = (height - fitted.height().min(height)) / 2;
            for (x, y, pixel) in fitted.enumerate_pixels() {
                if x + left < width && y + top < height {
                    let alpha = u32::from(pixel[3]);
                    let blend = |c: u8| ((u32::from(c) * alpha + 255 * (255 - alpha)) / 255) as u8;
                    rgb.put_pixel(
                        x + left,
                        y + top,
                        image::Rgb([blend(pixel[0]), blend(pixel[1]), blend(pixel[2])]),
                    );
                }
            }
            let source =
                openh264::formats::RgbSliceU8::new(rgb.as_raw(), (width as usize, height as usize));
            let picture = openh264::formats::YUVBuffer::from_rgb_source(source);
            let stream = encoder.encode(&picture).map_err(|e| text(&e))?.to_vec();
            // MP4 wants each unit behind its length, and the parameter sets apart.
            let mut data = Vec::new();
            let mut key = false;
            for unit in units(&stream) {
                match unit.first().map(|head| head & 0x1f) {
                    Some(7) => sps = unit.to_vec(),
                    Some(8) => pps = unit.to_vec(),
                    Some(kind) => {
                        key |= kind == 5;
                        data.extend_from_slice(&(unit.len() as u32).to_be_bytes());
                        data.extend_from_slice(unit);
                    }
                    None => {}
                }
            }
            if !data.is_empty() {
                samples.push((data, *time as u32, key));
            }
        }
    }

    let config = mp4::Mp4Config {
        major_brand: (*b"isom").into(),
        minor_version: 512,
        compatible_brands: [b"isom", b"iso2", b"avc1", b"mp41"]
            .map(|brand| (*brand).into())
            .to_vec(),
        timescale: 1000,
    };
    let mut writer = mp4::Mp4Writer::write_start(std::io::Cursor::new(Vec::new()), &config)
        .map_err(|e| text(&e))?;
    writer
        .add_track(&mp4::TrackConfig {
            track_type: mp4::TrackType::Video,
            timescale: 1000,
            language: "und".to_owned(),
            media_conf: mp4::MediaConfig::AvcConfig(mp4::AvcConfig {
                width: width as u16,
                height: height as u16,
                seq_param_set: sps,
                pic_param_set: pps,
            }),
        })
        .map_err(|e| text(&e))?;
    let mut start = 0;
    for (data, duration, is_sync) in samples {
        writer
            .write_sample(
                1,
                &mp4::Mp4Sample {
                    start_time: start,
                    duration,
                    rendering_offset: 0,
                    is_sync,
                    bytes: data.into(),
                },
            )
            .map_err(|e| text(&e))?;
        start += u64::from(duration);
    }
    writer.write_end().map_err(|e| text(&e))?;
    Ok((writer.into_writer().into_inner(), width, height))
}

/// The units of an Annex B stream, without their start codes.
fn units(stream: &[u8]) -> Vec<&[u8]> {
    let starts: Vec<usize> = stream
        .windows(3)
        .enumerate()
        .filter(|(_, window)| window == &[0, 0, 1])
        .map(|(at, _)| at + 3)
        .collect();
    starts
        .iter()
        .enumerate()
        .map(|(index, &from)| {
            let mut to = starts.get(index + 1).map_or(stream.len(), |next| next - 3);
            // The zero of a four-byte start code belongs to neither unit.
            while to > from && stream[to - 1] == 0 {
                to -= 1;
            }
            &stream[from..to]
        })
        .collect()
}

/// Asks for pictures or a GIF and makes a WhatsApp GIF of them.
pub fn gif_from_files(chat: String, dir: PathBuf, ctx: egui::Context) {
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
            .and_then(|all: Vec<_>| gif_video(&all))
            .and_then(|(bytes, width, height)| {
                std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |time| time.as_nanos());
                let path = dir.join(format!("made-{stamp}.mp4"));
                std::fs::write(&path, bytes).map_err(|error| error.to_string())?;
                Ok((path, width, height))
            });
        locked(&GIFS).push((chat, made));
        ctx.request_repaint();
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
    fn pictures_become_a_playable_video() {
        let picture = |shade| {
            let frame = image::RgbaImage::from_pixel(101, 61, image::Rgba([shade, 40, 90, 255]));
            (frame, 500)
        };
        let (bytes, width, height) = gif_video(&[picture(10), picture(240)]).unwrap();
        assert_eq!((width, height), (100, 60));
        let size = bytes.len() as u64;
        let mut video = mp4::Mp4Reader::read_header(std::io::Cursor::new(bytes), size).unwrap();
        assert_eq!(video.sample_count(1).unwrap(), 2);
        let track = &video.tracks()[&1];
        assert_eq!((track.width(), track.height()), (100, 60));
        let mut stream = Vec::new();
        for set in [
            track.sequence_parameter_set().unwrap(),
            track.picture_parameter_set().unwrap(),
        ] {
            stream.extend_from_slice(&[0, 0, 0, 1]);
            stream.extend_from_slice(set);
        }
        // The first sample decodes back to a picture.
        let sample = video.read_sample(1, 1).unwrap().unwrap().bytes;
        let mut rest = &sample[..];
        while rest.len() > 4 {
            let length = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
            stream.extend_from_slice(&[0, 0, 0, 1]);
            stream.extend_from_slice(&rest[4..4 + length]);
            rest = &rest[4 + length..];
        }
        let mut decoder = openh264::decoder::Decoder::new().unwrap();
        let decoded = decoder.decode(&stream).unwrap().is_some()
            || !decoder.flush_remaining().unwrap().is_empty();
        assert!(decoded);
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

/// A followed channel.
#[derive(Clone, Debug)]
pub struct Channel {
    pub id: String,
    pub name: String,
    /// Its profile picture on disk, once fetched.
    pub picture: Option<PathBuf>,
}

static CHANNELS: Mutex<Option<Vec<Channel>>> = Mutex::new(None);
static POSTS: Mutex<Option<HashMap<String, Vec<Post>>>> = Mutex::new(None);

/// One channel post: its words, its small picture and when it was made.
#[derive(Clone, Debug)]
pub struct Post {
    pub text: String,
    /// The small preview until the full picture has arrived.
    pub picture: Option<Arc<[u8]>>,
    pub full: bool,
    /// The message itself, kept for a video so a click can fetch it.
    pub video: Option<Arc<[u8]>>,
    pub reactions: Vec<(String, u64)>,
    pub id: u64,
    pub at: i64,
}

pub fn channels() -> Option<Vec<Channel>> {
    locked(&CHANNELS).clone()
}

pub fn set_channels(channels: Vec<Channel>) {
    *locked(&CHANNELS) = Some(channels);
}

pub fn posts(channel: &str) -> Option<Vec<Post>> {
    locked(&POSTS).as_ref()?.get(channel).cloned()
}

pub fn set_posts(channel: String, posts: Vec<Post>) {
    locked(&POSTS)
        .get_or_insert_with(HashMap::new)
        .insert(channel, posts);
}

/// The full-size picture of a linked page, kept on disk so that it shows at
/// once the next time. The first call starts the fetch.
pub fn link_picture(url: &str, dir: &Path, ctx: &egui::Context) -> Option<(String, Arc<[u8]>)> {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    let key = format!("link-{:016x}", hasher.finish());
    let mut videos = locked(&VIDEOS);
    let videos = videos.get_or_insert_with(HashMap::new);
    if let Some(found) = videos.get(&key) {
        return found.clone().map(|bytes| (key, bytes));
    }
    videos.insert(key.clone(), None);
    let (url, ctx, file) = (url.to_owned(), ctx.clone(), dir.join(&key));
    std::thread::spawn(move || {
        let bytes = std::fs::read(&file).ok().or_else(|| {
            let bytes = crate::backend::link_picture(url)?;
            if let Some(parent) = file.parent() {
                let _ = std::fs::create_dir_all(parent);
                let _ = std::fs::write(&file, &bytes);
            }
            Some(bytes)
        });
        if let Some(bytes) = bytes {
            locked(&VIDEOS)
                .get_or_insert_with(HashMap::new)
                .insert(key, Some(bytes.into()));
            ctx.request_repaint();
        }
    });
    None
}

/// Videos with sound, ready to post as a status.
static SONGS: Mutex<Vec<Result<PathBuf, String>>> = Mutex::new(Vec::new());
/// The longest status WhatsApp plays.
const STATUS_SECONDS: u64 = 30;

pub fn take_song_statuses() -> Vec<Result<PathBuf, String>> {
    std::mem::take(&mut *locked(&SONGS))
}

/// Puts the song's AAC sound under a still picture, as one MP4.
fn song_video(picture: &[u8], song: &[u8]) -> Result<Vec<u8>, String> {
    let text = |error: mp4::Error| error.to_string();
    let mut sound =
        mp4::Mp4Reader::read_header(std::io::Cursor::new(song), song.len() as u64).map_err(text)?;
    let (track_id, scale, config) = sound
        .tracks()
        .values()
        .find_map(|track| {
            let config = mp4::AacConfig {
                bitrate: track.bitrate(),
                profile: track.audio_profile().ok()?,
                freq_index: track.sample_freq_index().ok()?,
                chan_conf: track.channel_config().ok()?,
            };
            Some((track.track_id(), track.timescale(), config))
        })
        .ok_or("the song is not an AAC .m4a file")?;
    let mut samples = Vec::new();
    let mut heard = 0u64;
    for index in 1..=sound.sample_count(track_id).map_err(text)? {
        if heard >= STATUS_SECONDS * u64::from(scale) {
            break;
        }
        if let Some(sample) = sound.read_sample(track_id, index).map_err(text)? {
            heard += u64::from(sample.duration);
            samples.push(sample);
        }
    }
    // One picture a second, for as long as the sound lasts.
    let seconds = (heard / u64::from(scale.max(1))).max(1) as usize;
    let still = frames(picture)?.into_iter().next().ok_or("no picture")?.0;
    let pictures: Vec<_> = (0..seconds).map(|_| (still.clone(), 1000)).collect();
    let (silent, _, _) = gif_video(&pictures)?;

    let length = silent.len() as u64;
    let mut video =
        mp4::Mp4Reader::read_header(std::io::Cursor::new(silent), length).map_err(text)?;
    let track = &video.tracks()[&1];
    let video_config = mp4::AvcConfig {
        width: track.width(),
        height: track.height(),
        seq_param_set: track.sequence_parameter_set().map_err(text)?.to_vec(),
        pic_param_set: track.picture_parameter_set().map_err(text)?.to_vec(),
    };
    let brands = mp4::Mp4Config {
        major_brand: (*b"isom").into(),
        minor_version: 512,
        compatible_brands: [b"isom", b"iso2", b"avc1", b"mp41"]
            .map(|brand| (*brand).into())
            .to_vec(),
        timescale: 1000,
    };
    let mut writer =
        mp4::Mp4Writer::write_start(std::io::Cursor::new(Vec::new()), &brands).map_err(text)?;
    writer
        .add_track(&mp4::TrackConfig {
            track_type: mp4::TrackType::Video,
            timescale: 1000,
            language: "und".to_owned(),
            media_conf: mp4::MediaConfig::AvcConfig(video_config),
        })
        .map_err(text)?;
    writer
        .add_track(&mp4::TrackConfig {
            track_type: mp4::TrackType::Audio,
            timescale: scale,
            language: "und".to_owned(),
            media_conf: mp4::MediaConfig::AacConfig(config),
        })
        .map_err(text)?;
    for index in 1..=video.sample_count(1).map_err(text)? {
        if let Some(sample) = video.read_sample(1, index).map_err(text)? {
            writer.write_sample(1, &sample).map_err(text)?;
        }
    }
    for sample in &samples {
        writer.write_sample(2, sample).map_err(text)?;
    }
    writer.write_end().map_err(text)?;
    Ok(writer.into_writer().into_inner())
}

/// Asks for a picture, then a song, and makes a status video of them.
pub fn song_status_from_files(dir: PathBuf, ctx: egui::Context) {
    std::thread::spawn(move || {
        let Some(picture) = rfd::FileDialog::new()
            .set_title("Picture for the status")
            .add_filter("Pictures", &["png", "jpg", "jpeg", "webp"])
            .pick_file()
        else {
            return;
        };
        let Some(song) = rfd::FileDialog::new()
            .set_title("Song (.m4a)")
            .add_filter("AAC songs", &["m4a", "mp4"])
            .pick_file()
        else {
            return;
        };
        let read = |path: &Path| std::fs::read(path).map_err(|error| error.to_string());
        let made = read(&picture)
            .and_then(|picture| song_video(&picture, &read(&song)?))
            .and_then(|bytes| {
                std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |time| time.as_nanos());
                let path = dir.join(format!("song-{stamp}.mp4"));
                std::fs::write(&path, bytes).map_err(|error| error.to_string())?;
                Ok(path)
            });
        locked(&SONGS).push(made);
        ctx.request_repaint();
    });
}

#[cfg(test)]
mod song_tests {
    #[test]
    fn a_picture_and_a_song_make_a_video_with_both_tracks() {
        // A tiny AAC track of silent frames.
        let brands = mp4::Mp4Config {
            major_brand: (*b"M4A ").into(),
            minor_version: 0,
            compatible_brands: vec![(*b"mp42").into()],
            timescale: 1000,
        };
        let mut writer =
            mp4::Mp4Writer::write_start(std::io::Cursor::new(Vec::new()), &brands).unwrap();
        writer
            .add_track(&mp4::TrackConfig {
                track_type: mp4::TrackType::Audio,
                timescale: 44_100,
                language: "und".to_owned(),
                media_conf: mp4::MediaConfig::AacConfig(Default::default()),
            })
            .unwrap();
        for index in 0..90u64 {
            writer
                .write_sample(
                    1,
                    &mp4::Mp4Sample {
                        start_time: index * 1024,
                        duration: 1024,
                        rendering_offset: 0,
                        is_sync: true,
                        bytes: vec![0x21, 0x10, 0x04, 0x60, 0x8c, 0x1c].into(),
                    },
                )
                .unwrap();
        }
        writer.write_end().unwrap();
        let song = writer.into_writer().into_inner();
        let mut picture = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(64, 48, image::Rgba([200, 60, 20, 255]))
            .write_to(&mut picture, image::ImageFormat::Png)
            .unwrap();
        let bytes = super::song_video(&picture.into_inner(), &song).unwrap();
        let size = bytes.len() as u64;
        let video = mp4::Mp4Reader::read_header(std::io::Cursor::new(bytes), size).unwrap();
        assert_eq!(video.tracks().len(), 2);
    }
}

static PICKED_SOUND: Mutex<Option<(&'static str, PathBuf)>> = Mutex::new(None);

pub fn take_sound() -> Option<(&'static str, PathBuf)> {
    locked(&PICKED_SOUND).take()
}

/// Asks for a sound file to use for one of the call's sounds.
pub fn pick_sound(name: &'static str, ctx: egui::Context) {
    std::thread::spawn(move || {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Call sound")
            .add_filter("Audio", &["mp3", "wav", "ogg", "flac", "m4a"])
            .pick_file()
        {
            *locked(&PICKED_SOUND) = Some((name, path));
            ctx.request_repaint();
        }
    });
}

/// Shows a reaction just sent without reading the channel again.
pub fn add_reaction(channel: &str, post: u64, reaction: &str) {
    let mut posts = locked(&POSTS);
    let Some(post) = posts
        .as_mut()
        .and_then(|all| all.get_mut(channel))
        .and_then(|posts| posts.iter_mut().find(|entry| entry.id == post))
    else {
        return;
    };
    match post.reactions.iter_mut().find(|(code, _)| code == reaction) {
        Some((_, count)) => *count += 1,
        None => post.reactions.push((reaction.to_owned(), 1)),
    }
}

static SENDING: Mutex<Option<HashMap<String, PathBuf>>> = Mutex::new(None);
/// Chats with a sticker still being fetched and converted.
static PREPARING: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Keeps where each file being sent is, to picture it while it uploads.
pub fn remember_sending(paths: &[PathBuf]) {
    let mut sending = locked(&SENDING);
    let sending = sending.get_or_insert_with(HashMap::new);
    for path in paths {
        if let Some(name) = path.file_name() {
            sending.insert(name.to_string_lossy().into_owned(), path.clone());
        }
    }
}

pub fn sending_path(name: &str) -> Option<PathBuf> {
    locked(&SENDING).as_ref()?.get(name).cloned()
}

pub fn preparing(chat: &str) -> usize {
    locked(&PREPARING).iter().filter(|id| *id == chat).count()
}

/// Saves a channel's picture and shows it in the list.
pub fn fetch_channel_picture(channel: String, address: String, dir: PathBuf) {
    std::thread::spawn(move || {
        let url = if address.starts_with('/') {
            format!("https://pps.whatsapp.net{address}")
        } else {
            address
        };
        let name: String = channel
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        let file = dir.join(format!("{name}.jpg"));
        if !file.is_file() {
            let Ok(bytes) = download(&url) else {
                log::warn!("could not fetch a channel picture");
                return;
            };
            if std::fs::create_dir_all(&dir).is_err() || std::fs::write(&file, bytes).is_err() {
                return;
            }
        }
        if let Some(entry) = locked(&CHANNELS)
            .as_mut()
            .and_then(|all| all.iter_mut().find(|entry| entry.id == channel))
        {
            entry.picture = Some(file);
        }
    });
}

/// A file from WhatsApp's servers, for media the library could not fetch.
pub fn fetch(url: &str) -> Option<Vec<u8>> {
    download(url).ok()
}

/// Turns one picture already in memory into a sticker to send.
pub fn sticker_from_bytes(chat: String, bytes: Vec<u8>, dir: PathBuf, ctx: egui::Context) {
    locked(&PREPARING).push(chat.clone());
    ctx.request_repaint();
    std::thread::spawn(move || {
        let made = frames(&bytes).and_then(|frames| sticker(&frames));
        {
            let mut preparing = locked(&PREPARING);
            if let Some(at) = preparing.iter().position(|waiting| *waiting == chat) {
                preparing.remove(at);
            }
        }
        finish(chat, &dir, made, &ctx);
    });
}

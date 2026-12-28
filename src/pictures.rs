//! Pictures: files in the vault and the Warframe wiki's, loaded in the background so the window never waits for them.

use crate::settings::app_dir;
use eframe::egui::{self, ColorImage, TextureHandle};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex, OnceLock, RwLock};

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Source {
    /// A file name on the game's wiki. Downloaded once, then kept on this computer.
    Wiki(String),
    /// The picture of a YouTube video, by the video's id. Downloaded once, too.
    Video(String),
    File(PathBuf),
    /// The cover of an item in a media backlog, by its key. Found and downloaded once, too.
    Cover(String),
}

/// A picture as it is shown: where it comes from, its longest side, and whether it is drawn without color.
type Key = (Source, u32, bool);

#[derive(Clone)]
pub enum Pic {
    Loading,
    /// Not there, or not a kind of picture this app can read.
    Failed,
    Ready(TextureHandle),
}

struct Loader {
    pics: Mutex<HashMap<Key, Pic>>,
    queue: Mutex<mpsc::Sender<(Key, egui::Context)>>,
}

fn loader() -> &'static Loader {
    static L: OnceLock<Loader> = OnceLock::new();
    L.get_or_init(|| {
        let (send, receive) = mpsc::channel::<(Key, egui::Context)>();
        let receive = Arc::new(Mutex::new(receive));
        for _ in 0..6 {
            let receive = receive.clone();
            std::thread::spawn(move || loop {
                let Ok((key, ctx)) = receive.lock().unwrap().recv() else { return };
                let pic = match load(&key) {
                    Some(img) => Pic::Ready(ctx.load_texture("picture", img, egui::TextureOptions::LINEAR)),
                    None => Pic::Failed,
                };
                loader().pics.lock().unwrap().insert(key, pic);
                ctx.request_repaint();
            });
        }
        Loader { pics: Mutex::default(), queue: Mutex::new(send) }
    })
}

pub fn get(ctx: &egui::Context, source: Source, max: u32, gray: bool) -> Pic {
    if cfg!(test) {
        return Pic::Failed; // tests stay off the network
    }
    let l = loader();
    let key = (source, max, gray);
    let mut pics = l.pics.lock().unwrap();
    if let Some(p) = pics.get(&key) {
        return p.clone();
    }
    // Large pictures from notes seen earlier are let go; the ones on screen load again.
    let from_vault = |k: &Key| matches!(k.0, Source::File(_));
    if pics.keys().filter(|k| from_vault(k)).count() >= 60 {
        pics.retain(|k, _| !from_vault(k));
    }
    pics.insert(key.clone(), Pic::Loading);
    let _ = l.queue.lock().unwrap().send((key, ctx.clone()));
    Pic::Loading
}

/// Look again for covers that weren't found, with another key or vault.
pub fn retry_covers() {
    loader().pics.lock().unwrap().retain(|k, p| !matches!((&k.0, p), (Source::Cover(_), Pic::Failed)));
}

/// Text for an address, or a file name: "/", ":" and the like are written as %2F and %3A.
pub fn percent(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.!~'()".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The wiki's address for a file. The same text is a safe file name.
fn escaped(file: &str) -> String {
    percent(&file.replace(' ', "_"))
}

fn load((source, max, gray): &Key) -> Option<ColorImage> {
    let path = match source {
        Source::File(p) => p.clone(),
        Source::Wiki(file) => {
            let name = escaped(file);
            kept("wiki-images", &format!("https://wiki.warframe.com/images/{name}"), &name, &format!("{name}.{max}{gray}.part"))?
        }
        Source::Video(id) => kept("video-images", &format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"), &format!("{id}.jpg"), &format!("{id}.part"))?,
        // shortcut: covers stay in memory until the app closes (about 0.4 MB each), let old ones go when lists reach thousands
        Source::Cover(key) => {
            use std::hash::{Hash, Hasher};
            let mut h = std::hash::DefaultHasher::new();
            key.hash(&mut h);
            let dir = app_dir()?.join("covers");
            let path = dir.join(format!("{:016x}.jpg", h.finish()));
            if !path.exists() {
                // Kept small: the originals are up to several MB each.
                let img = image::load_from_memory(&crate::media::cover(key)?).ok()?;
                let part = path.with_extension("part");
                std::fs::create_dir_all(&dir).ok()?;
                img.resize(400, 400, image::imageops::FilterType::Triangle).to_rgb8().save_with_format(&part, image::ImageFormat::Jpeg).ok()?;
                std::fs::rename(part, &path).ok()?;
            }
            path
        }
    };
    // By content, not by name: a ".png" is sometimes a renamed JPEG.
    let img = image::load_from_memory(&std::fs::read(path).ok()?).ok()?;
    let img = if img.width().max(img.height()) > *max { img.resize(*max, *max, image::imageops::FilterType::Triangle) } else { img };
    let mut img = img.to_rgba8();
    if *gray {
        // The plugin's look for an empty shard slot: no color, brighter.
        for px in img.pixels_mut() {
            let l = 0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32;
            let l = (l * 1.6).min(255.0) as u8;
            (px[0], px[1], px[2]) = (l, l, l);
        }
    }
    Some(ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img))
}

/// A picture from the web: the copy in `folder` on this computer, downloaded the first time.
fn kept(folder: &str, url: &str, name: &str, part: &str) -> Option<PathBuf> {
    let dir = app_dir()?.join(folder);
    let path = dir.join(name);
    if !path.exists() {
        std::fs::create_dir_all(&dir).ok()?;
        download(url, &dir.join(part), &path)?;
    }
    Some(path)
}

/// Windows, macOS and most Linux systems come with curl, so the app needs no network code of its own.
fn curl() -> std::process::Command {
    let mut c = std::process::Command::new("curl");
    c.args(["-sfL", "--proto", "=https", "--max-time", "30", "--max-filesize", "20000000"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // no console window
    }
    c
}

/// What is at `url`. The address and `key` go in through a pipe, because other programs can see a command's arguments.
pub fn web(url: &str, key: Option<&str>) -> Option<Vec<u8>> {
    use std::io::Write;
    if !url.starts_with("https://") || url.contains(|c: char| c == '"' || c == '\\' || c.is_control()) {
        return None;
    }
    let mut child = curl().args(["-K", "-"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().ok()?;
    let header = key.map(|k| format!("header = \"Authorization: Bearer {k}\"\n")).unwrap_or_default();
    child.stdin.take()?.write_all(format!("url = \"{url}\"\n{header}").as_bytes()).ok()?;
    let out = child.wait_with_output().ok()?;
    out.status.success().then_some(out.stdout)
}

fn download(url: &str, part: &Path, to: &Path) -> Option<()> {
    let mut c = curl();
    c.arg("-o").arg(part).arg(url);
    if !c.status().is_ok_and(|s| s.success()) {
        let _ = std::fs::remove_file(part);
        return None;
    }
    std::fs::rename(part, to).ok()
}

// ---------------------------------------------------------------- files of the vault

/// The open vault's folder and its files that aren't notes.
static FILES: RwLock<(PathBuf, Vec<String>)> = RwLock::new((PathBuf::new(), Vec::new()));

pub fn open_vault(root: &Path, files: impl Iterator<Item = String>) {
    *FILES.write().unwrap() = (root.to_path_buf(), files.collect());
}

/// The file an embed or link means: its path in the vault, or only the end of it, in any letter case.
pub fn find(target: &str) -> Option<PathBuf> {
    let files = FILES.read().unwrap();
    find_in(&files.1, target).map(|f| files.0.join(f))
}

fn find_in<'a>(files: &'a [String], target: &str) -> Option<&'a String> {
    let t = target.trim().replace('\\', "/").to_lowercase();
    let t = t.trim_start_matches("../").trim_start_matches("./");
    files.iter().find(|f| f.to_lowercase() == t).or_else(|| files.iter().find(|f| f.to_lowercase().strip_suffix(t).is_some_and(|d| d.ends_with('/'))))
}

fn has_ending(target: &str, endings: &[&str]) -> bool {
    target.rsplit_once('.').is_some_and(|(_, e)| endings.contains(&e.trim().to_lowercase().as_str()))
}

pub fn is_picture(target: &str) -> bool {
    has_ending(target, &["png", "jpg", "jpeg", "webp", "gif", "svg", "bmp", "avif"])
}

/// Whether a link means a file and not a note, so no note is made for it. ("Version 1.2" is a note.)
pub fn is_file(target: &str) -> bool {
    is_picture(target) || has_ending(target, &["pdf", "mp3", "wav", "ogg", "flac", "m4a", "mp4", "webm", "mov", "mkv", "canvas", "zip", "json", "csv", "txt"])
}

/// "300" or "300x200" after the "|" of an embed.
pub fn size(spec: &str) -> Option<(f32, Option<f32>)> {
    let (w, h) = match spec.trim().split_once('x') {
        Some((w, h)) => (w, Some(h.trim().parse::<u16>().ok()? as f32)),
        None => (spec.trim(), None),
    };
    Some((w.trim().parse::<u16>().ok()? as f32, h)).filter(|s| s.0 > 0.0 && s.1 != Some(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embeds_find_their_files() {
        let files = ["Art/Cover One.PNG", "b.webp", "Art/b.webp"].map(String::from);
        assert_eq!(find_in(&files, "cover one.png"), Some(&files[0]));
        assert_eq!(find_in(&files, "Art/b.webp"), Some(&files[2]));
        assert_eq!(find_in(&files, "b.webp"), Some(&files[1]));
        assert_eq!(find_in(&files, "../art/cover one.png"), Some(&files[0]));
        assert_eq!((find_in(&files, "c.png"), find_in(&files, "one.png")), (None, None));
        assert!(is_file("x.PDF") && is_picture("a.b.jpeg") && !is_file("Version 1.2") && !is_file("Note"));
        assert_eq!(size("300"), Some((300.0, None)));
        assert_eq!(size("300x200"), Some((300.0, Some(200.0))));
        assert!(size("a caption").is_none() && size("0").is_none());
        assert_eq!(escaped("Icon Aura(xWhite)/..:x.png"), "Icon_Aura(xWhite)%2F..%3Ax.png");
    }

    #[test]
    fn every_kind_of_picture_loads() {
        let dir = std::env::temp_dir().join(format!("celadon-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let img = image::DynamicImage::from(image::RgbImage::from_pixel(40, 20, image::Rgb([200, 10, 10])));
        for name in ["a.png", "a.jpg", "a.webp", "a.gif"] {
            let p = dir.join(name);
            img.save(&p).unwrap();
            assert_eq!(load(&(Source::File(p.clone()), 100, false)).unwrap().resolution(), [40, 20], "{name}");
            assert_eq!(load(&(Source::File(p), 20, false)).unwrap().resolution(), [20, 10], "{name}");
        }
        assert!(load(&(Source::File(dir.join("none.png")), 20, false)).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! Image boards: a folder "Name.board" with pictures and what is drawn on them, made so that a sync tool can't break it.
//!
//! - Every computer writes only its own `<device>.json`, so no file is ever changed in two places. Reading merges all of them
//!   (conflict copies too): for each item the newest change counts.
//! - Pictures are copied in under a name made from their content and never changed. One that hasn't arrived yet is waited for.
//! - Opening or looking around writes nothing.

use crate::*;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver};
use std::{fs, io};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Image,
    Pen,
    Highlighter,
    Arrow,
    Box,
    Circle,
    Text,
}

const KINDS: [(Kind, &str); 7] = [(Kind::Image, "image"), (Kind::Pen, "pen"), (Kind::Highlighter, "highlighter"), (Kind::Arrow, "arrow"), (Kind::Box, "box"), (Kind::Circle, "circle"), (Kind::Text, "text")];

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub kind: Kind,
    /// The picture a mark is on, or "". Its points then count from that picture's corner, in picture widths, so it moves along.
    pub on: String,
    pub z: f64,
    pub color: Color32,
    /// Of the line; for text the size of the letters.
    pub width: f32,
    /// Two corners, the points of a line, or where text starts.
    pub pts: Vec<Pos2>,
    /// What a text says; the file of a picture.
    pub text: String,
}

impl Item {
    fn to_value(&self) -> Value {
        let kind = KINDS.iter().find(|k| k.0 == self.kind).unwrap().1;
        let round = |x: f32| (x as f64 * 1e5).round() / 1e5;
        let pts: Vec<f64> = self.pts.iter().flat_map(|p| [round(p.x), round(p.y)]).collect();
        json!({"kind": kind, "on": self.on, "z": self.z, "color": blocks::hex(self.color), "width": round(self.width), "pts": pts, "text": self.text})
    }

    /// None: deleted, or nothing this version knows. It is kept in the file all the same.
    fn read(v: &Value) -> Option<Self> {
        let kind = KINDS.iter().find(|k| v["kind"] == k.1)?.0;
        let num = |v: &Value| v.as_f64().map(|x| x as f32).filter(|x| x.abs() < 1e9);
        let nums: Vec<f32> = v["pts"].as_array()?.iter().map(num).collect::<Option<_>>()?;
        let pts: Vec<Pos2> = nums.chunks_exact(2).map(|c| Pos2::new(c[0], c[1])).collect();
        let text = v["text"].as_str()?.to_string();
        let ok = match kind {
            Kind::Image => pts.len() == 2 && pts[1].x > pts[0].x && pts[1].y > pts[0].y && plain_name(&text),
            Kind::Arrow | Kind::Box | Kind::Circle => pts.len() == 2,
            _ => !pts.is_empty(),
        };
        let on = if kind == Kind::Image { "" } else { v["on"].as_str()? };
        let width = num(&v["width"]).filter(|w| *w >= 0.0)?;
        ok.then_some(Self { kind, on: on.into(), z: v["z"].as_f64()?, color: graphs::color(v["color"].as_str()?)?, width, pts, text })
    }
}

/// A file in the board's own folder, not a path to somewhere else.
fn plain_name(name: &str) -> bool {
    !name.starts_with('.') && !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
}

pub fn random_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    format!("{:016x}", std::hash::RandomState::new().build_hasher().finish())
}

/// What this computer calls its own file in every board.
pub fn device() -> String {
    let file = app_dir().map(|d| d.join("device.txt"));
    let known = file.as_ref().and_then(|f| fs::read_to_string(f).ok()).map(|t| t.trim().to_string()).filter(|t| plain_name(t));
    known.unwrap_or_else(|| {
        let id = random_id();
        if let Some(f) = file {
            let _ = f.parent().map(fs::create_dir_all);
            let _ = fs::write(f, &id);
        }
        id
    })
}

/// A picture to put on a board.
pub enum Source {
    File(PathBuf),
    Pixels(Arc<egui::ColorImage>),
}

type Imported = Vec<Result<(String, Vec2), String>>;

pub struct Sheet {
    pub dir: PathBuf,
    device: String,
    /// Every item ever made: when it last changed, and what it is (null: deleted).
    entries: BTreeMap<String, (u64, Value)>,
    /// Date and size of the files read so far.
    seen: HashMap<PathBuf, (SystemTime, u64)>,
    pub items: HashMap<String, Item>,
    /// What is shown, from back to front.
    pub order: Vec<String>,
    undo: Vec<Vec<(String, Value)>>,
    redo: Vec<Vec<(String, Value)>>,
    pub dirty: bool,
    /// Changed since the app last looked.
    pub touched: bool,
    /// Pictures being copied in, and where their middle goes.
    jobs: Vec<(Receiver<Imported>, Pos2)>,
    /// Which pictures are in the folder.
    there: HashMap<String, bool>,
    pub view: canvas::View,
}

impl Sheet {
    pub fn open(dir: PathBuf, device: &str) -> (Self, Option<String>) {
        let mut s = Self {
            dir,
            device: device.into(),
            entries: BTreeMap::new(),
            seen: HashMap::new(),
            items: HashMap::new(),
            order: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            dirty: false,
            touched: false,
            jobs: Vec::new(),
            there: HashMap::new(),
            view: Default::default(),
        };
        let said = s.merge();
        (s, said)
    }

    /// Take in what the files say that is newer. Returns what to tell the person, if something can't be read.
    pub fn merge(&mut self) -> Option<String> {
        let (mut said, mut new) = (None, false);
        for e in fs::read_dir(&self.dir).ok()?.flatten() {
            let path = e.path();
            let Ok(m) = e.metadata() else { continue };
            let now = (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len());
            if path.extension().is_none_or(|x| x != "json") || self.seen.get(&path) == Some(&now) {
                continue;
            }
            // One that is locked is read next time.
            let Ok(bytes) = fs::read(&path) else { continue };
            self.seen.insert(path.clone(), now);
            let Some(all) = parse(&bytes) else {
                said = Some(format!("Part of this board can't be read: {}", path.display()));
                continue;
            };
            for (id, at, v) in all {
                // At the same moment any rule will do, as long as every computer has the same one.
                let newer = self.entries.get(&id).is_none_or(|(t, old)| at > *t || (at == *t && v != *old && v.to_string() > old.to_string()));
                if newer {
                    self.show(&id, &v);
                    self.entries.insert(id, (at, v));
                    new = true;
                }
            }
        }
        if new {
            self.sort();
        }
        said
    }

    pub fn save(&mut self) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        self.merge();
        let own = self.dir.join(format!("{}.json", self.device));
        if own.exists() && parse(&fs::read(&own)?).is_none() {
            fs::rename(&own, vault::free_path(&self.dir, &format!("{} (unreadable)", self.device), ".txt"))?;
        }
        vault::write_safe(&own, self.to_text())?;
        if let Ok(m) = fs::metadata(&own) {
            self.seen.insert(own, (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len()));
        }
        self.dirty = false;
        Ok(())
    }

    /// When the board can't be saved as the app closes: put this file in the board's folder and nothing is lost.
    pub fn rescue(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let title = self.dir.file_name().unwrap_or_default().to_string_lossy();
        fs::write(vault::free_path(dir, &title, ".json"), self.to_text())
    }

    fn to_text(&self) -> String {
        // shortcut: deleted items stay listed for good (about 30 bytes each), clean up when boards see 100,000s of them
        let items: serde_json::Map<String, Value> = self.entries.iter().map(|(id, (at, v))| (id.clone(), json!([at, v]))).collect();
        json!({"version": 1, "items": items}).to_string()
    }

    fn show(&mut self, id: &str, v: &Value) {
        match Item::read(v) {
            Some(i) => _ = self.items.insert(id.into(), i),
            None => _ = self.items.remove(id),
        }
    }

    /// By height, and each mark right after the picture it is on. Marks of a deleted picture aren't shown.
    fn sort(&mut self) {
        let mut ids: Vec<&String> = self.items.keys().collect();
        ids.sort_by(|a, b| self.items[*a].z.total_cmp(&self.items[*b].z).then(a.cmp(b)));
        let mut marks: HashMap<&str, Vec<&String>> = HashMap::new();
        for id in &ids {
            marks.entry(&self.items[*id].on).or_default().push(id);
        }
        let mut order = Vec::new();
        for id in marks.get("").into_iter().flatten() {
            order.push(id.to_string());
            if self.items[*id].kind == Kind::Image {
                order.extend(marks.get(id.as_str()).into_iter().flatten().map(|m| m.to_string()));
            }
        }
        self.order = order;
    }

    /// Change, add or delete (None) items as one step for undo.
    pub fn change(&mut self, edits: Vec<(String, Option<Item>)>) {
        if edits.is_empty() {
            return;
        }
        let edits = edits.into_iter().map(|(id, i)| (id, i.map_or(Value::Null, |i| i.to_value()))).collect();
        let before = self.put(edits);
        self.undo.push(before);
        self.redo.clear();
    }

    /// Returns what was there.
    fn put(&mut self, edits: Vec<(String, Value)>) -> Vec<(String, Value)> {
        // Later than all that is known, even if another computer's clock is ahead.
        let last = self.entries.values().map(|e| e.0).max().unwrap_or(0);
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64).max(last + 1);
        let mut before = Vec::new();
        for (id, v) in edits {
            self.show(&id, &v);
            let old = self.entries.insert(id.clone(), (now, v)).map_or(Value::Null, |e| e.1);
            before.push((id, old));
        }
        self.sort();
        (self.dirty, self.touched) = (true, true);
        before
    }

    pub fn step(&mut self, back: bool) {
        let from = if back { &mut self.undo } else { &mut self.redo };
        let Some(edits) = from.pop() else { return };
        let before = self.put(edits);
        if back { &mut self.redo } else { &mut self.undo }.push(before);
    }

    pub fn can_step(&self, back: bool) -> bool {
        !if back { &self.undo } else { &self.redo }.is_empty()
    }

    /// Above everything, or below it.
    pub fn next_z(&self, top: bool) -> f64 {
        let z = self.items.values().map(|i| i.z);
        if top { z.fold(0.0, f64::max) + 1.0 } else { z.fold(0.0, f64::min) - 1.0 }
    }

    // ------------------------------------------------------------ pictures

    /// Copy pictures in, in the background. `list` runs there too, so it may ask the person.
    pub fn import(&mut self, ctx: &egui::Context, at: Pos2, list: impl FnOnce() -> Vec<Source> + Send + 'static) {
        let (tell, done) = channel();
        let (dir, ctx) = (self.dir.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tell.send(list().into_iter().map(|s| keep(&dir, s)).collect());
            ctx.request_repaint();
        });
        self.jobs.push((done, at));
    }

    pub fn importing(&self) -> bool {
        !self.jobs.is_empty()
    }

    /// Put copied pictures on the board. `wait`: for all of them. Returns what to tell the person.
    pub fn collect(&mut self, wait: bool) -> Option<String> {
        let mut said = None;
        for (done, at) in std::mem::take(&mut self.jobs) {
            let got = if wait { done.recv().ok() } else { done.try_recv().ok() };
            match got {
                Some(list) => said = self.place(list, at).or(said),
                None if wait => {}
                None => self.jobs.push((done, at)),
            }
        }
        said
    }

    fn place(&mut self, list: Imported, at: Pos2) -> Option<String> {
        let (good, bad): (Vec<_>, Vec<_>) = list.into_iter().partition(|r| r.is_ok());
        let good: Vec<(String, Vec2)> = good.into_iter().flatten().collect();
        if !good.is_empty() {
            let sizes: Vec<Vec2> = good.iter().map(|g| g.1).collect();
            let rects = match sizes[..] {
                [one] => vec![Rect::from_min_size(Pos2::ZERO, one * (800.0 / one.max_elem()).min(1.0))],
                _ => rows(&sizes, 400.0),
            };
            let all = rects.iter().fold(Rect::NOTHING, |a, r| a | *r);
            let z = self.next_z(true);
            let edits: Vec<_> = good.into_iter().zip(rects).enumerate().map(|(k, ((file, _), r))| {
                let r = r.translate(at - all.center());
                (random_id(), Some(Item { kind: Kind::Image, on: String::new(), z: z + k as f64, color: Color32::WHITE, width: 0.0, pts: vec![r.min, r.max], text: file }))
            }).collect();
            self.view.placed(edits.iter().map(|e| e.0.clone()).collect(), self.order.is_empty());
            for e in edits.iter().flat_map(|e| &e.1) {
                self.there.insert(e.text.clone(), true);
            }
            self.change(edits);
        }
        let first = bad.into_iter().find_map(|b| b.err())?;
        Some(format!("Couldn't add {first}"))
    }

    pub fn has(&mut self, file: &str) -> bool {
        if let Some(t) = self.there.get(file) {
            return *t;
        }
        let t = self.dir.join(file).is_file();
        self.there.insert(file.into(), t);
        t
    }

    /// Look again for pictures that weren't there. One may also be in another board, such as this one under its old name.
    pub fn look_again(&mut self, others: &[PathBuf]) {
        for (file, there) in self.there.iter_mut().filter(|t| !*t.1) {
            let to = self.dir.join(file);
            let copy = || others.iter().map(|d| d.join(file)).find(|p| p.is_file()).and_then(|p| fs::read(p).ok());
            *there = to.is_file() || copy().is_some_and(|bytes| vault::write_safe(&to, bytes).is_ok());
        }
    }
}

fn parse(bytes: &[u8]) -> Option<Vec<(String, u64, Value)>> {
    let mut v: Value = serde_json::from_slice(bytes).ok()?;
    let Value::Object(items) = v.get_mut("items")?.take() else { return None };
    // (A time beyond this is damage; it would win for ever.)
    Some(items.into_iter().filter_map(|(id, mut e)| Some((id, e[0].as_u64().filter(|t| *t < 1 << 53)?, e.get_mut(1)?.take()))).collect())
}

/// Copy a picture into the board. The same content always gets the same name, on every computer.
fn keep(dir: &Path, source: Source) -> Result<(String, Vec2), String> {
    let (name, bytes) = match source {
        Source::File(p) => {
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            let bytes = fs::read(&p).map_err(|e| format!("{name}: {e}"))?;
            (name, bytes)
        }
        Source::Pixels(img) => {
            let [w, h] = img.resolution();
            let raw = img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
            let mut out = io::Cursor::new(Vec::new());
            let made = image::RgbaImage::from_raw(w as u32, h as u32, raw).map(|i| i.write_to(&mut out, image::ImageFormat::Png));
            if !matches!(made, Some(Ok(()))) {
                return Err("the copied picture".into());
            }
            ("the copied picture".into(), out.into_inner())
        }
    };
    let Some((size, end)) = pictures::measure(&bytes) else { return Err(format!("{name}: only PNG, JPEG, WebP and GIF pictures can be shown")) };
    let hash = pictures::hash(&bytes);
    let file = format!("{hash:016x}-{:x}.{end}", bytes.len());
    let to = dir.join(&file);
    if fs::metadata(&to).is_ok_and(|m| m.len() == bytes.len() as u64) {
        return Ok((file, size));
    }
    fs::create_dir_all(dir).and_then(|_| vault::write_safe(&to, &bytes)).map_err(|e| format!("{name}: {e}"))?;
    Ok((file, size))
}

/// Pictures of these sizes side by side, all `height` tall, in rows that make a block a bit wider than high.
pub fn rows(sizes: &[Vec2], height: f32) -> Vec<Rect> {
    let gap = height * 0.04;
    let widths: Vec<f32> = sizes.iter().map(|s| s.x / s.y * height).collect();
    // (At least two beside each other, to compare them.)
    let limit = (widths.iter().sum::<f32>() * height * 1.5).sqrt().max(widths.iter().take(2).sum::<f32>() + gap);
    let mut at = Pos2::ZERO;
    widths.into_iter().map(|w| {
        if at.x > 0.0 && at.x + w > limit * 1.1 {
            at = Pos2::new(0.0, at.y + height + gap);
        }
        let r = Rect::from_min_size(at, Vec2::new(w, height));
        at.x += w + gap;
        r
    }).collect()
}

/// The system's window for picking files. It runs its own message loop, so it stays off the app's thread.
#[cfg(windows)]
pub fn pick(owner: isize) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows::core::{w, PWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Controls::Dialogs::*;
    let mut buf = vec![0u16; 1 << 16];
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: HWND(owner as _),
        lpstrFilter: w!("Pictures\0*.png;*.jpg;*.jpeg;*.webp;*.gif\0"),
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrTitle: w!("Add pictures"),
        Flags: OFN_EXPLORER | OFN_ALLOWMULTISELECT | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut o) }.as_bool() {
        return Vec::new();
    }
    // One file: its path. More: the folder, then their names.
    let mut parts = buf.split(|c| *c == 0).take_while(|p| !p.is_empty()).map(|p| PathBuf::from(std::ffi::OsString::from_wide(p)));
    let first = parts.next().unwrap_or_default();
    let more: Vec<PathBuf> = parts.map(|p| first.join(p)).collect();
    if more.is_empty() { vec![first] } else { more }
}

impl App {
    /// The board in the active tab.
    pub fn board_name(&self) -> Option<String> {
        match self.tabs.get(self.active) {
            Some(Tab::Board(n)) if self.vault.folders.contains(n) || self.boards.contains_key(n) => Some(n.clone()),
            _ => None,
        }
    }

    pub fn new_board(&mut self) {
        let folder = self.new_folder();
        match self.vault.create_board(&folder) {
            Ok(name) => self.open_tab(Tab::Board(name.clone()), name, false),
            Err(e) => self.status = format!("Couldn't create board: {e}"),
        }
    }

    pub fn board(&mut self, name: &str) -> Sheet {
        self.boards.remove(name).unwrap_or_else(|| {
            let (s, said) = Sheet::open(self.vault.file(name), &self.device);
            self.status = said.unwrap_or(std::mem::take(&mut self.status));
            s
        })
    }

    /// Put copied pictures on their boards and have what changed saved. `finish`: wait for them, and end typing.
    pub fn tend_boards(&mut self, finish: bool) {
        for s in self.boards.values_mut() {
            if finish {
                s.finish_typing();
            }
            if let Some(said) = s.collect(finish) {
                self.status = said;
            }
            if std::mem::take(&mut s.touched) {
                self.dirty_since = Some(Instant::now());
            }
        }
    }

    /// The other boards of the vault.
    pub fn other_boards(&self, name: &str) -> Vec<PathBuf> {
        let all: HashSet<&String> = self.vault.folders.iter().filter(|f| vault::is_board(f) && *f != name).collect();
        all.into_iter().map(|f| self.vault.file(f)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("celadon-boards-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn mark(text: &str) -> Item {
        Item { kind: Kind::Text, on: String::new(), z: 1.0, color: Color32::WHITE, width: 10.0, pts: vec![Pos2::new(1.5, 2.0)], text: text.into() }
    }

    fn png(w: u32) -> Vec<u8> {
        let mut out = io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(w, 20, image::Rgb([200, 10, 10])).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    /// What a sync tool does: newer files go to the other side.
    fn sync(from: &Path, to: &Path, only: &str) {
        for e in fs::read_dir(from).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(only)) {
            fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }

    fn texts(s: &Sheet) -> Vec<&str> {
        let mut t: Vec<&str> = s.items.values().map(|i| i.text.as_str()).collect();
        t.sort();
        t
    }

    #[test]
    fn damaged_files_are_no_board() {
        for t in ["[]", "[1]", "5", "\"x\"", "null", "{}", "{\"items\":[]}"] {
            assert!(parse(t.as_bytes()).is_none(), "{t}");
        }
        assert_eq!(parse(b"{\"items\":{\"a\":5,\"b\":[1,{}]}}").unwrap().len(), 1);
    }

    #[test]
    fn two_computers_never_lose_each_others_changes() {
        let (a, b) = (folder("a"), folder("b"));
        let (mut pc, mut laptop) = (Sheet::open(a.clone(), "pc").0, Sheet::open(b.clone(), "laptop").0);
        pc.change(vec![("x".into(), Some(mark("x"))), ("y".into(), Some(mark("y")))]);
        pc.save().unwrap();
        sync(&a, &b, "json");
        laptop.merge();
        assert_eq!(texts(&laptop), ["x", "y"]);
        // Both change the board while they can't see each other: one edits and adds, one deletes and adds.
        pc.change(vec![("x".into(), Some(mark("x2"))), ("pc".into(), Some(mark("from pc")))]);
        laptop.change(vec![("y".into(), None), ("lap".into(), Some(mark("from laptop")))]);
        pc.save().unwrap();
        laptop.save().unwrap();
        // No file is written by both, so there is nothing for a sync tool to call a conflict.
        assert!(!a.join("laptop.json").exists());
        sync(&a, &b, "pc.json");
        sync(&b, &a, "laptop.json");
        pc.merge();
        laptop.merge();
        assert_eq!(texts(&pc), ["from laptop", "from pc", "x2"]);
        assert_eq!(texts(&pc), texts(&laptop));
        assert_eq!(pc.order, laptop.order);
        // The same item changed on both: they agree on one.
        pc.change(vec![("x".into(), Some(mark("mine")))]);
        laptop.change(vec![("x".into(), Some(mark("yours")))]);
        pc.save().unwrap();
        laptop.save().unwrap();
        sync(&a, &b, "pc.json");
        sync(&b, &a, "laptop.json");
        pc.merge();
        laptop.merge();
        assert_eq!(pc.items, laptop.items);
        // Even a conflict copy (a folder copied by hand to another computer, say) is merged.
        let mut twin = Sheet::open(folder("twin"), "pc").0;
        twin.change(vec![("twin".into(), Some(mark("from twin")))]);
        fs::write(a.join("pc.sync-conflict-20261231-101010-ABCDEFG.json"), twin.to_text()).unwrap();
        pc.merge();
        assert!(texts(&pc).contains(&"from twin") && texts(&pc).contains(&"from pc"));
        // Looking writes nothing.
        let before = fs::read_dir(&b).unwrap().count();
        Sheet::open(b.clone(), "phone");
        assert_eq!(fs::read_dir(&b).unwrap().count(), before);
        for d in [a, b, twin.dir] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_clock_that_is_behind_and_damage_lose_nothing() {
        let d = folder("clock");
        let far = 4_000_000_000_000u64; // the year 2096
        let v = |t: &str| mark(t).to_value();
        fs::write(d.join("ahead.json"), json!({"version": 1, "items": {"x": [far, v("old")], "new": [far, {"kind": "hologram"}], "bad": [u64::MAX, v("never")]}}).to_string()).unwrap();
        let (mut s, said) = Sheet::open(d.clone(), "me");
        assert!(said.is_none() && texts(&s) == ["old"]);
        s.change(vec![("x".into(), Some(mark("newer")))]);
        // My own file got damaged: it is put aside, not written over. What another version made stays in the file.
        fs::write(d.join("me.json"), "{\"items\": {\"x\"").unwrap();
        s.save().unwrap();
        assert!(d.join("me (unreadable).txt").exists());
        assert!(fs::read_to_string(d.join("me.json")).unwrap().contains("hologram"));
        let again = Sheet::open(d.clone(), "other").0;
        assert_eq!(texts(&again), ["newer"]);
        // A half file is named, and the rest of the board still opens.
        fs::write(d.join("half.json"), "{\"items").unwrap();
        let (s, said) = Sheet::open(d.clone(), "me");
        assert!(said.unwrap().contains("half.json") && texts(&s) == ["newer"]);
        // A file from elsewhere can't point out of the board's folder.
        for bad in ["../secret.png", "C:\\x.png", "/etc/x.png", "a/b.png", ".hidden", ""] {
            let i = Item { kind: Kind::Image, pts: vec![Pos2::ZERO, Pos2::new(5.0, 5.0)], ..mark(bad) };
            assert!(Item::read(&i.to_value()).is_none(), "{bad}");
        }
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn pictures_are_kept_with_the_board_and_waited_for() {
        let ctx = egui::Context::default();
        let (from, a, b) = (folder("from"), folder("pa"), folder("pb"));
        // Names that differ between systems don't matter: the board doesn't use them.
        for (n, w) in [("Über das Bild (1).PNG", 30), ("same.png", 30), ("other.png", 60)] {
            fs::write(from.join(n), png(w)).unwrap();
        }
        fs::write(from.join("notes.txt"), "no picture").unwrap();
        let mut pc = Sheet::open(a.clone(), "pc").0;
        let list = ["Über das Bild (1).PNG", "same.png", "other.png", "notes.txt"].map(|n| Source::File(from.join(n)));
        pc.import(&ctx, Pos2::ZERO, move || list.into());
        assert!(pc.collect(true).unwrap().contains("notes.txt"));
        pc.import(&ctx, Pos2::ZERO, || vec![Source::Pixels(Arc::new(egui::ColorImage::filled([8, 4], Color32::RED)))]);
        assert!(pc.collect(true).is_none());
        pc.save().unwrap();
        assert_eq!(pc.items.len(), 4);
        let files = |d: &Path| fs::read_dir(d).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "png")).count();
        assert_eq!(files(&a), 3, "the same picture is kept once");
        // The original may go: the board has its own.
        fs::remove_dir_all(&from).unwrap();
        // The other computer gets the list first and the pictures later.
        sync(&a, &b, "json");
        let mut laptop = Sheet::open(b.clone(), "laptop").0;
        let names: Vec<String> = laptop.items.values().map(|i| i.text.clone()).collect();
        assert!(names.len() == 4 && names.iter().all(|n| !laptop.has(n)));
        laptop.look_again(&[]);
        assert!(names.iter().all(|n| !laptop.has(n)));
        sync(&a, &b, "png");
        laptop.look_again(&[]);
        assert!(names.iter().all(|n| laptop.has(n)));
        // The board was renamed on one computer while the other still wrote to the old name.
        let c = folder("pc-old-name");
        sync(&a, &c, "json");
        let mut old = Sheet::open(c.clone(), "laptop").0;
        assert!(!old.has(&names[0]));
        old.look_again(&[a.clone()]);
        assert!(old.has(&names[0]) && c.join(&names[0]).exists());
        for d in [a, b, c] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn undo_goes_both_ways() {
        let mut s = Sheet::open(folder("undo"), "me").0;
        s.change(vec![("a".into(), Some(mark("one")))]);
        s.change(vec![("a".into(), Some(mark("two")))]);
        s.change(vec![("a".into(), None)]);
        assert!(s.items.is_empty());
        s.step(true);
        assert_eq!(texts(&s), ["two"]);
        s.step(true);
        assert_eq!(texts(&s), ["one"]);
        s.step(false);
        assert_eq!(texts(&s), ["two"]);
        s.change(vec![("b".into(), Some(mark("new")))]);
        assert!(!s.can_step(false));
        let _ = fs::remove_dir_all(&s.dir);
    }
}

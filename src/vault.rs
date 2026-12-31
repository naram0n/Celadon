//! The vault: a folder of Markdown notes on disk.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct Note {
    /// Path relative to the vault, without ".md", using "/" (e.g. "Projects/Ideas").
    pub name: String,
    pub path: PathBuf,
    pub text: String,
    /// The file's date when we last read or wrote it.
    pub modified: SystemTime,
    /// Changed here and not written to the file yet.
    pub unsaved: bool,
}

impl Note {
    /// Last path part: what [[links]] usually refer to.
    pub fn title(&self) -> &str {
        self.name.rsplit('/').next().unwrap_or(&self.name)
    }
    /// Folder part of the name ("" at the vault's top level).
    pub fn folder(&self) -> &str {
        self.name.rsplit_once('/').map(|(f, _)| f).unwrap_or("")
    }
}

#[derive(Default)]
pub struct Vault {
    pub root: PathBuf,
    pub notes: Vec<Note>,
    /// Everything that is not a note (pictures, PDFs...), by relative path.
    pub files: Vec<String>,
    /// Every folder (relative, "/"-separated), including empty ones.
    pub folders: Vec<String>,
    /// Goes up on every change, so search results know when they are stale.
    pub rev: u32,
    /// Title of the last note whose other version, changed by another program, went to .trash.
    pub kept: Option<String>,
}

impl Vault {
    pub fn open(root: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(&root)?;
        let mut v = Self { root, ..Default::default() };
        v.rescan();
        Ok(v)
    }

    /// Bring the lists up to date with the disk. Only files with another date are read again; text not saved yet stays.
    pub fn rescan(&mut self) {
        if !self.root.is_dir() {
            return; // a drive that is gone for a moment doesn't empty the vault
        }
        let mut old: HashMap<PathBuf, Note> = self.notes.drain(..).map(|n| (n.path.clone(), n)).collect();
        self.files.clear();
        self.folders.clear();
        let root = self.root.clone();
        collect(&root, &root, self, &mut old);
        self.notes.extend(old.into_values().filter(|n| n.unsaved));
        self.notes.sort_by_key(|n| n.name.to_lowercase());
        self.folders.sort_by_key(|f| f.to_lowercase());
        self.rev += 1;
    }

    /// Find a note by link target: full relative name or bare title, case-insensitive.
    pub fn find(&self, target: &str) -> Option<usize> {
        let t = target.trim().trim_end_matches(".md").to_lowercase();
        self.notes
            .iter()
            .position(|n| n.name.to_lowercase() == t)
            .or_else(|| self.notes.iter().position(|n| n.title().to_lowercase() == t))
    }

    /// The same for a link in a note of `folder`: [text](Note.md) starts there, [[Note]] at the top of the vault.
    pub fn find_from(&self, folder: &str, target: &str) -> Option<usize> {
        near(folder, target).and_then(|n| self.find(&n)).or_else(|| self.find(target))
    }

    /// Create a note (and its folders) and return its index. Existing notes are never overwritten.
    pub fn create(&mut self, name: &str, text: &str) -> std::io::Result<usize> {
        let name = clean_name(name);
        if let Some(i) = self.position(&name) {
            return Ok(i);
        }
        let path = self.file(&format!("{name}.md"));
        if path.exists() {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "a file with that name exists but isn't readable text"));
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&path, text)?;
        self.add_folders(&name);
        let modified = disk_time(&path);
        self.notes.push(Note { name: name.clone(), path, text: text.to_string(), modified, unsaved: false });
        Ok(self.resorted(&name))
    }

    /// Where a path in the vault is on disk, with the system's own separators, like the paths read from there.
    pub fn file(&self, rel: &str) -> PathBuf {
        self.root.join(rel).components().collect()
    }

    fn position(&self, name: &str) -> Option<usize> {
        let name = name.to_lowercase();
        self.notes.iter().position(|n| n.name.to_lowercase() == name)
    }

    /// Sort after a change and say where `name` ended up.
    fn resorted(&mut self, name: &str) -> usize {
        self.rev += 1;
        self.notes.sort_by_key(|n| n.name.to_lowercase());
        self.position(name).unwrap()
    }

    pub fn create_folder(&mut self, parent: &str, base: &str) -> std::io::Result<String> {
        let start = if parent.is_empty() { base.to_string() } else { format!("{parent}/{base}") };
        let mut name = start.clone();
        let mut n = 1;
        while self.root.join(&name).exists() {
            name = format!("{start} {n}");
            n += 1;
        }
        fs::create_dir_all(self.root.join(&name))?;
        self.add_folders(&format!("{name}/x"));
        Ok(name)
    }

    /// Returns its path in the vault, like a folder's.
    pub fn create_board(&mut self, folder: &str) -> std::io::Result<String> {
        let path = free_path(&self.file(folder), "Untitled", BOARD);
        fs::create_dir_all(&path)?;
        let title = path.file_name().unwrap().to_string_lossy();
        let name = if folder.is_empty() { title.to_string() } else { format!("{folder}/{title}") };
        self.add_folders(&format!("{name}/x"));
        Ok(name)
    }

    pub fn trash_board(&mut self, name: &str, forever: bool) -> std::io::Result<()> {
        let path = self.file(name);
        if forever {
            fs::remove_dir_all(path)?;
        } else {
            let trash = self.root.join(".trash");
            fs::create_dir_all(&trash)?;
            let title = name.rsplit('/').next().unwrap_or(name).trim_end_matches(BOARD);
            fs::rename(path, free_path(&trash, title, BOARD))?;
        }
        self.folders.retain(|f| f != name);
        Ok(())
    }

    fn add_folders(&mut self, note: &str) {
        let parts: Vec<&str> = note.split('/').collect();
        for d in 1..parts.len() {
            let f = parts[..d].join("/");
            if !self.folders.contains(&f) {
                self.folders.push(f);
            }
        }
        self.folders.sort_by_key(|f| f.to_lowercase());
    }

    /// Write the note. If another program (a sync tool, say) changed the file since we read it, that version is kept in .trash.
    pub fn save(&mut self, i: usize) -> std::io::Result<()> {
        self.rev += 1;
        let path = self.notes[i].path.clone();
        let disk = disk_time(&path);
        // (Any other date: a sync tool or backup may put an older file back.)
        if disk != self.notes[i].modified && path.exists() {
            fs::copy(&path, self.trash_path(self.notes[i].title())?)?;
            self.notes[i].modified = disk; // trying again doesn't copy it again
            self.kept = Some(self.notes[i].title().to_string());
        }
        write_safe(&path, &self.notes[i].text)?;
        self.notes[i].modified = disk_time(&path);
        self.notes[i].unsaved = false;
        Ok(())
    }

    /// Pick up changes another program made to the file since we read it, unless there is text here that isn't saved yet.
    pub fn refresh(&mut self, i: usize) {
        let n = &mut self.notes[i];
        let t = disk_time(&n.path);
        if t != n.modified && !n.unsaved {
            if let Ok(text) = fs::read_to_string(&n.path) {
                (n.text, n.modified) = (text, t);
                self.rev += 1;
            }
        }
    }

    /// Last resort when the app closes and a note still can't be saved: a copy beside the vault's notes, or else in `other`.
    pub fn rescue(&self, i: usize, other: Option<PathBuf>) -> std::io::Result<PathBuf> {
        let mut last = std::io::Error::other("no folder to write to");
        for dir in [Some(self.root.clone()), other].into_iter().flatten() {
            let _ = fs::create_dir_all(&dir);
            let base = format!("{} (unsaved)", self.notes[i].title());
            let free = (0..).map(|n| dir.join(if n == 0 { format!("{base}.md") } else { format!("{base} {n}.md") })).find(|p| !p.exists()).unwrap();
            match fs::write(&free, &self.notes[i].text) {
                Ok(()) => return Ok(free),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    pub fn rename(&mut self, i: usize, new_name: &str) -> std::io::Result<usize> {
        let new_name = clean_name(new_name);
        let path = self.file(&format!("{new_name}.md"));
        // Changing only upper/lower case points at the same file on Windows, so that one is fine.
        if path.exists() && self.notes[i].name.to_lowercase() != new_name.to_lowercase() {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "a note with that name already exists"));
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::rename(&self.notes[i].path, &path)?;
        self.notes[i].path = path;
        self.notes[i].name = new_name.clone();
        self.add_folders(&new_name);
        Ok(self.resorted(&new_name))
    }

    /// Rename or move a folder with everything in it. Never merges it into one that is already there.
    pub fn rename_folder(&mut self, old: &str, new: &str) -> std::io::Result<()> {
        let to = self.file(new);
        if to.exists() && old.to_lowercase() != new.to_lowercase() {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "a folder with that name already exists"));
        }
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::rename(self.file(old), &to)?;
        let inside = |p: &str| moved(p, old, new);
        for k in 0..self.notes.len() {
            // (A note beside the folder may have the folder's name.)
            if let Some(name) = inside(&self.notes[k].name).filter(|_| self.notes[k].name != old) {
                self.notes[k].path = self.file(&format!("{name}.md"));
                self.notes[k].name = name;
            }
        }
        for p in self.files.iter_mut().chain(self.folders.iter_mut()) {
            if let Some(new) = inside(p) {
                *p = new;
            }
        }
        self.add_folders(&format!("{new}/x"));
        self.notes.sort_by_key(|n| n.name.to_lowercase());
        self.rev += 1;
        Ok(())
    }

    /// The notes whose [[links]] point at note `i`, with their text as it should be once `i` is called `new_name`.
    pub fn link_edits(&self, i: usize, new_name: &str) -> Vec<(String, String)> {
        let new_name = clean_name(new_name);
        let title = new_name.rsplit('/').next().unwrap();
        let old = self.notes[i].title().to_lowercase();
        // The bare title is enough unless another note has the same one.
        let unique = !self.notes.iter().enumerate().any(|(k, n)| k != i && n.title().eq_ignore_ascii_case(title));
        let new = if unique { title } else { &new_name };
        let wiki = |target: &str| (target.rsplit('/').next().unwrap().to_lowercase() == old && self.find(target) == Some(i)).then(|| new.to_string());
        self.relinked(wiki, |k| if k == i { new_name.clone() } else { self.notes[k].name.clone() })
    }

    /// The same for links that name `folder`, once it is called `new_name`.
    pub fn folder_link_edits(&self, folder: &str, new_name: &str) -> Vec<(String, String)> {
        let wiki = |target: &str| {
            let (head, rest) = (target.get(..folder.len())?, target.get(folder.len()..)?);
            (rest.starts_with('/') && head.to_lowercase() == folder.to_lowercase()).then(|| format!("{new_name}{rest}"))
        };
        // (A note beside the folder may have the folder's name.)
        self.relinked(wiki, |k| moved(&self.notes[k].name, folder, new_name).filter(|_| self.notes[k].name != folder).unwrap_or_else(|| self.notes[k].name.clone()))
    }

    /// Notes with links to change, and their text after that. `new`: another target for a [[link]]. `name`: what a note will
    /// be called; [text](Note.md) links are paths from one note to the other, so both ends count.
    fn relinked(&self, new: impl Fn(&str) -> Option<String>, name: impl Fn(usize) -> String) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (i, n) in self.notes.iter().enumerate() {
            let (mut text, mut rest, mut hit) = (String::new(), n.text.as_str(), false);
            while let Some(k) = rest.find("[[") {
                text.push_str(&rest[..k + 2]);
                rest = &rest[k + 2..];
                let end = rest.find(['|', '#', ']', '\n']).unwrap_or(rest.len());
                let target = rest[..end].trim().trim_end_matches(".md");
                if let Some(t) = new(target).filter(|t| t != target) {
                    text.push_str(&t);
                    rest = &rest[end..];
                    hit = true;
                }
            }
            text.push_str(rest);
            let own = name(i);
            let folder = own.rsplit_once('/').map_or("", |x| x.0);
            let (done, mut from) = (std::mem::take(&mut text), 0);
            while let Some(k) = done[from..].find("](").map(|k| from + k + 2) {
                text.push_str(&done[from..k]);
                from = k;
                let url = &done[k..k + done[k..].find([')', '\n']).unwrap_or(done.len() - k)];
                let Some(target) = crate::markdown::link_path(url) else { continue };
                let Some(to) = self.find_from(n.folder(), &target) else { continue };
                let new = name(to);
                let path = way(folder, &new);
                // Nothing moved, or both did and the way between them is the same.
                let same = path == way(n.folder(), &self.notes[to].name) && near(folder, &target).is_some_and(|x| x.to_lowercase() == new.to_lowercase());
                if same || (new == self.notes[to].name && folder == n.folder()) {
                    continue;
                }
                // Any "#part" and title stay.
                let len = url.find(" \"").unwrap_or(url.len());
                text.push_str(&path);
                from += url[..len].find('#').map_or(len, |h| if url.starts_with('<') { len } else { h });
                hit = true;
            }
            if hit {
                out.push((n.name.clone(), text + &done[from..]));
            }
        }
        out
    }

    /// Moves the file to a ".trash" folder inside the vault, or deletes it when `forever`.
    pub fn trash(&mut self, i: usize, forever: bool) -> std::io::Result<()> {
        if forever {
            fs::remove_file(&self.notes[i].path)?;
        } else {
            fs::rename(&self.notes[i].path, self.trash_path(self.notes[i].title())?)?;
        }
        self.notes.remove(i);
        self.rev += 1;
        Ok(())
    }

    /// A free file name in the vault's .trash folder.
    fn trash_path(&self, title: &str) -> std::io::Result<PathBuf> {
        let trash = self.root.join(".trash");
        fs::create_dir_all(&trash)?;
        Ok(free_path(&trash, title, ".md"))
    }

    pub fn unused_name(&self, base: &str) -> String {
        let mut name = base.to_string();
        let mut n = 1;
        while self.root.join(format!("{name}.md")).exists() {
            name = format!("{base} {n}");
            n += 1;
        }
        name
    }
}

/// Whether a folder is an image board (see `boards`).
pub fn is_board(folder: &str) -> bool {
    folder.ends_with(BOARD)
}

pub const BOARD: &str = ".board";

/// `base` + `end` in `dir`, with a number between them if that is taken.
pub fn free_path(dir: &Path, base: &str, end: &str) -> PathBuf {
    let mut path = dir.join(format!("{base}{end}"));
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("{base} {n}{end}"));
        n += 1;
    }
    path
}

fn disk_time(p: &Path) -> SystemTime {
    fs::metadata(p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH)
}

/// Replace a file in one step, so a crash or power cut leaves the old text or the new, never half of it.
pub fn write_safe(path: &Path, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); // two threads may write in one folder
    let path = &fs::canonicalize(path).unwrap_or_else(|_| path.into()); // a link stays a link
    let part = path.with_file_name(format!(".celadon-{}-{}.part", std::process::id(), COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let mut f = fs::File::create(&part)?;
    // The new file stands for the old one: same creation date, same permissions.
    if let Ok(old) = fs::metadata(path) {
        #[cfg(windows)]
        if let Ok(t) = old.created() {
            use std::os::windows::fs::FileTimesExt;
            let _ = f.set_times(fs::FileTimes::new().set_created(t));
        }
        #[cfg(unix)]
        let _ = f.set_permissions(old.permissions());
    }
    let written = f.write_all(text.as_ref()).and_then(|_| f.sync_all());
    drop(f);
    // A program that has the file open may allow writing into it, but not replacing it.
    let done = written.and_then(|_| fs::rename(&part, path).or_else(|_| fs::write(path, text.as_ref())));
    let _ = fs::remove_file(&part);
    done
}

/// Whether `e` in `dir` is a link to a folder that `dir` is in: following it would go round and round.
pub fn goes_round(dir: &Path, e: &fs::DirEntry) -> bool {
    let round = || Some(fs::canonicalize(dir).ok()?.starts_with(fs::canonicalize(e.path()).ok()?));
    e.file_type().is_ok_and(|t| t.is_symlink()) && round() != Some(false)
}

/// `old`: the notes as they are known, taken out as their files are found.
fn collect(root: &Path, dir: &Path, v: &mut Vault, old: &mut HashMap<PathBuf, Note>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        let hidden = p.file_name().and_then(|f| f.to_str()).is_some_and(|f| f.starts_with('.'));
        if hidden {
            continue;
        }
        let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        if p.is_dir() {
            if goes_round(dir, &e) {
                continue;
            }
            // What is in a board is the board's own business.
            let board = is_board(&rel);
            v.folders.push(rel);
            if !board {
                collect(root, &p, v, old);
            }
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("md")) {
            let (known, modified) = (old.remove(&p), disk_time(&p));
            if known.as_ref().is_some_and(|n| n.unsaved || n.modified == modified) {
                v.notes.extend(known);
                continue;
            }
            // Files that aren't UTF-8 text are left out: showing them empty would risk saving them empty. A note another
            // program has locked stays as it was, with its old date, so it is read next time.
            let Ok(text) = fs::read_to_string(&p) else {
                v.notes.extend(known);
                continue;
            };
            v.notes.push(Note { name: rel[..rel.len() - 3].to_string(), modified, path: p, text, unsaved: false });
        } else {
            v.files.push(rel);
        }
    }
}

/// Strip characters Windows won't allow in file names; keep "/" for folders, but never climb out of the vault.
pub fn clean_name(name: &str) -> String {
    // (Windows leaves out dots at the end of a folder's name.)
    let s = name.split('/').map(clean_part).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/");
    let s = s.split('/').map(|p| p.trim_end_matches(['.', ' '])).collect::<Vec<_>>().join("/") + &s[s.trim_end_matches(['.', ' ']).len()..];
    if s.is_empty() { "Untitled".into() } else { s }
}

/// Where `path` is once folder or note `old` is called `new` (None: it isn't in there).
pub fn moved(path: &str, old: &str, new: &str) -> Option<String> {
    path.strip_prefix(old).filter(|rest| rest.is_empty() || rest.starts_with('/')).map(|rest| format!("{new}{rest}"))
}

/// The note a path such as "../Note.md" means in a note of `folder`. None: not a path to a note.
pub fn near(folder: &str, target: &str) -> Option<String> {
    let mut path: Vec<&str> = folder.split('/').collect();
    for part in target.strip_suffix(".md")?.split('/').filter(|p| *p != ".") {
        if part == ".." {
            path.pop();
        } else {
            path.push(part);
        }
    }
    path.retain(|p| !p.is_empty());
    Some(path.join("/"))
}

/// The way back: the address in a note of `folder` that means note `to`.
fn way(folder: &str, to: &str) -> String {
    let (from, to): (Vec<&str>, Vec<&str>) = (folder.split('/').filter(|p| !p.is_empty()).collect(), to.split('/').collect());
    let same = from.iter().zip(&to[..to.len() - 1]).take_while(|(a, b)| a == b).count();
    let path = "../".repeat(from.len() - same) + &to[same..].join("/") + ".md";
    [("%", "%25"), (" ", "%20"), ("(", "%28"), (")", "%29"), ("#", "%23")].iter().fold(path, |p, (c, code)| p.replace(c, code))
}

/// One part of a name; "" when nothing in it is allowed. Names that start with a dot are hidden files, which aren't shown.
pub fn clean_part(part: &str) -> String {
    let s: String = part.chars().filter(|c| !matches!(c, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
    s.trim().trim_start_matches(['.', ' ']).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_round_trip() {
        let dir = std::env::temp_dir().join(format!("celadon-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut v = Vault::open(dir.clone()).unwrap();
        v.create("A", "links to [[B]]").unwrap();
        let b = v.create("Sub/Deep/B", "back to [[a]]").unwrap();
        assert_eq!(v.find("b"), Some(b));
        assert_eq!(v.folders, vec!["Sub", "Sub/Deep"]);
        assert_eq!(v.notes[b].folder(), "Sub/Deep");
        // Another program changes the file: a save keeps that version in .trash; a refresh picks it up.
        let path = v.notes[b].path.clone();
        fs::write(&path, "from sync").unwrap();
        v.notes[b].modified = SystemTime::UNIX_EPOCH;
        v.notes[b].text = "mine".into();
        v.save(b).unwrap();
        assert_eq!(fs::read_to_string(dir.join(".trash/B.md")).unwrap(), "from sync");
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
        fs::write(&path, "newer").unwrap();
        v.notes[b].modified = SystemTime::UNIX_EPOCH;
        v.refresh(b);
        assert_eq!(v.notes[b].text, "newer");
        // The same title in another folder is its own note.
        let other = v.create("B", "top").unwrap();
        assert_eq!(v.notes[other].name, "B");
        v.create_folder("", "Empty").unwrap();
        let a = v.rename(v.find("A").unwrap(), "Renamed").unwrap();
        // Links to a renamed note follow it; a title two notes share is linked by its full name.
        let l = v.create("L", "[[Renamed]] [[renamed|x]] [[Sub/Deep/B#h]] [[Other]]").unwrap();
        let a = v.find("Renamed").unwrap_or(a);
        assert_eq!(v.link_edits(a, "New"), vec![("L".to_string(), "[[New]] [[New|x]] [[Sub/Deep/B#h]] [[Other]]".to_string())]);
        let deep = v.find("Sub/Deep/B").unwrap();
        assert_eq!(v.link_edits(deep, "Sub/Deep/Renamed")[0].1, "[[Renamed]] [[renamed|x]] [[Sub/Deep/Renamed#h]] [[Other]]");
        v.trash(l, true).unwrap();
        assert!(!dir.join("L.md").exists() && !dir.join(".trash/L.md").exists());
        let a = v.find("Renamed").unwrap();
        v.trash(a, false).unwrap();
        let again = Vault::open(dir.clone()).unwrap();
        assert_eq!(again.notes.len(), 2);
        assert!(again.folders.contains(&"Empty".to_string()));
        assert_eq!(clean_name("../../x: y"), "x y");
        assert_eq!(clean_name("Etc./Inc. . /Wait..."), "Etc/Inc/Wait...");
        assert_eq!((clean_name(".Plan/ .b.c"), clean_part("?.")), ("Plan/b.c".to_string(), String::new()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn markdown_links_follow_their_note() {
        let dir = std::env::temp_dir().join(format!("celadon-links-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut v = Vault::open(dir.clone()).unwrap();
        for (name, text) in [("Plan", "[in](Box/In.md)"), ("Box/In", "[p](../Plan.md#a \"t\") [w](https://a.b/Plan.md) ![](x.png) [o](Other.md)"), ("Box/Other", "[[Plan]] [i](./In.md) [gone](Gone.md)")] {
            v.create(name, text).unwrap();
        }
        let edit = |v: &Vault, from: &str, to: &str| v.link_edits(v.find(from).unwrap(), to);
        let s = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(edit(&v, "Plan", "My (new) plan"), vec![
            s("Box/In", "[p](../My%20%28new%29%20plan.md#a \"t\") [w](https://a.b/Plan.md) ![](x.png) [o](Other.md)"),
            s("Box/Other", "[[My (new) plan]] [i](./In.md) [gone](Gone.md)"),
        ]);
        // A note that moves keeps its own links working, too.
        assert_eq!(edit(&v, "Box/In", "In"), vec![
            s("Box/In", "[p](Plan.md#a \"t\") [w](https://a.b/Plan.md) ![](x.png) [o](Box/Other.md)"),
            s("Box/Other", "[[Plan]] [i](../In.md) [gone](Gone.md)"),
            s("Plan", "[in](In.md)"),
        ]);
        // Links between notes that move together stay.
        assert_eq!(v.folder_link_edits("Box", "Crate"), vec![s("Plan", "[in](Crate/In.md)")]);
        // Other letter case is the same file, accents too.
        v.create("École", "").unwrap();
        v.rename(v.find("École").unwrap(), "école").unwrap();
        assert!(v.notes.iter().any(|n| n.name == "école"));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Notes another program has locked stay in the list, and a link to a folder above doesn't repeat them.
    #[cfg(windows)]
    #[test]
    fn locked_notes_and_folder_links() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("celadon-locked-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut v = Vault::open(dir.clone()).unwrap();
        v.create("A", "old").unwrap();
        let linked = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(dir.join("loop")).arg(&dir).output().unwrap();
        assert!(linked.status.success());
        fs::write(dir.join("A.md"), "newer").unwrap();
        v.notes[0].modified = SystemTime::UNIX_EPOCH;
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(dir.join("A.md")).unwrap();
        v.rescan();
        assert_eq!((v.notes.len(), v.notes[0].text.as_str()), (1, "old"));
        drop(lock);
        v.rescan();
        assert_eq!((v.notes.len(), v.notes[0].text.as_str()), (1, "newer"));
        fs::remove_dir(dir.join("loop")).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn other_programs_changes_are_kept() {
        let dir = std::env::temp_dir().join(format!("celadon-other-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut v = Vault::open(dir.clone()).unwrap();
        for n in ["Old", "Gone", "Typed"] {
            v.create(n, "mine").unwrap();
        }
        // An older file that was put back counts as a change too, and is copied once however often saving is tried.
        let old = dir.join("Old.md");
        let restore = |text: &str| {
            fs::write(&old, text).unwrap();
            fs::File::options().write(true).open(&old).unwrap().set_modified(SystemTime::now() - std::time::Duration::from_secs(9999)).unwrap();
        };
        restore("restored");
        let created = fs::metadata(&old).unwrap().created().ok();
        let lock = |on: bool| {
            let mut p = fs::metadata(&old).unwrap().permissions();
            p.set_readonly(on);
            fs::set_permissions(&old, p).unwrap();
        };
        let i = v.find("Old").unwrap();
        (v.notes[i].text, v.notes[i].unsaved) = ("typed".into(), true);
        lock(true);
        let failed = v.save(i).is_err() && v.save(i).is_err();
        lock(false);
        v.save(i).unwrap();
        assert!(failed || cfg!(unix)); // there a file that can't be written can still be replaced
        assert_eq!((fs::read_to_string(&old).unwrap(), fs::read_to_string(dir.join(".trash/Old.md")).unwrap()), ("typed".into(), "restored".into()));
        assert!(cfg!(unix) || fs::metadata(&old).unwrap().created().ok() == created);
        assert!(!dir.join(".trash/Old 1.md").exists() && v.kept.take().as_deref() == Some("Old"));
        restore("restored again");
        // Looking again finds new, changed and deleted files, and leaves text that isn't saved yet alone.
        fs::create_dir(dir.join("New")).unwrap();
        fs::write(dir.join("New/Phone.md"), "from the phone").unwrap();
        fs::remove_file(dir.join("Gone.md")).unwrap();
        fs::remove_file(dir.join("Typed.md")).unwrap();
        let i = v.find("Typed").unwrap();
        (v.notes[i].text, v.notes[i].unsaved) = ("typed".into(), true);
        v.rescan();
        let all: Vec<(&str, &str)> = v.notes.iter().map(|n| (n.name.as_str(), n.text.as_str())).collect();
        assert_eq!(all, [("New/Phone", "from the phone"), ("Old", "restored again"), ("Typed", "typed")]);
        assert_eq!(v.folders, ["New"]);
        // Nothing is left behind next to the notes.
        assert!(fs::read_dir(&dir).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().ends_with(".part")));
        let _ = fs::remove_dir_all(&dir);
    }
}

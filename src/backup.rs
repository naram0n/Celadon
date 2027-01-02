//! Quick backup: a dated copy of the open note or the whole vault, in a folder on the desktop.

use crate::*;
use std::path::Path;
use std::{fs, io};

const FOLDER: &str = "Celadon backups";

impl App {
    /// "Celadon backups" on the desktop, made if needed, and today's date to start the names in it with.
    fn backup_place(&self) -> io::Result<(PathBuf, String)> {
        // Screenshots and tests leave the person's desktop alone.
        let desktop = if self.screenshot.is_some() { shot_dir() } else { desktop()? };
        let dir = desktop.join(FOLDER);
        fs::create_dir_all(&dir)?;
        Ok((dir, today()?))
    }

    /// The text as it is here, so also what couldn't be saved yet.
    pub fn backup_note(&mut self, i: usize) {
        let n = &self.vault.notes[i];
        let done = self.backup_place().and_then(|(dir, day)| {
            let to = vault::free_path(&dir, &format!("{day} {}", n.title()), ".md");
            fs::write(&to, &n.text).map(|_| to)
        });
        self.status = match done {
            Ok(to) => format!("Backed up to {}", to.display()),
            Err(e) => format!("Couldn't back up {}: {e}", n.title()),
        };
    }

    /// Copies in the background: a vault can be large.
    pub fn backup_vault(&mut self, ctx: &egui::Context) {
        if self.backup.is_some() {
            self.status = "The last backup is still being made".into();
            return;
        }
        self.tend_boards(true);
        self.flush();
        if self.dirty_since.is_some() {
            return; // the message says which note isn't saved; the copy would have its old text
        }
        let (dir, day) = match self.backup_place() {
            Ok(x) => x,
            Err(e) => {
                self.status = format!("Couldn't back up the vault: {e}");
                return;
            }
        };
        let (tell, done) = std::sync::mpsc::channel();
        let (root, ctx) = (self.vault.root.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tell.send(copy_vault(&root, &dir, &day));
            ctx.request_repaint();
        });
        self.backup = Some(done);
        self.status = "Backing up the vault…".into();
    }
}

/// Returns the message to show.
fn copy_vault(root: &Path, dir: &Path, day: &str) -> String {
    let name = format!("{day} {}", root.file_name().map_or("Vault".into(), |n| n.to_string_lossy()));
    // Named as unfinished until everything is in it, so half a copy never looks like a backup.
    let part = vault::free_path(dir, &format!("{name} (unfinished)"), "");
    let mut failed = Vec::new();
    copy_folder(root, &part, &fs::canonicalize(dir).unwrap_or_else(|_| dir.into()), &mut failed);
    if let Some(first) = failed.first() {
        return format!("The backup is not complete: {} couldn't be copied, such as {first}. The rest is in {}", failed.len(), part.display());
    }
    let to = vault::free_path(dir, &name, "");
    match fs::rename(&part, &to) {
        Ok(()) => format!("Backed up to {}", to.display()),
        Err(e) => format!("Everything was copied to {}, but that couldn't be renamed: {e}", part.display()),
    }
}

/// Copy a folder with everything in it, hidden files too. What can't be copied goes to `failed` and the rest goes on.
/// `skip`: the backups themselves, which may be inside the vault.
fn copy_folder(from: &Path, to: &Path, skip: &Path, failed: &mut Vec<String>) {
    let entries = match fs::create_dir_all(to).and_then(|_| fs::read_dir(from)) {
        Ok(e) => e,
        Err(e) => return failed.push(format!("{} ({e})", from.display())),
    };
    for e in entries {
        let e = match e {
            Ok(e) => e,
            Err(e) => {
                failed.push(format!("part of {} ({e})", from.display()));
                continue;
            }
        };
        let (p, to) = (e.path(), to.join(e.file_name()));
        if p.is_dir() {
            if !vault::goes_round(from, &e) && fs::canonicalize(&p).ok().as_deref() != Some(skip) {
                copy_folder(&p, &to, skip, failed);
            }
        } else if let Err(e) = fs::copy(&p, &to) {
            failed.push(format!("{} ({e})", p.display()));
        }
    }
}

/// Asked from Windows, as OneDrive may have moved it.
#[cfg(windows)]
fn desktop() -> io::Result<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0 as _));
        text.map(PathBuf::from).map_err(io::Error::other)
    }
}

/// There is no desktop on Android.
#[cfg(target_os = "android")]
fn desktop() -> io::Result<PathBuf> {
    Ok(android::DOCUMENTS.into())
}

#[cfg(not(any(windows, target_os = "android")))]
fn desktop() -> io::Result<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Desktop")).ok_or_else(|| io::Error::other("no home folder"))
}

/// The local date as 2026-01-31, so names sort by it.
#[cfg(windows)]
fn today() -> io::Result<String> {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    Ok(format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay))
}

#[cfg(not(windows))]
fn today() -> io::Result<String> {
    let out = std::process::Command::new("date").arg("+%Y-%m-%d").output()?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backups_are_dated_and_never_replaced() {
        let ctx = egui::Context::default();
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        let dir = shot_dir().join(FOLDER);
        let _ = fs::remove_dir_all(&dir);
        let day = today().unwrap();
        assert!(day.len() == 10 && day.starts_with("20"), "{day}");
        let i = app.vault.create("Box/Mine", "one").unwrap();
        app.backup_note(i);
        app.vault.notes[i].text = "two".into();
        app.touch(i);
        app.backup_note(i);
        let read = |name: &str| fs::read_to_string(dir.join(format!("{day} {name}"))).unwrap();
        assert_eq!((read("Mine.md"), read("Mine 1.md")), ("one".into(), "two".into()));
        // The whole vault: text typed just now, hidden files and folders in folders.
        fs::create_dir_all(app.vault.root.join(".obsidian")).unwrap();
        fs::write(app.vault.root.join(".obsidian/app.json"), "{}").unwrap();
        app.backup_vault(&ctx);
        let said = app.backup.take().unwrap().recv().unwrap();
        assert!(said.starts_with("Backed up to"), "{said}");
        assert_eq!((read("Sample vault/Box/Mine.md"), read("Sample vault/.obsidian/app.json")), ("two".into(), "{}".into()));
        // A vault that has the backups in it doesn't copy them into themselves.
        copy_vault(&shot_dir(), &dir, "day");
        let copy = fs::read_dir(&dir).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("day")).unwrap().path();
        assert!(copy.join("Sample vault/Box/Mine.md").exists() && !copy.join(FOLDER).exists());
        // Without the vault there is no backup, and it says so.
        assert!(copy_vault(&shot_dir().join("gone"), &dir, "day").starts_with("The backup is not complete"));
        let _ = fs::remove_dir_all(shot_dir());
    }

    /// The ribbon's button opens a menu, and both of its lines make a backup.
    #[test]
    fn the_button_offers_both() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        let dir = shot_dir().join(FOLDER);
        let _ = fs::remove_dir_all(&dir);
        app.select(app.vault.find("Welcome"), false);
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(2200.0, 900.0)));
            let mut out = ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| app.draw(ui));
            out.textures_delta.clear();
            out.shapes
        };
        for choice in ["This note", "Whole vault"] {
            for label in ["Backup", choice] {
                frame(&mut app, vec![]);
                let at = frame(&mut app, vec![]).iter().find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => Some(t.visual_bounding_rect().center()),
                    _ => None,
                });
                let pos = at.unwrap_or_else(|| panic!("{label} is not on show"));
                frame(&mut app, vec![egui::Event::PointerMoved(pos)]);
                for pressed in [true, false] {
                    frame(&mut app, vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }]);
                }
            }
        }
        for _ in 0..500 {
            if app.backup.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            frame(&mut app, vec![]);
        }
        assert!(app.status.starts_with("Backed up to"), "{}", app.status);
        let day = today().unwrap();
        assert!(dir.join(format!("{day} Welcome.md")).is_file() && dir.join(format!("{day} Sample vault/Welcome.md")).is_file());
        let _ = fs::remove_dir_all(shot_dir());
    }
}

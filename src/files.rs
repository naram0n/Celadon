//! What the explorer's right-click menu does to notes and folders: icon, rename, move, show on disk, delete.

use crate::vault::moved;
use crate::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Rename,
    /// The name shown for the vault; its folder keeps its own.
    Vault,
    Icon,
    Color,
    Move,
    Reveal,
    Delete,
}

/// The open dialog of an action that needs an answer first.
pub struct Ask {
    act: Act,
    name: String,
    folder: bool,
    /// The new name, or what to search for.
    pub text: String,
    color: String,
    /// Not drawn yet: the text box still has to take the keyboard.
    fresh: bool,
}

/// Path in the vault. Unlike a bare name it tells a folder from the note beside it with the same name.
pub fn key(name: &str, folder: bool) -> String {
    if folder { name.into() } else { format!("{name}.md") }
}

impl App {
    /// Custom Sidebar Icons: the icon and color a folder or note was given.
    pub fn own_icon(&self, name: &str, folder: bool) -> Option<(&str, Color32)> {
        let (icon, color) = self.icon_map.get(&key(name, folder)).filter(|i| !i.0.is_empty() && self.on("custom-sidebar-icons"))?;
        Some((icon, color.unwrap_or(accent())))
    }

    /// Kept in this app's settings; the vault's own plugin settings are only read. An empty `icon` hides the one set there.
    fn set_icon(&mut self, key: &str, icon: &str, color: &str) {
        let path = self.vault.file(key).display().to_string();
        self.set.icons.retain(|i| i.0 != path);
        self.set.icons.push((path, icon.into(), color.into()));
        self.icon_map.insert(key.into(), (icon.into(), graphs::color(color)));
    }

    /// Put what is in a folder in the order it was given by hand. Folders not placed yet come first, notes last.
    pub fn arrange(&self, items: &mut [chrome::Entry]) {
        let place: HashMap<&str, usize> = self.set.order.iter().enumerate().map(|(k, o)| (o.as_str(), k)).collect();
        items.sort_by_cached_key(|e| match place.get(e.path.display().to_string().as_str()) {
            Some(&k) => (1, k),
            None => (if e.folder.is_some() { 0 } else { 2 }, 0),
        });
    }

    /// The color of a name in the explorer: its own, or the one for all folders or notes. `path` is the full one.
    pub fn text_color(&self, path: &str, folder: bool) -> Color32 {
        let own = self.set.colors.iter().find(|c| c.0 == path).and_then(|c| graphs::color(&c.1));
        own.or_else(|| graphs::color(if folder { &self.set.folder_color } else { &self.set.note_color })).unwrap_or(pal().text)
    }

    /// The menu's entries for a note or folder. Returns the one picked.
    pub fn item_menu(&self, ui: &mut egui::Ui, folder: bool, board: bool) -> Option<Act> {
        let red = Color32::from_rgb(230, 100, 100);
        let all = [(Act::Rename, "Rename…", true), (Act::Icon, "Change icon…", self.on("custom-sidebar-icons")), (Act::Color, "Change text color…", true), (Act::Move, "Move to folder…", !folder || board), (Act::Reveal, "Show in system explorer", !cfg!(target_os = "android")), (Act::Delete, "Delete", !folder || board)];
        let mut picked = None;
        for (act, label, _) in all.into_iter().filter(|a| a.2) {
            let label = RichText::new(label);
            if ui.button(if act == Act::Delete { label.color(red) } else { label }).clicked() {
                picked = Some(act);
            }
        }
        picked
    }

    pub fn act(&mut self, act: Act, name: String, folder: bool) {
        match act {
            Act::Reveal => {
                if let Err(e) = chrome::show_on_disk(&self.vault.file(&key(&name, folder))) {
                    self.status = format!("Couldn't show that: {e}");
                }
            }
            Act::Delete if self.set.is(F::Confirm) => self.confirm_delete = Some(name),
            Act::Delete => self.trash_note(&name),
            _ => {
                let text = if act == Act::Rename { chrome::title(&name).to_string() } else { String::new() };
                let path = self.vault.file(&key(&name, folder)).display().to_string();
                let color = match act {
                    Act::Color => self.set.colors.iter().find(|c| c.0 == path).map(|c| c.1.clone()),
                    _ => self.icon_map.get(&key(&name, folder)).and_then(|i| i.1).map(blocks::hex),
                };
                let color = color.unwrap_or_default();
                self.ask = Some(Ask { act, name, folder, text, color, fresh: true });
            }
        }
    }

    pub fn ask_vault_name(&mut self) {
        let name = self.vault_name();
        self.ask = Some(Ask { act: Act::Vault, text: name.clone(), name, folder: true, color: String::new(), fresh: true });
    }

    pub fn ask_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut ask) = self.ask.take() else { return };
        let p = pal();
        let mut done = false;
        let modal = egui::Modal::new(egui::Id::unique("ask")).show(ctx, |ui| {
            ui.set_width(fit(ctx, match ask.act {
                Act::Move => 560.0,
                Act::Color => 300.0,
                _ => 420.0,
            }));
            let (verb, hint) = match ask.act {
                Act::Rename => ("Rename", "New name"),
                Act::Vault => ("Rename", "Leave empty for the folder's name"),
                Act::Move => ("Move", "Type a folder..."),
                Act::Color => ("Text color of", ""),
                _ => ("Icon for", "Search icons..."),
            };
            ui.add(egui::Label::new(RichText::new(format!("{verb} \"{}\"", chrome::title(&ask.name))).font(bold(18.0))).truncate());
            ui.add_space(8.0);
            if ask.act == Act::Color {
                done = self.ask_color(ui, &mut ask);
                return;
            }
            let id = egui::Id::unique("ask-text");
            let r = ui.add(egui::TextEdit::singleline(&mut ask.text).id(id).hint_text(hint).desired_width(f32::INFINITY).font(FontId::proportional(16.0)));
            if std::mem::take(&mut ask.fresh) {
                note::set_cursor(ctx, id, 0, ask.text.chars().count());
            }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(8.0);
            if ask.act == Act::Vault {
                ui.label(RichText::new("Only changes the name shown in this app. The vault's folder stays as it is.").size(12.0).color(p.muted));
                ui.add_space(8.0);
            }
            done = match ask.act {
                Act::Rename | Act::Vault => self.ask_rename(ui, &ask, enter),
                Act::Move => self.ask_move(ui, &ask, enter),
                _ => self.ask_icon(ui, &mut ask, &p),
            };
        });
        if !done && !modal.should_close() {
            self.ask = Some(ask);
        }
    }

    fn ask_rename(&mut self, ui: &mut egui::Ui, ask: &Ask, enter: bool) -> bool {
        let (mut ok, mut cancel) = (enter, false);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            cancel = ui.add(egui::Button::new("Cancel").fill(pal().hover)).clicked();
            ok |= ui.add(egui::Button::new(RichText::new("Rename").color(Color32::WHITE)).fill(accent())).clicked();
        });
        let new = ask.text.trim();
        if ok && ask.act == Act::Vault {
            let path = self.vault.root.display().to_string();
            self.set.names.retain(|n| n.0 != path);
            // (The settings file puts "|" and "~" between names.)
            let new = new.replace(['|', '~'], "");
            if !new.trim().is_empty() {
                self.set.names.push((path, new.trim().into()));
            }
            self.save_settings();
            return true;
        }
        if ok && !new.is_empty() {
            let parent = chrome::parent(&ask.name);
            let new = if ask.folder && vault::is_board(&ask.name) { format!("{}{}", new.trim_end_matches(['.', ' ']), vault::BOARD) } else { new.to_string() };
            let new = if parent.is_empty() { new } else { format!("{parent}/{new}") };
            self.relocate(&ask.name, &new, ask.folder);
            return true;
        }
        cancel
    }

    fn ask_move(&mut self, ui: &mut egui::Ui, ask: &Ask, enter: bool) -> bool {
        let q = ask.text.trim().to_lowercase();
        let from = chrome::parent(&ask.name);
        let to: Vec<&str> = [""].into_iter().chain(self.vault.folders.iter().map(String::as_str)).filter(|f| *f != from && !vault::is_board(f) && f.to_lowercase().contains(&q)).collect();
        let mut pick = to.first().copied().filter(|_| enter);
        if to.is_empty() {
            ui.label(RichText::new("No other folder matches.").color(pal().faint));
        }
        // As tall however many folders match, so the dialog doesn't jump while typing.
        let height = (ui.ctx().content_rect().height() * 0.6).min(560.0);
        egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).auto_shrink([false, false]).show_rows(ui, 24.0, to.len(), |ui, rows| {
            for &f in &to[rows] {
                let label = if f.is_empty() { "/  (top of the vault)" } else { f };
                if ui.add(egui::Button::new(label).frame_when_inactive(false).truncate().min_size(Vec2::new(ui.available_width(), 24.0))).clicked() {
                    pick = Some(f);
                }
            }
        });
        let Some(f) = pick else { return false };
        let title = chrome::file_name(&ask.name);
        let new = if f.is_empty() { title.to_string() } else { format!("{f}/{title}") };
        self.relocate(&ask.name, &new, ask.folder);
        true
    }

    fn ask_color(&mut self, ui: &mut egui::Ui, ask: &mut Ask) -> bool {
        let default = self.text_color("", ask.folder);
        let mut c = graphs::color(&ask.color).unwrap_or(default);
        egui::Frame::new().fill(pal().bg).corner_radius(6.0).inner_margin(8.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(chrome::file_name(&ask.name)).size(13.0).color(c)).truncate());
        });
        ui.add_space(8.0);
        ui.spacing_mut().slider_width = 284.0;
        if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::Opaque) {
            ask.color = blocks::hex(c);
        }
        ui.add_space(8.0);
        let (mut save, mut cancel) = (false, false);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            cancel = ui.add(egui::Button::new("Cancel").fill(pal().hover)).clicked();
            save = ui.add(egui::Button::new(RichText::new("Save").color(Color32::WHITE)).fill(accent())).clicked();
            if !ask.color.is_empty() && ui.button("Use default").clicked() {
                ask.color.clear();
                save = true;
            }
        });
        if save {
            let path = self.vault.file(&key(&ask.name, ask.folder)).display().to_string();
            self.set.colors.retain(|c| c.0 != path);
            if !ask.color.is_empty() {
                self.set.colors.push((path, ask.color.clone()));
            }
            self.save_settings();
        }
        save || cancel
    }

    fn ask_icon(&mut self, ui: &mut egui::Ui, ask: &mut Ask, p: &Pal) -> bool {
        const COLUMNS: usize = 12;
        let key = key(&ask.name, ask.folder);
        let now = self.icon_map.get(&key).map(|i| i.0.clone()).unwrap_or_default();
        let mut pick: Option<String> = None;
        let mut cancel = false;
        ui.horizontal(|ui| {
            ui.label("Color");
            blocks::color_field(ui, &mut ask.color, accent());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                cancel = ui.button("Cancel").clicked();
                if !now.is_empty() {
                    if ui.button("Remove icon").clicked() {
                        pick = Some(String::new());
                    }
                    if ui.button("Save color").clicked() {
                        pick = Some(now.clone());
                    }
                }
            });
        });
        ui.add_space(4.0);
        let q = ask.text.trim().to_lowercase().replace(' ', "-");
        let found: Vec<&str> = icons::library().iter().map(|i| i.0.as_str()).filter(|n| n.contains(&q)).collect();
        let color = graphs::color(&ask.color).unwrap_or(accent());
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        // Only the rows on screen are drawn, however many icons there are.
        egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, false]).show_rows(ui, 33.0, found.len().div_ceil(COLUMNS), |ui, rows| {
            for row in rows {
                ui.horizontal(|ui| {
                    for name in found.iter().skip(row * COLUMNS).take(COLUMNS) {
                        if icons::button(ui, name, name, 33.0, color, p.hover, *name == now).clicked() {
                            pick = Some(name.to_string());
                        }
                    }
                });
            }
        });
        if let Some(icon) = pick {
            self.set_icon(&key, &icon, &ask.color);
            self.save_settings();
            return true;
        }
        cancel
    }

    /// Rename or move a note or folder, and everything that knows it by its name: tabs, history, bookmarks, icons, widths, links.
    pub fn relocate(&mut self, old: &str, new: &str, folder: bool) {
        if vault::clean_part(chrome::file_name(new)).is_empty() {
            self.status = "A name needs at least one letter or number".into();
            return;
        }
        let new = vault::clean_name(new);
        let new = if folder { new.trim_end_matches(['.', ' ']).to_string() } else { new };
        if new == old {
            return;
        }
        if folder && vault::is_board(&new) != vault::is_board(old) {
            self.status = format!("Only an image board can have a name that ends in {}", vault::BOARD);
            return;
        }
        self.tend_boards(true);
        self.flush();
        let note = self.vault.notes.iter().position(|n| n.name == old);
        let mut edits = Vec::new();
        if self.set.is(F::Relink) {
            (0..self.vault.notes.len()).for_each(|k| self.vault.refresh(k));
            edits = match note {
                _ if folder => self.vault.folder_link_edits(old, &new),
                Some(i) => self.vault.link_edits(i, &new),
                None => Vec::new(),
            };
        }
        let done = match note {
            _ if folder => self.vault.rename_folder(old, &new),
            Some(i) => self.vault.rename(i, &new).map(|_| ()),
            None => return,
        };
        if let Err(e) = done {
            self.status = format!("Couldn't rename: {e}");
            return;
        }
        // A note's name never has another note inside it, but the folder beside it may have the same name.
        let note_name = |n: &str| moved(n, old, &new).filter(|_| (n == old) != folder);
        let (from, to) = (self.vault.file(&key(old, folder)), self.vault.file(&key(&new, folder)));
        if chrome::parent(old) != chrome::parent(&new) {
            // Its place among the others was for the folder it left.
            let left = from.display().to_string();
            self.set.order.retain(|o| *o != left);
        }
        for b in self.set.bookmarks.iter_mut().chain(self.set.order.iter_mut()).chain(self.set.colors.iter_mut().map(|c| &mut c.0)).chain(self.set.widths.iter_mut().map(|w| &mut w.0)) {
            if let Ok(rest) = std::path::Path::new(b.as_str()).strip_prefix(&from) {
                *b = if rest.as_os_str().is_empty() { to.clone() } else { to.join(rest) }.display().to_string();
            }
        }
        // Widths and icons that came from the vault's plugins are listed there under the old name, so they become our own.
        for (n, w) in &self.vault_widths {
            let Some(new) = note_name(n).map(|n| self.vault.file(&key(&n, false)).display().to_string()) else { continue };
            if !self.set.widths.iter().any(|x| x.0 == new) {
                self.set.widths.push((new, *w));
            }
        }
        let (old_key, new_key) = (key(old, folder), key(&new, folder));
        let icons: Vec<(String, String)> = self.icon_map.keys().filter_map(|k| Some((k.clone(), moved(k, &old_key, &new_key)?))).collect();
        self.set.icons.retain(|i| !std::path::Path::new(&i.0).starts_with(&from));
        for (k, new) in icons {
            if let Some((icon, color)) = self.icon_map.remove(&k) {
                self.set_icon(&new, &icon, &color.map(blocks::hex).unwrap_or_default());
            }
        }
        self.save_settings();
        for t in self.tabs.iter_mut() {
            match t {
                Tab::Note(n) => *n = note_name(n).unwrap_or(std::mem::take(n)),
                Tab::Board(n) if folder => *n = moved(n, old, &new).unwrap_or(std::mem::take(n)),
                _ => {}
            }
        }
        for h in self.history.iter_mut() {
            let to = if folder && vault::is_board(h) { moved(h, old, &new) } else { note_name(h) };
            *h = to.unwrap_or(std::mem::take(h));
        }
        for (name, mut s) in std::mem::take(&mut self.boards) {
            let name = moved(&name, old, &new).filter(|_| folder).unwrap_or(name);
            s.dir = self.vault.file(&name);
            self.boards.insert(name, s);
        }
        if folder {
            for l in self.back.iter_mut().chain(self.fwd.iter_mut()).chain([&mut self.loc]) {
                if let Loc::Folder(f) = l {
                    *f = moved(f, old, &new).unwrap_or(std::mem::take(f));
                }
            }
            pictures::open_vault(&self.vault.root, self.vault.files.iter().cloned());
        }
        self.live = None;
        self.slash = None;
        let what = if chrome::parent(old) == chrome::parent(&new) { "Renamed" } else { "Moved" };
        self.status = if edits.is_empty() { what.into() } else { format!("{what}; updated links in {}", plural(edits.len(), "note")) };
        for (name, text) in edits {
            let name = note_name(&name).unwrap_or(name);
            let Some(k) = self.vault.notes.iter().position(|n| n.name == name) else { continue };
            self.vault.notes[k].text = text;
            if self.tabs.get(self.active) == Some(&Tab::Note(name.clone())) {
                // The steps to undo have the old links.
                self.undo.clear();
                self.relinked += 1;
            }
            if let Err(e) = self.vault.save(k) {
                self.status = format!("{what}, but couldn't update the links in {name}: {e}");
                self.touch(k);
            }
        }
        self.sync_current();
        self.rename = self.current.map(|i| self.vault.notes[i].title().to_string()).unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>) {
        let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 860.0)));
        ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| app.draw(ui)).textures_delta.clear();
    }

    fn press(ctx: &egui::Context, app: &mut App, pos: Pos2, button: egui::PointerButton) {
        frame(ctx, app, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(ctx, app, vec![egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE }]);
        }
        frame(ctx, app, vec![]);
    }

    #[test]
    fn moving_and_renaming_keeps_everything_attached() {
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        app.set.flip(F::Relink);
        // A folder and a note with the same name are two things.
        app.vault.create("Box/In", "x").unwrap();
        app.vault.create("Box/Sub/Deep", "x").unwrap();
        app.vault.create("Box", "x").unwrap();
        app.vault.create("Links", "[[Box/In|a]] [[In]] [[Box]] ![[box/pic.png]]").unwrap();
        app.set_icon("Box", "anchor", "#ff0000");
        app.set_icon("Box/In.md", "star", "");
        app.vault_widths.insert("Box/In".into(), 67.0);
        let i = app.vault.find("Box/In").unwrap();
        app.select(Some(i), false);
        app.bookmark(i);
        app.loc = Loc::Folder("Box/Sub".into());
        assert!(app.own_icon("Box", false).is_none());

        // Text that isn't saved yet goes along.
        app.vault.notes[i].text = "typed".into();
        app.touch(i);
        app.relocate("Box", "Crate", true);
        assert_eq!(app.status, "Renamed; updated links in 1 note");
        let i = app.current.unwrap();
        assert_eq!((app.vault.notes[i].name.as_str(), app.rename.as_str()), ("Crate/In", "In"));
        assert_eq!(std::fs::read_to_string(app.vault.root.join("Crate/In.md")).unwrap(), "typed");
        assert!(!app.vault.root.join("Box").exists() && app.vault.root.join("Box.md").exists() && app.vault.find("Box").is_some());
        assert_eq!(app.vault.notes[app.vault.find("Links").unwrap()].text, "[[Crate/In|a]] [[In]] [[Box]] ![[Crate/pic.png]]");
        assert!(app.loc == Loc::Folder("Crate/Sub".into()) && app.history.contains(&"Crate/In".to_string()));
        assert_eq!(app.own_icon("Crate", true), Some(("anchor", Color32::from_rgb(255, 0, 0))));
        assert_eq!(app.own_icon("Crate/In", false).unwrap().0, "star");
        assert_eq!((app.bookmarks(), app.note_width()), (vec![i], 67.0));

        // Moving one note; a name that is taken changes nothing.
        app.relocate("Crate/In", "Projects/In", false);
        let i = app.current.unwrap();
        assert_eq!((app.vault.notes[i].name.as_str(), app.status.as_str()), ("Projects/In", "Moved; updated links in 1 note"));
        assert_eq!((app.bookmarks(), app.own_icon("Projects/In", false).unwrap().0), (vec![i], "star"));
        app.vault.create("Crate/In", "other").unwrap();
        app.relocate("Projects/In", "Crate/In", false);
        app.relocate("Crate", "Projects", true);
        assert!(app.status.starts_with("Couldn't rename"));
        assert!(app.vault.root.join("Projects/In.md").exists() && app.vault.root.join("Crate/In.md").exists());
        // Only upper and lower case.
        app.relocate("Crate", "CRATE", true);
        assert!(app.vault.folders.contains(&"CRATE/Sub".to_string()) && !app.vault.folders.contains(&"Crate".to_string()));

        // The same after opening the vault again, bookmarks and icons too.
        let root = app.vault.root.clone();
        let names = |a: &App| a.vault.notes.iter().map(|n| n.name.clone()).collect::<Vec<_>>();
        let (before, folders) = (names(&app), app.vault.folders.clone());
        app.open_vault(root);
        assert_eq!((names(&app), app.vault.folders.clone()), (before, folders));
        assert_eq!((app.bookmarks().len(), app.own_icon("Projects/In", false).unwrap().0, app.own_icon("CRATE", true).unwrap().0), (1, "star", "anchor"));

        // Deleting another note leaves the open one open.
        let (a, b) = (app.vault.find("Links"), app.vault.find("Projects/In"));
        app.select(a, false);
        app.select(b, true);
        app.trash_note("Links");
        assert_eq!(app.vault.notes[app.current.unwrap()].name, "Projects/In");
        app.trash_note("Projects/In");
        assert!(app.bookmarks().is_empty() && app.own_icon("Projects/In", false).is_none());
    }

    /// Ctrl+Z doesn't bring back links to a name that is gone.
    #[test]
    fn undo_keeps_renamed_links() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        for editing in [false, true] {
            let mut app = App::new(Some(PathBuf::from("unused.png")));
            app.set.flip(F::Relink);
            app.vault.create("Aim", "x").unwrap();
            let i = app.vault.create("Src", "[[Aim]]\n\nend").unwrap();
            app.select(Some(i), false);
            app.editing = editing;
            app.focus_note = true;
            for _ in 0..3 {
                frame(&ctx, &mut app, vec![]);
            }
            frame(&ctx, &mut app, vec![egui::Event::Text("ing".into())]);
            assert!(app.vault.notes[app.current.unwrap()].text.ends_with("ending"));
            app.relocate("Aim", "Goal", false);
            app.focus_note = true;
            for _ in 0..3 {
                frame(&ctx, &mut app, vec![]);
            }
            for _ in 0..3 {
                frame(&ctx, &mut app, vec![egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }]);
            }
            let text = &app.vault.notes[app.current.unwrap()].text;
            assert!(text.contains("[[Goal]]") && !text.contains("[[Aim]]"), "editing {editing}: {text}");
        }
    }

    #[test]
    fn the_menu_and_its_dialogs() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        frame(&ctx, &mut app, vec![]);
        let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        // Right-click down the explorer until a menu opens a dialog for a folder, then for a note.
        for folder in [true, false] {
            let hit = (12..60).any(|k| {
                let at = Pos2::new(150.0, k as f32 * 10.0);
                press(&ctx, &mut app, at, egui::PointerButton::Secondary);
                if egui::Popup::is_any_open(&ctx) {
                    // A note's menu starts with "Open in new tab" and "Bookmark".
                    press(&ctx, &mut app, at + Vec2::new(20.0, if folder { 16.0 } else { 72.0 }), egui::PointerButton::Primary);
                }
                egui::Popup::close_all(&ctx);
                app.tabs.truncate(1);
                app.sync_current();
                app.ask.take().is_some_and(|a| a.folder == folder)
            });
            assert!(hit, "no menu for a {}", if folder { "folder" } else { "note" });
        }
        // A search result can be bookmarked, too: the second line of its menu.
        app.search = "tomatoes".into();
        frame(&ctx, &mut app, vec![]);
        let hit = (12..30).any(|k| {
            let at = Pos2::new(150.0, k as f32 * 10.0);
            press(&ctx, &mut app, at, egui::PointerButton::Secondary);
            if egui::Popup::is_any_open(&ctx) {
                press(&ctx, &mut app, at + Vec2::new(20.0, 44.0), egui::PointerButton::Primary);
            }
            egui::Popup::close_all(&ctx);
            !app.bookmarks().is_empty()
        });
        assert!(hit && app.bookmarks() == vec![app.hits[0].0]);
        app.search.clear();
        app.ask = None;
        // Rename: the old name is selected, so typing replaces it; Enter does it.
        app.act(Act::Rename, "Ideas".into(), false);
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![egui::Event::Text("Thoughts".into())]);
        frame(&ctx, &mut app, vec![key(egui::Key::Enter)]);
        assert!(app.ask.is_none() && app.vault.find("Thoughts").is_some() && app.vault.find("Ideas").is_none());
        // Move: type a part of the folder's name, Enter.
        app.act(Act::Move, "Thoughts".into(), false);
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![egui::Event::Text("proj".into())]);
        frame(&ctx, &mut app, vec![key(egui::Key::Enter)]);
        assert!(app.ask.is_none() && app.vault.notes.iter().any(|n| n.name == "Projects/Thoughts"));
        // Icon: a click on one of those found sets it. Escape closes without a change.
        app.act(Act::Icon, "Projects".into(), true);
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![egui::Event::Text("anchor".into())]);
        frame(&ctx, &mut app, vec![]);
        let below = ctx.read_response(egui::Id::unique("ask-text")).unwrap().rect.left_bottom();
        for dy in [40.0, 55.0, 70.0] {
            if app.ask.is_some() {
                press(&ctx, &mut app, below + Vec2::new(10.0, dy), egui::PointerButton::Primary);
            }
        }
        assert_eq!(app.own_icon("Projects", true).map(|i| i.0), Some("anchor"));
        app.act(Act::Icon, "Projects".into(), true);
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![key(egui::Key::Escape)]);
        frame(&ctx, &mut app, vec![]);
        assert!(app.ask.is_none() && app.own_icon("Projects", true).is_some());
        // Text color: the dialog draws and changes nothing by itself.
        app.act(Act::Color, "Projects".into(), true);
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![]);
        }
        assert!(app.ask.take().is_some() && app.set.colors.is_empty());
        // Delete asks about the note that was clicked, not the open one.
        app.act(Act::Delete, "Projects/Thoughts".into(), false);
        assert_eq!(app.confirm_delete.as_deref(), Some("Projects/Thoughts"));
    }

    #[test]
    fn arranging_by_hand() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        for n in ["Box/a", "Box/b", "Box/c", "Box/One/x", "Box/Two/x"] {
            app.vault.create(n, "x").unwrap();
        }
        app.loc = Loc::Folder("Box".into());
        let titles = |a: &App, f: &str| a.entries(f).into_iter().map(|e| e.title).collect::<Vec<_>>().join(" ");
        frame(&ctx, &mut app, vec![]);
        // Drag from every height in the explorer until something moved; only while arranging.
        let drag = |app: &mut App, from: f32, by: f32| {
            let at = |y| Pos2::new(150.0, y);
            let button = |y, pressed| egui::Event::PointerButton { pos: at(y), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            frame(&ctx, app, vec![egui::Event::PointerMoved(at(from))]);
            frame(&ctx, app, vec![button(from, true)]);
            for k in 1..=4 {
                frame(&ctx, app, vec![egui::Event::PointerMoved(at(from + by * k as f32 / 4.0))]);
            }
            frame(&ctx, app, vec![button(from + by, false)]);
            frame(&ctx, app, vec![]);
        };
        (10..50).for_each(|k| drag(&mut app, k as f32 * 10.0, 40.0));
        assert!(app.set.order.is_empty() && app.live.is_none());
        app.arranging = true;
        app.loc = Loc::Folder("Box".into());
        frame(&ctx, &mut app, vec![]);
        // An order of notes alone, as older versions made, leaves the folders on top.
        app.set.order = ["b", "a"].map(|n| app.vault.file(&format!("Box/{n}.md")).display().to_string()).into();
        assert_eq!(titles(&app, "Box"), "One Two b a c");
        app.set.order.clear();
        // The first folder goes down between the notes.
        let y = (10..50).map(|k| k as f32 * 10.0).find(|&y| {
            drag(&mut app, y, 95.0); // past the middle of the third row, wherever in its first 10 pixels a row is grabbed
            !app.set.order.is_empty()
        });
        assert!(y.is_some());
        assert_eq!(titles(&app, "Box"), "Two a One b c");
        assert!(app.loc == Loc::Folder("Box".into()), "a drag also opened something");
        app.arranging = false;
        frame(&ctx, &mut app, vec![]);
        // A new note comes last and a new folder first, a renamed one keeps its place, one moved in doesn't jump the queue.
        app.vault.create("Box/B2", "x").unwrap();
        app.vault.create_folder("Box", "New").unwrap();
        app.relocate("Box/b", "Box/z", false);
        assert_eq!(titles(&app, "Box"), "New Two a One z c B2");
        app.relocate("Box/a", "a", false);
        app.relocate("a", "Box/a", false);
        assert_eq!(titles(&app, "Box"), "New Two One z c a B2");
        // Order and colors go along with the folder, and a deleted note leaves them.
        app.set.colors = vec![(app.vault.file("Box/c.md").display().to_string(), "#ff0000".into()), (app.vault.file("Box/z.md").display().to_string(), "#00ff00".into())];
        app.set.note_color = "#0000ff".into();
        app.relocate("Box", "Crate", true);
        app.trash_note("Crate/c");
        assert_eq!(titles(&app, "Crate"), "New Two One z a B2");
        let color = |f: &str, folder| app.text_color(&app.vault.file(f).display().to_string(), folder);
        assert_eq!((color("Crate/z.md", false), color("Crate/a.md", false), color("Crate/One", true)), (Color32::from_rgb(0, 255, 0), Color32::from_rgb(0, 0, 255), pal().text));
        assert_eq!((app.set.order.len(), app.set.colors.len()), (3, 1));
    }

    #[test]
    fn long_lists_scroll_and_dialogs_have_room() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        for k in 0..60 {
            app.vault.create(&format!("Folder {k:02}/Match {k:02}"), "x").unwrap();
        }
        app.new_tab();
        app.home_query = "match".into();
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![]);
        }
        // Enter opens the first; the list itself can be clicked anywhere along a row.
        frame(&ctx, &mut app, vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
        assert_eq!(app.vault.notes[app.current.unwrap()].title(), "Match 00");
        app.act(Act::Move, "Ideas".into(), false);
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![]);
        }
        let dialog = ctx.memory(|m| m.area_rect(egui::Id::unique("ask"))).unwrap();
        assert!(dialog.height() > 500.0, "{dialog}");
    }

    #[test]
    fn empty_space_unselects() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        let i = app.vault.create("Short", "one\n\ntwo words here").unwrap();
        app.select(Some(i), false);
        frame(&ctx, &mut app, vec![]);
        let title = ctx.read_response(egui::Id::unique("title")).unwrap().rect;
        for editing in [false, true] {
            app.editing = editing;
            app.live = None;
            // Beside the text, left and right, and between the title and the text.
            for at in [Pos2::new(title.left() - 60.0, title.bottom() + 60.0), Pos2::new(title.right() + 60.0, title.bottom() + 60.0), Pos2::new(title.center().x, title.bottom() + 8.0)] {
                app.focus_note = true;
                frame(&ctx, &mut app, vec![]);
                let eid = app.editor_id(i);
                note::set_cursor(&ctx, eid, 0, 9);
                frame(&ctx, &mut app, vec![]);
                assert_eq!(note::selection(&ctx, eid), Some((0, 9)));
                press(&ctx, &mut app, at, egui::PointerButton::Primary);
                if editing {
                    assert_eq!(note::selection(&ctx, eid), Some((9, 9)), "{at}");
                } else {
                    assert!(app.live.is_none(), "{at}");
                }
            }
        }
        // Under the text it also puts the cursor at the end, as before.
        app.editing = false;
        app.focus_note = true;
        frame(&ctx, &mut app, vec![]);
        note::set_cursor(&ctx, app.editor_id(i), 0, 9);
        press(&ctx, &mut app, Pos2::new(title.center().x, 700.0), egui::PointerButton::Primary);
        assert_eq!(note::selection(&ctx, app.editor_id(i)), Some((14, 14)));
        assert_eq!(app.vault.notes[i].text, "one\n\ntwo words here");
    }

    /// The vault's name is changed in a popup, for this app only, and the row at the bottom opens the settings.
    #[test]
    fn the_vault_gets_a_name() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        assert_eq!(app.status, "");
        let (root, folder) = (app.vault.root.clone(), app.vault_name());
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0)));
            ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| app.draw(ui)).textures_delta.clear();
        };
        let click = |app: &mut App, pos: Pos2| {
            frame(app, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(app, vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
            }
            frame(app, vec![]);
        };
        let enter = || egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        frame(&mut app, vec![]);
        for (typed, shown) in [("My | vault", "My  vault"), ("", folder.as_str())] {
            click(&mut app, Pos2::new(24.0, 18.0));
            app.ask.as_mut().expect("the name opens the popup").text = typed.into();
            frame(&mut app, vec![enter()]);
            assert!(app.ask.is_none());
            assert_eq!((app.vault_name().as_str(), &app.vault.root), (shown, &root));
        }
        click(&mut app, Pos2::new(60.0, 680.0));
        assert!(app.settings.is_some());
    }
}

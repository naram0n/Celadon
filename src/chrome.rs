//! Everything around the note: the top row, ribbon, file tree (Mobile Explorer and Files), view header and Editing Toolbar.
//! Sizes and colors were measured on a picture of the original (see MECHANICS.md).

use crate::*;

/// Size of the original's ribbon and toolbar icon buttons.
const BTN: f32 = 30.0;

/// A note or other file as the explorer lists it.
struct Entry {
    title: String,
    folder: String,
    ext: Option<String>,
    modified: SystemTime,
    note: Option<usize>,
    path: PathBuf,
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map(|x| x.0).unwrap_or("")
}

/// Open a picture, PDF or other non-note file with the program the computer uses for it.
fn open_outside(path: &std::path::Path) -> std::io::Result<()> {
    let opener = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(opener).arg(path).spawn().map(|_| ())
}

impl App {
    /// The top row: sidebar button, the sidebar's two tabs, then the note tabs.
    pub fn top_row(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let left = ui.max_rect().left();
            ui.add_space(8.0);
            if !self.hidden(H_TOGGLE) && icons::button(ui, "sidebar", if self.left_open { "Collapse sidebar" } else { "Expand sidebar" }, 28.0, p.muted, p.hover, false).clicked() {
                self.left_open = !self.left_open;
            }
            if self.left_open {
                ui.add_space(left + 52.0 - ui.cursor().left());
                for (side, icon, label) in [(Side::Explorer, "folder-open", "Explorer"), (Side::Files, "folder", "Files")] {
                    let on = self.side == side;
                    if (side == Side::Files || self.on("mobile-explorer")) && icons::button(ui, icon, label, 28.0, if on { p.text } else { p.muted }, p.hover, on).clicked() {
                        self.side = side;
                    }
                }
                ui.add_space((left + 44.0 + self.side_w - ui.cursor().left()).max(4.0));
            }
            if !self.hidden(H_TABS) {
                self.tab_bar(ui);
            }
        });
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let mut activate = None;
        let mut close = None;
        ui.add_space(6.0);
        let w = 200.0_f32.min((ui.available_width() - 40.0) / self.tabs.len() as f32).max(60.0);
        for (k, t) in self.tabs.iter().enumerate() {
            let title = match t {
                Tab::Home => "Home",
                Tab::Note(n) => file_name(n),
            };
            let on = k == self.active;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 40.0), egui::Sense::click());
            let rect = Rect::from_min_max(rect.min + Vec2::new(0.0, 6.0), rect.max);
            let fill = if on { p.bg } else if resp.hovered() { p.hover } else { Color32::TRANSPARENT };
            ui.painter().rect_filled(rect, egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, fill);
            ui.painter().with_clip_rect(Rect::from_min_max(rect.min, rect.max - Vec2::new(26.0, 0.0))).text(rect.left_center() + Vec2::new(10.0, 0.0), egui::Align2::LEFT_CENTER, title, FontId::proportional(13.0), if on { p.text } else { p.muted });
            let x = Rect::from_center_size(rect.right_center() - Vec2::new(16.0, 0.0), Vec2::splat(20.0));
            let xr = ui.interact(x, egui::Id::unique(("tab-close", k)), egui::Sense::click());
            if on || resp.hovered() || xr.hovered() {
                if xr.hovered() {
                    ui.painter().rect_filled(x, 3.0, p.hover);
                }
                icons::paint(ui.painter(), x.shrink(2.0), "x", p.text);
            }
            if xr.clicked() || resp.middle_clicked() {
                close = Some(k);
            } else if resp.clicked() {
                activate = Some(k);
            }
        }
        let plus = icons::button(ui, "plus", "New tab", 28.0, p.muted, p.hover, false).clicked();
        if let Some(k) = close {
            self.close_tab(k);
        } else if plus {
            self.new_tab();
        } else if let Some(k) = activate {
            self.activate(k);
        }
    }

    pub fn ribbon(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let mut run = None;
        ui.add_space(4.0);
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for (cmd, plugin) in RIBBON {
                if !self.on(plugin) || self.set.ribbon_hidden.iter().any(|h| h == cmd) {
                    continue;
                }
                let (icon, label) = match cmd {
                    "app:theme" => (if self.set.light { "moon" } else { "sun" }, if self.set.light { "Toggle to dark mode" } else { "Toggle to light mode" }),
                    "app:palette" => ("terminal", "Open command palette"),
                    "app:random" => ("dice", "Open improved random note"),
                    "app:readable" => ("ruler", "Toggle readable line length"),
                    "app:template" => ("files", "Insert template"),
                    _ => ("layout", "Manage workspace layouts"),
                };
                if icons::button(ui, icon, label, BTN, p.muted, p.hover, false).clicked() {
                    run = Some(cmd);
                }
            }
        });
        if let Some(c) = run {
            let ctx = ui.ctx().clone();
            self.run(&ctx, c);
        }
    }

    pub fn sidebar(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        if !self.on("mobile-explorer") {
            self.side = Side::Files;
        }
        if !self.hidden(H_VAULT) {
            egui::Panel::bottom("vault").exact_size(42.0).frame(egui::Frame::new().fill(p.panel).inner_margin(egui::Margin::symmetric(16, 0))).show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                    icons::paint(ui.painter(), r, "chevrons-up-down", p.muted);
                    if tip(ui.add(egui::Button::new(RichText::new(self.vault_name()).font(bold(14.0)).color(p.text)).frame(false)), "Switch vault").clicked() {
                        self.settings = Some(SettingsTab::General);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if icons::button(ui, "settings", "Settings", 28.0, p.muted, p.hover, false).clicked() {
                            self.settings = Some(SettingsTab::General);
                        }
                        if icons::button(ui, "help", "Help: what each plugin does here", 28.0, p.muted, p.hover, false).clicked() {
                            self.settings = Some(SettingsTab::Plugins);
                        }
                    });
                });
            });
        }
        let mut open: Option<(usize, bool)> = None;
        match self.side {
            Side::Explorer => self.explorer(ui, &mut open),
            Side::Files => self.files(ui, &mut open),
        }
        if let Some((i, new_tab)) = open {
            self.select(Some(i), new_tab);
        }
    }

    fn vault_name(&self) -> String {
        self.vault.root.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| "Vault".into())
    }

    fn loc_name(&self, folder: &str) -> String {
        if folder.is_empty() { self.vault_name() } else { file_name(folder).to_string() }
    }

    /// Search box at the top of both file trees.
    fn search_box(&mut self, ui: &mut egui::Ui, fill: Color32) {
        let p = pal();
        egui::Frame::new().fill(fill).corner_radius(6.0).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(15.0), egui::Sense::hover());
                icons::paint(ui.painter(), r, "search", p.faint);
                let clear = if self.search.is_empty() { 0.0 } else { 24.0 };
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search notes...").frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(ui.available_width() - clear));
                if clear > 0.0 && icons::button(ui, "x", "Clear search", 16.0, p.muted, p.hover, false).clicked() {
                    self.search.clear();
                }
            });
        });
    }

    /// Keep `self.hits` (note, first matching line) up to date with the search box.
    fn update_hits(&mut self, q: &str) {
        let key = Some((q.to_string(), self.vault.rev));
        if self.hits_for != key {
            let line = |n: &vault::Note| n.text.lines().find(|l| l.to_lowercase().contains(q)).map(|l| truncate(l.trim(), 60));
            self.hits = self.vault.notes.iter().enumerate().filter_map(|(i, n)| line(n).or_else(|| n.name.to_lowercase().contains(q).then(String::new)).map(|l| (i, l))).collect();
            self.hits_for = key;
        }
    }

    fn subfolders(&self, f: &str) -> Vec<String> {
        self.vault.folders.iter().filter(|x| parent(x) == f).cloned().collect()
    }

    fn notes_in(&self, f: &str) -> Vec<usize> {
        (0..self.vault.notes.len()).filter(|&i| self.vault.notes[i].folder() == f).collect()
    }

    /// Notes and other files in one folder by name, or the whole vault newest first.
    fn entries(&self, folder: Option<&str>) -> Vec<Entry> {
        let want = |f: &str| folder.is_none_or(|x| x == f);
        let notes = self.vault.notes.iter().enumerate().filter(|(_, n)| want(n.folder())).map(|(i, n)| Entry { title: n.title().into(), folder: n.folder().into(), ext: None, modified: n.modified, note: Some(i), path: n.path.clone() });
        let files = self.vault.files.iter().filter(|(n, _)| want(parent(n))).map(|(n, t)| {
            let (stem, ext) = file_name(n).rsplit_once('.').unwrap_or((file_name(n), ""));
            Entry { title: stem.into(), folder: parent(n).into(), ext: (!ext.is_empty()).then(|| ext.to_uppercase()), modified: *t, note: None, path: self.vault.root.join(n) }
        });
        let mut out: Vec<Entry> = notes.chain(files).collect();
        match folder {
            Some(_) => out.sort_by_key(|e| e.title.to_lowercase()),
            None => out.sort_by_key(|e| std::cmp::Reverse(e.modified)),
        }
        out
    }

    /// Mobile Explorer: one folder at a time with a back link, cards for folders and notes, Recents, and a search box.
    fn explorer(&mut self, ui: &mut egui::Ui, open: &mut Option<(usize, bool)>) {
        let p = pal();
        let ctrl = ui.input(|i| i.modifiers.command);
        if matches!(&self.loc, Loc::Folder(f) if !f.is_empty() && !self.vault.folders.contains(f)) {
            self.loc = Loc::Folder(String::new());
        }
        let here = match &self.loc {
            Loc::Folder(f) => Some(f.clone()),
            Loc::Recents => None,
        };
        let top = here.as_deref() == Some("");
        let folders = here.as_deref().map(|f| self.subfolders(f)).unwrap_or_default();
        let entries = self.entries(here.as_deref());
        egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 6 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if !top {
                let par = here.as_deref().map(parent).unwrap_or("").to_string();
                let r = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                    icons::paint(ui.painter(), rect, "chevron-left", ACCENT);
                    ui.add(egui::Label::new(RichText::new(self.loc_name(&par)).size(13.0).color(ACCENT)).selectable(false));
                });
                if ui.interact(r.response.rect, egui::Id::unique("explorer-back"), egui::Sense::click()).clicked() {
                    self.set_loc(Loc::Folder(par));
                }
            }
            ui.horizontal(|ui| {
                let title = here.as_deref().map(|f| self.loc_name(f)).unwrap_or_else(|| "Recents".into());
                let buttons = if self.hidden(H_EXPLORER) { 0.0 } else { 90.0 };
                ui.scope(|ui| {
                    ui.set_max_width(ui.available_width() - buttons);
                    ui.add(egui::Label::new(RichText::new(title).font(bold(14.0)).color(p.text)).truncate());
                });
                if buttons == 0.0 {
                    return;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if icons::button(ui, "square-pen", "New note", 24.0, ACCENT, p.hover, false).clicked() {
                        self.new_note();
                    }
                    if icons::button(ui, "folder-plus", "New folder", 24.0, ACCENT, p.hover, false).clicked() {
                        match self.vault.create_folder(here.as_deref().unwrap_or(""), "Untitled") {
                            Ok(f) => self.highlight = Some((f, Instant::now())),
                            Err(e) => self.status = format!("Couldn't create folder: {e}"),
                        }
                    }
                    if !top && icons::button(ui, "house", "Back to the top", 24.0, ACCENT, p.hover, false).clicked() {
                        self.set_loc(Loc::Folder(String::new()));
                    }
                });
            });
            let sub = [(folders.len(), "folder"), (entries.len(), "note")].iter().filter(|x| x.0 > 0).map(|x| plural(x.0, x.1)).collect::<Vec<_>>().join(", ");
            if !sub.is_empty() {
                ui.label(RichText::new(sub).size(11.0).color(p.faint));
            }
            ui.add_space(4.0);
            self.search_box(ui, p.panel);
        });
        // Mouse back/forward buttons move through explorer history, like the plugin.
        let (b, f) = ui.input(|i| (i.pointer.button_clicked(egui::PointerButton::Extra1), i.pointer.button_clicked(egui::PointerButton::Extra2)));
        if (b || f) && ui.rect_contains_pointer(ui.max_rect()) {
            let (from, to) = if b { (&mut self.back, &mut self.fwd) } else { (&mut self.fwd, &mut self.back) };
            if let Some(l) = from.pop() {
                to.push(std::mem::replace(&mut self.loc, l));
            }
        }
        let q = self.search.trim().to_lowercase();
        if !q.is_empty() {
            self.update_hits(&q);
        }
        let flash = self.highlight.as_ref().filter(|(_, t)| t.elapsed() < Duration::from_millis(1000)).map(|h| h.0.clone());
        if flash.is_some() {
            ui.ctx().request_repaint();
        }
        let mut go: Option<Loc> = None;
        let mut outside: Option<PathBuf> = None;
        egui::ScrollArea::vertical().id_salt(("explorer", &here, q.is_empty())).auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 0, bottom: 24 }).show(ui, |ui| {
                if !q.is_empty() {
                    section_label(ui, &plural(self.hits.len(), "result").to_uppercase());
                    if self.hits.is_empty() {
                        ui.label(RichText::new("No notes match.").size(12.0).color(p.faint));
                    }
                    cards(ui, self.hits.len(), |ui, k| {
                        let (i, line) = &self.hits[k];
                        let n = &self.vault.notes[*i];
                        let folder = self.loc_name(n.folder());
                        let meta = if line.is_empty() { folder } else { format!("{folder}  ·  {line}") };
                        if item(ui, None, n.title(), Some(&meta), None, false, &p).clicked() {
                            *open = Some((*i, ctrl));
                        }
                    });
                    return;
                }
                let mut entry = |ui: &mut egui::Ui, e: &Entry, with_folder: bool| {
                    let mut meta = vec![short_date(e.modified)];
                    meta.extend(e.ext.clone());
                    if with_folder {
                        meta.push(self.loc_name(&e.folder));
                    }
                    let lit = e.note.is_some_and(|i| flash.as_deref() == Some(self.vault.notes[i].name.as_str()));
                    let r = item(ui, None, &e.title, Some(&meta.join("  ·  ")), None, lit, &p);
                    if lit {
                        r.scroll_to_me(Some(egui::Align::Center));
                    }
                    let r = tip(r, &format!("Last modified at {}", full_date(e.modified)));
                    if r.clicked() || r.middle_clicked() {
                        match e.note {
                            Some(i) => *open = Some((i, ctrl || r.middle_clicked())),
                            None => outside = Some(e.path.clone()),
                        }
                    }
                };
                if here.is_none() {
                    let groups: Vec<String> = entries.iter().map(|e| time_group(e.modified)).collect();
                    let mut start = 0;
                    while start < entries.len() {
                        let end = (start..entries.len()).find(|&k| groups[k] != groups[start]).unwrap_or(entries.len());
                        ui.add_space(6.0);
                        ui.label(RichText::new(&groups[start]).font(bold(13.0)).color(p.text));
                        ui.add_space(2.0);
                        cards(ui, end - start, |ui, k| entry(ui, &entries[start + k], true));
                        start = end;
                    }
                    return;
                }
                if top {
                    cards(ui, 1, |ui, _| {
                        if item(ui, Some("clock"), "Recents", None, Some(self.vault.notes.len() + self.vault.files.len()), false, &p).clicked() {
                            go = Some(Loc::Recents);
                        }
                    });
                }
                if folders.is_empty() && entries.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| ui.label(RichText::new("No items").size(12.0).color(p.faint)));
                }
                if !folders.is_empty() {
                    if !entries.is_empty() {
                        section_label(ui, "FOLDERS");
                    }
                    cards(ui, folders.len(), |ui, k| {
                        let f = &folders[k];
                        let inside = self.vault.folders.iter().filter(|x| parent(x) == f).count() + self.vault.notes.iter().filter(|n| n.folder() == f).count() + self.vault.files.iter().filter(|(n, _)| parent(n) == f).count();
                        if item(ui, Some("folder-open"), file_name(f), None, Some(inside), flash.as_deref() == Some(f.as_str()), &p).clicked() {
                            go = Some(Loc::Folder(f.clone()));
                        }
                    });
                }
                if !entries.is_empty() {
                    if !folders.is_empty() {
                        section_label(ui, "NOTES");
                    }
                    cards(ui, entries.len(), |ui, k| entry(ui, &entries[k], false));
                }
            });
        });
        if let Some(l) = go {
            self.set_loc(l);
        }
        if let Some(f) = outside {
            if let Err(e) = open_outside(&f) {
                self.status = format!("Couldn't open that file: {e}");
            }
        }
    }

    /// The core Files tree without collapse arrows (the CSS snippet in the vault hides them), with Custom Sidebar Icons.
    fn files(&mut self, ui: &mut egui::Ui, open: &mut Option<(usize, bool)>) {
        let p = pal();
        let ctrl = ui.input(|i| i.modifiers.command);
        egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 4 }).show(ui, |ui| {
            if !self.hidden(H_EXPLORER) {
                ui.horizontal(|ui| {
                    if icons::button(ui, "square-pen", "New note", 26.0, p.muted, p.hover, false).clicked() {
                        self.new_note();
                    }
                    if self.on("reveal-active-file-button") && icons::button(ui, "crosshair", "Reveal active file", 26.0, p.muted, p.hover, false).clicked() {
                        self.reveal();
                    }
                });
            }
            self.search_box(ui, p.panel);
        });
        let q = self.search.trim().to_lowercase();
        let icons_on = self.on("custom-sidebar-icons");
        // depth, note (none = folder), full name
        let mut rows: Vec<(usize, Option<usize>, String)> = Vec::new();
        if q.is_empty() {
            self.tree_rows("", 0, &mut rows);
        } else {
            self.update_hits(&q);
            rows = self.hits.iter().map(|h| (0, Some(h.0), self.vault.notes[h.0].name.clone())).collect();
        }
        let flash = self.highlight.as_ref().filter(|(_, t)| t.elapsed() < Duration::from_millis(1000)).map(|h| h.0.clone());
        let mut toggle = None;
        egui::ScrollArea::vertical().id_salt("files").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (depth, note, name) in rows {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), egui::Sense::click());
                let sel = note.is_some() && note == self.current;
                if flash.as_ref() == Some(&name) {
                    resp.scroll_to_me(Some(egui::Align::Center));
                }
                if sel || resp.hovered() {
                    ui.painter().rect_filled(rect.shrink2(Vec2::new(8.0, 0.0)), 4.0, p.hover);
                }
                let mut x = rect.left() + 16.0 + depth as f32 * 16.0;
                if icons_on {
                    // Ones without their own icon get the plugin's defaults from the vault it came from: green.
                    let default = (if note.is_none() { "folder" } else { "sticky-note" }, Some(Color32::from_rgb(0, 255, 0)));
                    let (icon, col) = self.icon_map.get(&name).map(|(i, c)| (i.as_str(), *c)).unwrap_or(default);
                    icons::paint(ui.painter(), Rect::from_center_size(Pos2::new(x + 7.0, rect.center().y), Vec2::splat(15.0)), icon, col.unwrap_or(p.muted));
                    x += 20.0;
                }
                ui.painter().with_clip_rect(rect.shrink2(Vec2::new(8.0, 0.0))).text(Pos2::new(x, rect.center().y), egui::Align2::LEFT_CENTER, file_name(&name), FontId::proportional(13.0), if sel || note.is_none() { p.text } else { p.muted });
                if resp.clicked() {
                    match note {
                        Some(i) => *open = Some((i, ctrl)),
                        None => toggle = Some(name),
                    }
                }
            }
        });
        if let Some(t) = toggle {
            match self.collapsed.iter().position(|c| *c == t) {
                Some(k) => {
                    self.collapsed.remove(k);
                }
                None => self.collapsed.push(t),
            }
        }
    }

    fn tree_rows(&self, f: &str, depth: usize, rows: &mut Vec<(usize, Option<usize>, String)>) {
        for sub in self.subfolders(f) {
            rows.push((depth, None, sub.clone()));
            if !self.collapsed.contains(&sub) {
                self.tree_rows(&sub, depth + 1, rows);
            }
        }
        rows.extend(self.notes_in(f).into_iter().map(|i| (depth, Some(i), self.vault.notes[i].name.clone())));
    }

    // ------------------------------------------------------------ above the note

    pub fn view_header(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let mut cmd: Option<&str> = None;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space(12.0);
            let back = self.hist_pos > 0;
            let fwd = self.hist_pos + 1 < self.history.len();
            if icons::button(ui, "arrow-left", "Navigate back", 26.0, if back { p.text } else { p.faint }, p.hover, false).clicked() {
                self.go_history(-1);
            }
            if icons::button(ui, "arrow-right", "Navigate forward", 26.0, if fwd { p.text } else { p.faint }, p.hover, false).clicked() {
                self.go_history(1);
            }
            ui.add_space(8.0);
            let name = self.current.map(|i| self.vault.notes[i].name.as_str()).unwrap_or("Home");
            let mut job = egui::text::LayoutJob::default();
            for (text, color) in [(parent(name).split('/').filter(|s| !s.is_empty()).map(|s| format!("{s} / ")).collect::<String>(), p.muted), (file_name(name).to_string(), p.text)] {
                job.append(&text, 0.0, egui::TextFormat { font_id: FontId::proportional(13.0), color, ..Default::default() });
            }
            ui.scope(|ui| {
                ui.set_max_width(ui.available_width() - 80.0);
                ui.add(egui::Label::new(job).truncate());
            });
            if self.current.is_none() {
                return;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(12.0);
                let r = icons::button(ui, "more-vertical", "More options", 28.0, p.muted, p.hover, false);
                egui::Popup::menu(&r).show(|ui| {
                    if ui.button("Reveal file in navigation").clicked() {
                        cmd = Some("app:reveal");
                    }
                    if ui.button("Reset note width").clicked() {
                        cmd = Some("app:width-reset");
                    }
                    if ui.button(RichText::new("Delete file").color(Color32::from_rgb(230, 100, 100))).clicked() {
                        cmd = Some("app:delete");
                    }
                });
                let (icon, t) = if self.editing { ("book-open", "Current view: editing. Click to read (Ctrl+E)") } else { ("pencil", "Current view: reading. Click to edit (Ctrl+E)") };
                if icons::button(ui, icon, t, 28.0, p.muted, p.hover, false).clicked() {
                    cmd = Some("app:toggle-mode");
                }
            });
        });
        if let Some(c) = cmd {
            let ctx = ui.ctx().clone();
            self.run(&ctx, c);
        }
    }

    /// Editing Toolbar: the vault's buttons spread evenly over the width of the note.
    pub fn toolbar(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let mut run: Option<&'static str> = None;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let gap = (ui.available_width() / editor::TOOLBAR.len() as f32 - BTN).max(0.0);
            ui.add_space(gap / 2.0);
            for t in editor::TOOLBAR {
                let (icon, label) = match t {
                    editor::Tool::One(id) => {
                        let c = editor::find(id).unwrap();
                        (if *id == "app:toggle-mode" { "scan-eye" } else { c.icon }, c.name.trim_start_matches("Editing Toolbar: "))
                    }
                    editor::Tool::Menu(icon, label, _) => (*icon, *label),
                };
                let r = icons::button(ui, icon, label, BTN, p.text, p.hover, icon == "paintbrush" && self.brush.is_some());
                let under = |c: &str| {
                    ui.painter().hline(r.rect.center().x - 7.0..=r.rect.center().x + 7.0, r.rect.center().y + 8.5, Stroke::new(2.0, graphs::color(c).unwrap()));
                };
                match t {
                    editor::Tool::One(id) => {
                        match *id {
                            "font-color" => under(editor::FONT_COLOR),
                            "bg-color" => under(editor::BG_COLOR),
                            _ => {}
                        }
                        if r.clicked() {
                            run = Some(id);
                        }
                    }
                    editor::Tool::Menu(_, _, items) => {
                        let c = r.rect.right_center() + Vec2::new(0.0, 4.0);
                        ui.painter().add(egui::Shape::convex_polygon(vec![c, c + Vec2::new(5.0, 0.0), c + Vec2::new(2.5, 2.5)], p.faint, Stroke::NONE));
                        egui::Popup::menu(&r).show(|ui| {
                            ui.set_min_width(220.0);
                            for id in items.iter() {
                                if let Some(h) = id.strip_prefix('-') {
                                    ui.separator();
                                    ui.label(RichText::new(h).size(11.0).color(p.faint));
                                } else if command_row(ui, editor::find(id).unwrap(), false, &p).clicked() {
                                    run = Some(id);
                                    ui.close();
                                }
                            }
                        });
                    }
                }
                ui.add_space(gap);
            }
        });
        if let Some(id) = run {
            let ctx = ui.ctx().clone();
            self.run(&ctx, id);
        }
    }
}

fn section_label(ui: &mut egui::Ui, t: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(t).font(bold(11.0)).color(pal().faint));
}

/// A rounded card holding `n` rows separated by thin lines (Mobile Explorer's section cards).
fn cards(ui: &mut egui::Ui, n: usize, mut row: impl FnMut(&mut egui::Ui, usize)) {
    let p = pal();
    egui::Frame::new().fill(p.panel).corner_radius(6.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 1.0;
        for k in 0..n {
            if k > 0 {
                let r = ui.max_rect();
                ui.painter().hline(r.x_range(), ui.cursor().top() - 0.5, Stroke::new(1.0, p.border));
            }
            row(ui, k);
        }
    });
    ui.add_space(4.0);
}

/// One explorer row: icon, name, meta line, count with an arrow (folders). `lit` is the reveal flash.
fn item(ui: &mut egui::Ui, icon: Option<&str>, name: &str, meta: Option<&str>, count: Option<usize>, lit: bool, p: &Pal) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), if meta.is_some() { 40.0 } else { 32.0 }), egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    if lit || resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.hover);
    }
    let mut x = rect.left() + 10.0;
    if let Some(ic) = icon {
        icons::paint(ui.painter(), Rect::from_center_size(Pos2::new(x + 9.0, rect.center().y), Vec2::splat(14.0)), ic, ACCENT);
        x += 24.0;
    }
    let mut right = rect.right() - 10.0;
    if let Some(c) = count {
        icons::paint(ui.painter(), Rect::from_center_size(Pos2::new(right - 6.0, rect.center().y), Vec2::splat(12.0)), "chevron-right", p.faint);
        let r = ui.painter().text(Pos2::new(right - 16.0, rect.center().y), egui::Align2::RIGHT_CENTER, c, FontId::proportional(12.0), p.faint);
        right = r.left() - 6.0;
    }
    let clip = ui.painter().with_clip_rect(rect.intersect(Rect::everything_left_of(right)).intersect(ui.clip_rect()));
    let name_y = rect.center().y - if meta.is_some() { 8.0 } else { 0.0 };
    clip.text(Pos2::new(x, name_y), egui::Align2::LEFT_CENTER, name, FontId::proportional(13.0), p.text);
    if let Some(m) = meta {
        clip.text(Pos2::new(x, rect.center().y + 9.0), egui::Align2::LEFT_CENTER, m, FontId::proportional(11.0), p.faint);
    }
    resp
}

//! Everything around the note: the top row, ribbon, file explorer (Mobile Explorer), view header and Editing Toolbar.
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
            if icons::button(ui, "sidebar", if self.left_open { "Collapse sidebar" } else { "Expand sidebar" }, 28.0, p.muted, p.hover, false).clicked() {
                self.left_open = !self.left_open;
            }
            if self.left_open {
                ui.add_space(left + 52.0 - ui.cursor().left());
                let marks = self.loc == Loc::Bookmarks;
                if icons::button(ui, "folder-open", "Explorer", 28.0, if marks { p.muted } else { p.text }, p.hover, !marks).clicked() && marks {
                    self.set_loc(Loc::Folder(String::new()));
                }
                if self.set.is(F::Bookmarks) && icons::button(ui, "bookmark", "Bookmarks", 28.0, if marks { p.text } else { p.muted }, p.hover, marks).clicked() {
                    self.set_loc(Loc::Bookmarks);
                }
                ui.add_space((left + if self.set.is(F::Ribbon) { 44.0 } else { 0.0 } + self.side_w - ui.cursor().left()).max(4.0));
            }
            self.tab_bar(ui);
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
                if (!plugin.is_empty() && !self.on(plugin)) || self.set.ribbon_hidden.iter().any(|h| h == cmd) {
                    continue;
                }
                let (icon, label) = match cmd {
                    "app:theme" => ("sun", "Toggle light and dark mode"),
                    "app:palette" => ("terminal", "Open command palette"),
                    "app:random" => ("dice", "Open improved random note"),
                    _ => ("ruler", "Toggle readable line length"),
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
        egui::Panel::bottom("vault").exact_size(42.0).frame(egui::Frame::new().fill(p.panel).inner_margin(egui::Margin::symmetric(16, 0))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                icons::paint(ui.painter(), r, "chevrons-up-down", p.muted);
                if ui.add(egui::Button::new(RichText::new(self.vault_name()).font(bold(14.0)).color(p.text)).frame(false)).clicked() {
                    self.settings = Some(Page::General);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if icons::button(ui, "settings", "Settings", 28.0, p.muted, p.hover, false).clicked() {
                        self.settings = Some(Page::General);
                    }
                    if icons::button(ui, "help", "What each plugin does here", 28.0, p.muted, p.hover, false).clicked() {
                        self.settings = Some(Page::Community);
                    }
                });
            });
        });
        let mut open: Option<(usize, bool)> = None;
        self.explorer(ui, &mut open);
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

    /// Search box at the top of the explorer.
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
            self.hits = self.vault.notes.iter().enumerate().filter(|(_, n)| !in_folders(&n.name, &self.set.excluded)).filter_map(|(i, n)| line(n).or_else(|| n.name.to_lowercase().contains(q).then(String::new)).map(|l| (i, l))).collect();
            self.hits_for = key;
        }
    }

    fn subfolders(&self, f: &str) -> Vec<String> {
        self.vault.folders.iter().filter(|x| parent(x) == f).cloned().collect()
    }

    /// Files that aren't notes, when they are to be shown.
    fn other_files(&self) -> &[(String, SystemTime)] {
        if self.set.is(F::AllFiles) { &self.vault.files } else { &[] }
    }

    fn note_entry(&self, i: usize) -> Entry {
        let n = &self.vault.notes[i];
        Entry { title: n.title().into(), folder: n.folder().into(), ext: None, modified: n.modified, note: Some(i), path: n.path.clone() }
    }

    /// Notes and other files in one folder by name.
    fn entries(&self, folder: &str) -> Vec<Entry> {
        let notes = (0..self.vault.notes.len()).filter(|&i| self.vault.notes[i].folder() == folder).map(|i| self.note_entry(i));
        let files = self.other_files().iter().filter(|(n, _)| parent(n) == folder).map(|(n, t)| {
            let (stem, ext) = file_name(n).rsplit_once('.').unwrap_or((file_name(n), ""));
            Entry { title: stem.into(), folder: folder.into(), ext: (!ext.is_empty()).then(|| ext.to_uppercase()), modified: *t, note: None, path: self.vault.root.join(n) }
        });
        let mut out: Vec<Entry> = notes.chain(files).collect();
        out.sort_by_key(|e| e.title.to_lowercase());
        out
    }

    /// Custom Sidebar Icons: the vault's own icon and color for a folder or note.
    fn own_icon(&self, name: &str) -> Option<(&str, Color32)> {
        self.icon_map.get(name).filter(|_| self.on("custom-sidebar-icons")).map(|(i, c)| (i.as_str(), c.unwrap_or(accent())))
    }

    /// Mobile Explorer: one folder at a time with a back link, cards for folders and notes, bookmarks, and a search box.
    fn explorer(&mut self, ui: &mut egui::Ui, open: &mut Option<(usize, bool)>) {
        let p = pal();
        let ctrl = ui.input(|i| i.modifiers.command);
        if matches!(&self.loc, Loc::Folder(f) if !f.is_empty() && !self.vault.folders.contains(f)) || (self.loc == Loc::Bookmarks && !self.set.is(F::Bookmarks)) {
            self.loc = Loc::Folder(String::new());
        }
        let here = match &self.loc {
            Loc::Folder(f) => Some(f.clone()),
            Loc::Bookmarks => None,
        };
        let top = here.as_deref() == Some("");
        let folders = here.as_deref().map(|f| self.subfolders(f)).unwrap_or_default();
        let entries = match &here {
            Some(f) => self.entries(f),
            None => self.bookmarks().into_iter().map(|i| self.note_entry(i)).collect(),
        };
        let mut mark: Option<usize> = None;
        egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 6 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if !top {
                let par = here.as_deref().map(parent).unwrap_or("").to_string();
                let r = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                    icons::paint(ui.painter(), rect, "chevron-left", accent());
                    ui.add(egui::Label::new(RichText::new(self.loc_name(&par)).size(13.0).color(accent())).selectable(false));
                });
                if ui.interact(r.response.rect, egui::Id::unique("explorer-back"), egui::Sense::click()).clicked() {
                    self.set_loc(Loc::Folder(par));
                }
            }
            ui.horizontal(|ui| {
                let title = here.as_deref().map(|f| self.loc_name(f)).unwrap_or_else(|| "Bookmarks".into());
                ui.scope(|ui| {
                    ui.set_max_width(ui.available_width() - 118.0);
                    ui.add(egui::Label::new(RichText::new(title).font(bold(14.0)).color(p.text)).truncate());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if icons::button(ui, "square-pen", "New note", 24.0, accent(), p.hover, false).clicked() {
                        self.new_note();
                    }
                    if icons::button(ui, "folder-plus", "New folder", 24.0, accent(), p.hover, false).clicked() {
                        match self.vault.create_folder(here.as_deref().unwrap_or(""), "Untitled") {
                            Ok(f) => self.highlight = Some((f, Instant::now())),
                            Err(e) => self.status = format!("Couldn't create folder: {e}"),
                        }
                    }
                    if self.current.is_some() && icons::button(ui, "crosshair", "Reveal active file", 24.0, accent(), p.hover, false).clicked() {
                        self.reveal();
                    }
                    if !top && icons::button(ui, "house", "Back to the top", 24.0, accent(), p.hover, false).clicked() {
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
                        let r = item(ui, self.own_icon(&n.name), n.title(), Some(&meta), None, false, &p);
                        if r.clicked() || r.middle_clicked() {
                            *open = Some((*i, ctrl || r.middle_clicked()));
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
                    let own = e.note.and_then(|i| self.own_icon(&self.vault.notes[i].name));
                    let r = item(ui, own, &e.title, Some(&meta.join("  ·  ")), None, lit, &p);
                    if lit {
                        r.scroll_to_me(Some(egui::Align::Center));
                    }
                    if let Some(i) = e.note {
                        r.context_menu(|ui| {
                            if ui.button("Open in new tab").clicked() {
                                *open = Some((i, true));
                            }
                            if self.set.is(F::Bookmarks) && ui.button(if self.bookmarked(i) { "Remove bookmark" } else { "Bookmark" }).clicked() {
                                mark = Some(i);
                            }
                        });
                    }
                    if r.clicked() || r.middle_clicked() {
                        match e.note {
                            Some(i) => *open = Some((i, ctrl || r.middle_clicked())),
                            None => outside = Some(e.path.clone()),
                        }
                    }
                };
                if here.is_none() {
                    if entries.is_empty() {
                        ui.label(RichText::new("No bookmarks yet. Right-click a note, or use the menu at the top right of an open one.").size(12.0).color(p.faint));
                        return;
                    }
                    cards(ui, entries.len(), |ui, k| entry(ui, &entries[k], true));
                    return;
                }
                if top && self.set.is(F::Bookmarks) {
                    cards(ui, 1, |ui, _| {
                        if item(ui, Some(("bookmark", accent())), "Bookmarks", None, Some(self.bookmarks().len()), false, &p).clicked() {
                            go = Some(Loc::Bookmarks);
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
                        let inside = self.vault.folders.iter().filter(|x| parent(x) == f).count() + self.vault.notes.iter().filter(|n| n.folder() == f).count() + self.other_files().iter().filter(|(n, _)| parent(n) == f).count();
                        if item(ui, Some(self.own_icon(f).unwrap_or(("folder-open", accent()))), file_name(f), None, Some(inside), flash.as_deref() == Some(f.as_str()), &p).clicked() {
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
        if let Some(i) = mark {
            self.bookmark(i);
        }
        if let Some(f) = outside {
            if let Err(e) = open_outside(&f) {
                self.status = format!("Couldn't open that file: {e}");
            }
        }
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
                    if self.set.is(F::Bookmarks) && ui.button(if self.current.is_some_and(|i| self.bookmarked(i)) { "Remove bookmark" } else { "Bookmark" }).clicked() {
                        cmd = Some("app:bookmark");
                    }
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
            let tools: Vec<&editor::Tool> = editor::TOOLBAR.iter().filter(|t| !self.set.toolbar_hidden.iter().any(|h| h == t.id())).collect();
            let gap = (ui.available_width() / tools.len().max(1) as f32 - BTN).max(0.0);
            ui.add_space(gap / 2.0);
            for t in tools {
                let (icon, label) = match t {
                    editor::Tool::One(id) => {
                        let c = editor::find(id).unwrap();
                        (if *id == "app:toggle-mode" { "scan-eye" } else { c.icon }, t.label())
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
fn item(ui: &mut egui::Ui, icon: Option<(&str, Color32)>, name: &str, meta: Option<&str>, count: Option<usize>, lit: bool, p: &Pal) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), if meta.is_some() { 40.0 } else { 32.0 }), egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    if lit || resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.hover);
    }
    let mut x = rect.left() + 10.0;
    if let Some((ic, color)) = icon {
        icons::paint(ui.painter(), Rect::from_center_size(Pos2::new(x + 9.0, rect.center().y), Vec2::splat(14.0)), ic, color);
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

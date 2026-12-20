//! Vault Notes: a local Markdown notes app with wiki-links, backlinks, tags, search, tabs and a graph view.

mod plugins;
mod vault;

use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vault::{links, tags, Vault};

// Default dark palette of the original's standard theme (the person's vault uses it, no custom theme).
const ACCENT: Color32 = Color32::from_rgb(138, 92, 245);
const BG: Color32 = Color32::from_rgb(30, 30, 30);
const PANEL: Color32 = Color32::from_rgb(38, 38, 38);
const BORDER: Color32 = Color32::from_rgb(54, 54, 54);
const HOVER: Color32 = Color32::from_rgb(52, 52, 52);
const TEXT: Color32 = Color32::from_rgb(218, 218, 218);
const MUTED: Color32 = Color32::from_rgb(153, 153, 153);
const FAINT: Color32 = Color32::from_rgb(102, 102, 102);
const SCREENSHOT_FRAMES: u64 = 120;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let screenshot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1)).map(PathBuf::from);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Vault Notes")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([640.0, 400.0]);
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions::default();
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
        #[cfg(target_os = "macos")]
        {
            options.event_loop_builder = Some(Box::new(|b| {
                use eframe::winit::platform::macos::EventLoopBuilderExtMacOS;
                b.with_activate_ignoring_other_apps(false);
            }));
        }
    }
    options.viewport = viewport;

    eframe::run_native(
        "Vault Notes",
        options,
        Box::new(move |cc| {
            style(&cc.egui_ctx);
            Ok(Box::new(App::new(screenshot)))
        }),
    )
}

fn style(ctx: &egui::Context) {
    // Use the Windows interface font when present, like the original does; fall back to egui's own.
    if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/segoeui.ttf") {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("ui".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "ui".into());
        ctx.set_fonts(fonts);
    }
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.extreme_bg_color = BG;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT.linear_multiply(0.45);
    v.hyperlink_color = ACCENT;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_fill = Color32::from_rgb(50, 50, 50);
    v.widgets.hovered.weak_bg_fill = HOVER;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.active.weak_bg_fill = HOVER;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(6.0, 4.0);
        s.spacing.button_padding = Vec2::new(6.0, 3.0);
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
    });
}

#[derive(PartialEq, Clone, Copy)]
enum Side {
    Files,
    Search,
    Tags,
}

#[derive(PartialEq, Clone, Copy)]
enum RightTab {
    Backlinks,
    Outgoing,
    Tags,
    Outline,
}

#[derive(PartialEq, Clone)]
enum Tab {
    Empty,
    Note(String),
    Graph,
}

struct App {
    vault: Vault,
    current: Option<usize>,
    tabs: Vec<Tab>,
    active: usize,
    history: Vec<String>,
    hist_pos: usize,
    side: Side,
    right: RightTab,
    editing: bool,
    collapsed: HashSet<String>,
    search: String,
    tag_filter: Option<String>,
    rename: String,
    vault_input: String,
    status: String,
    dirty_since: Option<Instant>,
    switcher: Option<String>,
    settings: bool,
    graph: Vec<Vec2>,
    graph_settle: u32,
    screenshot: Option<PathBuf>,
    frames: u64,
    shot: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    shot_requested: bool,
}

fn config_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME")).map(|d| PathBuf::from(d).join("vault-notes").join("last-vault.txt"))
}

fn default_vault() -> PathBuf {
    if let Some(p) = config_file().and_then(|f| std::fs::read_to_string(f).ok()) {
        let p = PathBuf::from(p.trim());
        if p.is_dir() {
            return p;
        }
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| ".".into());
    home.join("Documents").join("Vault Notes")
}

const SAMPLES: &[(&str, &str)] = &[
    ("Welcome", "This vault is just a folder of **Markdown** files on your computer. Nothing leaves this machine.\n\n## Getting around\n- Link notes by typing double square brackets, like [[Ideas]] or [[Projects/Garden plan]].\n- Click a link to a note that doesn't exist yet to create it: [[Book notes]].\n- See every note that links here in the right sidebar.\n- Open the **graph** to see how your notes connect.\n\n## Shortcuts\n- `Ctrl+N` new note\n- `Ctrl+O` quick switcher\n- `Ctrl+E` switch between editing and reading\n- `Ctrl+G` graph view\n- `Ctrl+click` a note to open it in a new tab\n\n> Tip: tag notes with words like #start to find them in the Tags panel.\n"),
    ("Ideas", "A scratchpad for loose thoughts. #idea\n\n- [x] Try writing one note a day\n- [ ] Connect this note to [[Welcome]]\n- [ ] Plan the [[Projects/Garden plan]]\n\n---\n\nRandom thought: small notes that link to each other beat one giant document.\n"),
    ("Projects/Garden plan", "Status: *planning* #project #outdoors\n\n## Steps\n1. Measure the beds\n2. Pick seeds from the [[Reading list]]\n3. Water schedule\n\n```\nbed A: tomatoes, basil\nbed B: beans\n```\n\nBack to [[Ideas]].\n"),
    ("Reading list", "- A book about soil #idea\n- Notes on habits\n\nRelated: [[Ideas]]\n"),
    ("Daily/2026-12-19", "Cleaned up the [[Projects/Garden plan]] and added to [[Ideas]]. #journal\n"),
];

impl App {
    fn new(screenshot: Option<PathBuf>) -> Self {
        // Screenshots use a throwaway sample vault so a check never captures the person's own notes.
        let root = if screenshot.is_some() {
            let d = std::env::temp_dir().join(format!("vault-notes-shot-{}", std::process::id())).join("Sample vault");
            let _ = std::fs::remove_dir_all(&d);
            d
        } else {
            default_vault()
        };
        let shot = screenshot.is_some();
        let mut app = Self {
            vault: Vault { root: root.clone(), notes: Vec::new() },
            current: None,
            tabs: vec![Tab::Empty],
            active: 0,
            history: Vec::new(),
            hist_pos: 0,
            side: Side::Files,
            right: RightTab::Backlinks,
            editing: false,
            collapsed: HashSet::new(),
            search: String::new(),
            tag_filter: None,
            rename: String::new(),
            vault_input: root.display().to_string(),
            status: String::new(),
            dirty_since: None,
            switcher: None,
            settings: false,
            graph: Vec::new(),
            graph_settle: 0,
            screenshot,
            frames: 0,
            shot: Arc::new(Mutex::new(None)),
            shot_requested: false,
        };
        app.open_vault(root);
        if shot {
            // Show a second tab so the picture includes the tab bar in use.
            if let Some(i) = app.vault.find("Ideas") {
                app.tabs.insert(0, Tab::Note(app.vault.notes[i].name.clone()));
                app.active = 1;
            }
        }
        app
    }

    fn open_vault(&mut self, root: PathBuf) {
        self.flush();
        match Vault::open(root.clone()) {
            Ok(mut v) => {
                if v.notes.is_empty() {
                    for (name, text) in SAMPLES {
                        let _ = v.create(name, text);
                    }
                }
                self.vault = v;
                self.vault_input = root.display().to_string();
                self.tabs = vec![Tab::Empty];
                self.active = 0;
                self.history.clear();
                self.hist_pos = 0;
                self.current = None;
                self.graph.clear();
                let start = self.vault.find("Welcome").or(if self.vault.notes.is_empty() { None } else { Some(0) });
                if start.is_some() {
                    self.select(start, false);
                }
                self.status = format!("Opened {} notes", self.vault.notes.len());
                if self.screenshot.is_none() {
                    if let Some(f) = config_file() {
                        let _ = std::fs::create_dir_all(f.parent().unwrap());
                        let _ = std::fs::write(f, root.display().to_string());
                    }
                }
            }
            Err(e) => self.status = format!("Couldn't open that folder: {e}"),
        }
    }

    /// Point `current` at the active tab's note (indexes move when notes are created or renamed).
    fn sync_current(&mut self) {
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
        self.current = match self.tabs.get(self.active) {
            Some(Tab::Note(n)) => self.vault.notes.iter().position(|x| &x.name == n),
            _ => None,
        };
    }

    fn activate(&mut self, k: usize) {
        self.flush();
        self.active = k;
        self.sync_current();
        self.rename = self.current.map(|i| self.vault.notes[i].name.clone()).unwrap_or_default();
    }

    /// Open note `i` in the active tab, or a new tab; a note already open in a tab is switched to.
    fn select(&mut self, i: Option<usize>, new_tab: bool) {
        let Some(i) = i else { return };
        let name = self.vault.notes[i].name.clone();
        let tab = Tab::Note(name.clone());
        let k = if let Some(k) = self.tabs.iter().position(|t| *t == tab) {
            k
        } else if new_tab {
            self.tabs.push(tab);
            self.tabs.len() - 1
        } else {
            self.tabs[self.active] = tab;
            self.active
        };
        self.history.truncate(self.hist_pos + 1);
        if self.history.last() != Some(&name) {
            self.history.push(name);
        }
        self.hist_pos = self.history.len() - 1;
        self.activate(k);
    }

    fn go_history(&mut self, step: isize) {
        let pos = self.hist_pos as isize + step;
        if pos < 0 || pos as usize >= self.history.len() {
            return;
        }
        self.hist_pos = pos as usize;
        let name = self.history[self.hist_pos].clone();
        if self.vault.notes.iter().any(|n| n.name == name) {
            self.tabs[self.active] = Tab::Note(name);
            let k = self.active;
            self.activate(k);
        }
    }

    fn close_tab(&mut self, k: usize) {
        self.flush();
        self.tabs.remove(k);
        if self.tabs.is_empty() {
            self.tabs.push(Tab::Empty);
        }
        if self.active >= k && self.active > 0 {
            self.active -= 1;
        }
        let a = self.active;
        self.activate(a);
    }

    fn open_graph(&mut self) {
        let k = match self.tabs.iter().position(|t| *t == Tab::Graph) {
            Some(k) => k,
            None => {
                self.tabs.push(Tab::Graph);
                self.tabs.len() - 1
            }
        };
        self.activate(k);
    }

    /// Save pending edits now (on switching notes, closing, and after a short pause in typing).
    fn flush(&mut self) {
        if self.dirty_since.take().is_some() {
            if let Some(i) = self.current {
                if let Err(e) = self.vault.save(i) {
                    self.status = format!("Couldn't save: {e}");
                }
            }
        }
    }

    fn open_link(&mut self, target: &str, new_tab: bool) {
        let i = match self.vault.find(target) {
            Some(i) => Some(i),
            None => match self.vault.create(target, "") {
                Ok(i) => {
                    self.graph.clear();
                    self.status = format!("Created {target}");
                    Some(i)
                }
                Err(e) => {
                    self.status = format!("Couldn't create note: {e}");
                    None
                }
            },
        };
        self.select(i, new_tab);
    }

    fn new_note(&mut self) {
        self.flush();
        let name = self.vault.unused_name("Untitled");
        match self.vault.create(&name, "") {
            Ok(i) => {
                self.graph.clear();
                self.select(Some(i), false);
                self.editing = true;
            }
            Err(e) => self.status = format!("Couldn't create note: {e}"),
        }
    }

    fn trash_current(&mut self) {
        let Some(i) = self.current else { return };
        self.dirty_since = None;
        let name = self.vault.notes[i].name.clone();
        match self.vault.trash(i) {
            Ok(()) => {
                self.tabs.retain(|t| *t != Tab::Note(name.clone()));
                if self.tabs.is_empty() {
                    self.tabs.push(Tab::Empty);
                }
                self.history.retain(|h| *h != name);
                self.hist_pos = self.history.len().saturating_sub(1);
                self.graph.clear();
                self.status = "Moved to .trash".into();
                let a = self.active;
                self.activate(a);
            }
            Err(e) => self.status = format!("Couldn't delete: {e}"),
        }
    }

    fn rename_current(&mut self) {
        let Some(i) = self.current else { return };
        let old = self.vault.notes[i].name.clone();
        if self.rename.trim() == old || self.rename.trim().is_empty() {
            self.rename = old;
            return;
        }
        self.flush();
        match self.vault.rename(i, &self.rename) {
            Ok(j) => {
                let new = self.vault.notes[j].name.clone();
                for t in self.tabs.iter_mut() {
                    if *t == Tab::Note(old.clone()) {
                        *t = Tab::Note(new.clone());
                    }
                }
                for h in self.history.iter_mut() {
                    if *h == old {
                        *h = new.clone();
                    }
                }
                self.graph.clear();
                self.status = "Renamed".into();
            }
            Err(e) => self.status = format!("Couldn't rename: {e}"),
        }
        self.sync_current();
        self.rename = self.current.map(|i| self.vault.notes[i].name.clone()).unwrap_or_default();
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let (n, o, e, g, w) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::O),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::E),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::G),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::W),
            )
        });
        if n {
            self.new_note();
        }
        if o {
            self.switcher = Some(String::new());
        }
        if e && self.current.is_some() {
            self.editing = !self.editing;
        }
        if g {
            self.open_graph();
        }
        if w {
            let a = self.active;
            self.close_tab(a);
        }
    }

    fn ribbon(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.vertical_centered(|ui| {
            if icon(ui, "⇄", "Open quick switcher (Ctrl+O)", self.switcher.is_some()) {
                self.switcher = Some(String::new());
            }
            if icon(ui, "◎", "Open graph view (Ctrl+G)", self.tabs.get(self.active) == Some(&Tab::Graph)) {
                self.open_graph();
            }
            if icon(ui, "✚", "Create new note (Ctrl+N)", false) {
                self.new_note();
            }
        });
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            if icon(ui, "⚙", "Settings", self.settings) {
                self.settings = !self.settings;
            }
        });
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        // Sidebar tab header.
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            for (s, glyph, tip) in [(Side::Files, "▤", "Files"), (Side::Search, "⌕", "Search"), (Side::Tags, "#", "Tags")] {
                if icon(ui, glyph, tip, self.side == s) {
                    self.side = s;
                }
            }
        });
        line(ui);
        let footer = 38.0;
        let mut open: Option<(usize, bool)> = None;
        let body_h = ui.available_height() - footer;
        ui.allocate_ui(Vec2::new(ui.available_width(), body_h), |ui| {
            ui.set_min_height(body_h);
            match self.side {
                Side::Files => self.files(ui, &mut open),
                Side::Search => self.search_pane(ui, &mut open),
                Side::Tags => self.tags_pane(ui, &mut open),
            }
        });
        if let Some((i, new_tab)) = open {
            self.select(Some(i), new_tab);
        }
        // Vault name footer, like the original's vault switcher.
        line(ui);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let name = self.vault.root.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| "Vault".into());
            if ui.add(egui::Button::new(RichText::new(format!("{name}  ⇅")).strong()).frame(false)).on_hover_text("Switch vault").clicked() {
                self.settings = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(4.0);
                if icon(ui, "⚙", "Settings", false) {
                    self.settings = true;
                }
            });
        });
    }

    fn files(&mut self, ui: &mut egui::Ui, open: &mut Option<(usize, bool)>) {
        ui.horizontal(|ui| {
            ui.add_space(ui.available_width() / 2.0 - 34.0);
            if icon(ui, "✚", "New note", false) {
                self.new_note();
            }
            let all_collapsed = !self.collapsed.is_empty();
            if icon(ui, if all_collapsed { "⊞" } else { "⊟" }, if all_collapsed { "Expand all" } else { "Collapse all" }, false) {
                if all_collapsed {
                    self.collapsed.clear();
                } else {
                    self.collapsed = self.vault.notes.iter().filter_map(|n| n.name.rsplit_once('/').map(|(f, _)| f.to_string())).flat_map(|f| ancestors(&f)).collect();
                }
            }
        });
        let ctrl = ui.input(|i| i.modifiers.command);
        egui::ScrollArea::vertical().id_salt("files").auto_shrink([false, false]).show(ui, |ui| {
            let mut shown_folders: HashSet<String> = HashSet::new();
            for i in tree_order(&self.vault) {
                let name = self.vault.notes[i].name.clone();
                let parts: Vec<&str> = name.split('/').collect();
                // Folder rows for this note's folders not yet shown.
                let mut hidden = false;
                for d in 1..parts.len() {
                    let folder = parts[..d].join("/");
                    if hidden {
                        break;
                    }
                    if shown_folders.insert(folder.clone()) {
                        let closed = self.collapsed.contains(&folder);
                        if tree_row(ui, d - 1, &format!("{} {}", if closed { "▸" } else { "▾" }, parts[d - 1]), false, MUTED).clicked() {
                            if closed {
                                self.collapsed.remove(&folder);
                            } else {
                                self.collapsed.insert(folder.clone());
                            }
                        }
                    }
                    hidden = self.collapsed.contains(&folder);
                }
                if hidden {
                    continue;
                }
                let r = tree_row(ui, parts.len() - 1, parts[parts.len() - 1], self.current == Some(i), TEXT);
                if r.clicked() {
                    *open = Some((i, ctrl));
                }
                if r.middle_clicked() {
                    *open = Some((i, true));
                }
            }
        });
    }

    fn search_pane(&mut self, ui: &mut egui::Ui, open: &mut Option<(usize, bool)>) {
        ui.add_space(4.0);
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search...").desired_width(f32::INFINITY));
        let q = self.search.to_lowercase();
        egui::ScrollArea::vertical().id_salt("search").auto_shrink([false, false]).show(ui, |ui| {
            if q.trim().is_empty() {
                return;
            }
            let mut hits = 0;
            for (i, n) in self.vault.notes.iter().enumerate() {
                let lower = n.text.to_lowercase();
                let pos = lower.find(&q);
                if pos.is_none() && !n.name.to_lowercase().contains(&q) {
                    continue;
                }
                hits += 1;
                if ui.selectable_label(self.current == Some(i), RichText::new(n.title()).strong()).clicked() {
                    *open = Some((i, false));
                }
                if let Some(p) = pos {
                    let line = n.text[line_start(&n.text, p)..].lines().next().unwrap_or("");
                    ui.label(RichText::new(truncate(line.trim(), 80)).small().color(MUTED));
                }
            }
            ui.label(RichText::new(format!("{hits} result(s)")).small().color(MUTED));
        });
    }

    fn tags_pane(&mut self, ui: &mut egui::Ui, open: &mut Option<(usize, bool)>) {
        let mut all: Vec<(String, usize)> = Vec::new();
        for n in &self.vault.notes {
            for t in tags(&n.text) {
                match all.iter_mut().find(|(x, _)| *x == t) {
                    Some(e) => e.1 += 1,
                    None => all.push((t, 1)),
                }
            }
        }
        all.sort();
        egui::ScrollArea::vertical().id_salt("tags").auto_shrink([false, false]).show(ui, |ui| {
            for (t, c) in &all {
                let on = self.tag_filter.as_deref() == Some(t.as_str());
                ui.horizontal(|ui| {
                    if ui.selectable_label(on, format!("#{t}")).clicked() {
                        self.tag_filter = if on { None } else { Some(t.clone()) };
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(c.to_string()).small().color(MUTED)));
                });
                if on {
                    for (i, n) in self.vault.notes.iter().enumerate() {
                        if tags(&n.text).contains(t) && tree_row(ui, 1, n.title(), self.current == Some(i), TEXT).clicked() {
                            *open = Some((i, false));
                        }
                    }
                }
            }
            if all.is_empty() {
                ui.label(RichText::new("No tags found.").color(MUTED));
            }
        });
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let mut activate = None;
        let mut close = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space(6.0);
            for (k, t) in self.tabs.iter().enumerate() {
                let title = match t {
                    Tab::Empty => "New tab".to_string(),
                    Tab::Graph => "Graph view".to_string(),
                    Tab::Note(n) => n.rsplit('/').next().unwrap_or(n).to_string(),
                };
                let on = k == self.active;
                let w = 180.0_f32.min((ui.available_width() - 40.0).max(80.0));
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), egui::Sense::click());
                let fill = if on { BG } else if resp.hovered() { HOVER } else { Color32::TRANSPARENT };
                ui.painter().rect_filled(rect.shrink2(Vec2::new(0.0, 0.0)), egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, fill);
                ui.painter().with_clip_rect(egui::Rect::from_min_max(rect.min, rect.max - Vec2::new(26.0, 0.0))).text(
                    rect.left_center() + Vec2::new(12.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    title,
                    egui::FontId::proportional(13.0),
                    if on { TEXT } else { MUTED },
                );
                let x = egui::Rect::from_center_size(rect.right_center() - Vec2::new(14.0, 0.0), Vec2::splat(18.0));
                let xr = ui.interact(x, egui::Id::unique(("tab-close", k)), egui::Sense::click());
                if on || resp.hovered() || xr.hovered() {
                    if xr.hovered() {
                        ui.painter().rect_filled(x, 3.0, HOVER);
                    }
                    ui.painter().text(x.center(), egui::Align2::CENTER_CENTER, "×", egui::FontId::proportional(15.0), MUTED);
                }
                if xr.clicked() || resp.middle_clicked() {
                    close = Some(k);
                } else if resp.clicked() {
                    activate = Some(k);
                }
            }
            if ui.add(egui::Button::new(RichText::new("+").size(18.0).color(MUTED)).frame(false)).on_hover_text("New tab").clicked() {
                self.tabs.push(Tab::Empty);
                activate = Some(self.tabs.len() - 1);
            }
        });
        if let Some(k) = close {
            self.close_tab(k);
        } else if let Some(k) = activate {
            self.activate(k);
        }
    }

    fn view_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let back = self.hist_pos > 0 && self.current.is_some();
            let fwd = self.hist_pos + 1 < self.history.len();
            if ui.add_enabled(back, egui::Button::new(RichText::new("←").size(16.0)).frame(false)).on_hover_text("Navigate back").clicked() {
                self.go_history(-1);
            }
            if ui.add_enabled(fwd, egui::Button::new(RichText::new("→").size(16.0)).frame(false)).on_hover_text("Navigate forward").clicked() {
                self.go_history(1);
            }
            let crumb = match (self.tabs.get(self.active), self.current) {
                (_, Some(i)) => {
                    let n = &self.vault.notes[i].name;
                    match n.rsplit_once('/') {
                        Some((f, t)) => (format!("{} / ", f.replace('/', " / ")), t.to_string()),
                        None => (String::new(), n.clone()),
                    }
                }
                (Some(Tab::Graph), _) => (String::new(), "Graph view".into()),
                _ => (String::new(), "New tab".into()),
            };
            let width = ui.available_width();
            ui.allocate_ui_with_layout(Vec2::new(width - 70.0, 24.0), egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                let mut job = egui::text::LayoutJob::default();
                job.append(&crumb.0, 0.0, egui::TextFormat { font_id: egui::FontId::proportional(13.0), color: MUTED, ..Default::default() });
                job.append(&crumb.1, 0.0, egui::TextFormat { font_id: egui::FontId::proportional(13.0), color: TEXT, ..Default::default() });
                ui.label(job);
            });
            if self.current.is_some() {
                let (glyph, tip) = if self.editing { ("📖", "Current view: editing. Click to read (Ctrl+E)") } else { ("✏", "Current view: reading. Click to edit (Ctrl+E)") };
                if ui.add(egui::Button::new(RichText::new(glyph).size(15.0).color(MUTED)).frame(false)).on_hover_text(tip).clicked() {
                    self.editing = !self.editing;
                }
                ui.menu_button(RichText::new("⋯").size(16.0).color(MUTED), |ui| {
                    if ui.button(RichText::new("🗑  Delete file").color(Color32::from_rgb(230, 100, 100))).clicked() {
                        self.trash_current();
                        ui.close();
                    }
                });
            }
        });
    }

    fn note_body(&mut self, ui: &mut egui::Ui, i: usize) {
        // Readable line length: content column is centred and capped like the original's default.
        let width = 700.0_f32.min(ui.available_width() - 40.0);
        let pad = ((ui.available_width() - width) / 2.0).max(0.0);
        egui::ScrollArea::vertical().id_salt(("note", i)).auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.add_space(28.0);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.rename)
                            .font(egui::FontId::proportional(30.0))
                            .frame(egui::Frame::NONE)
                            .desired_width(width)
                            .text_color(Color32::WHITE),
                    );
                    if r.lost_focus() {
                        self.rename_current();
                    }
                    ui.add_space(10.0);
                    match self.current {
                        Some(i) if self.editing => self.editor(ui, i),
                        Some(i) => self.reader(ui, i),
                        None => {}
                    }
                    ui.add_space(80.0);
                });
            });
        });
    }

    fn editor(&mut self, ui: &mut egui::Ui, i: usize) {
        let r = ui.add(
            egui::TextEdit::multiline(&mut self.vault.notes[i].text)
                .font(egui::FontId::proportional(16.0))
                .frame(egui::Frame::NONE)
                .desired_width(f32::INFINITY)
                .desired_rows(24)
                .lock_focus(true),
        );
        if r.changed() {
            self.dirty_since = Some(Instant::now());
        }
    }

    fn reader(&mut self, ui: &mut egui::Ui, i: usize) {
        let mut clicked: Option<String> = None;
        let mut toggle: Option<usize> = None;
        let text = self.vault.notes[i].text.clone();
        let mut in_code = false;
        let mut code = String::new();
        let body = 16.0;
        for (ln, raw) in text.lines().enumerate() {
            let t = raw.trim_start();
            if t.starts_with("```") {
                if in_code {
                    egui::Frame::new().fill(PANEL).inner_margin(10.0).corner_radius(4.0).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(RichText::new(code.trim_end()).monospace().size(14.0));
                    });
                    code.clear();
                }
                in_code = !in_code;
                continue;
            }
            if in_code {
                code.push_str(raw);
                code.push('\n');
                continue;
            }
            if t.is_empty() {
                ui.add_space(8.0);
            } else if let Some((level, rest)) = heading(t) {
                let size = [26.0, 23.0, 20.0, 18.0, 16.0, 16.0][level - 1];
                ui.add_space(if level <= 2 { 10.0 } else { 6.0 });
                ui.horizontal_wrapped(|ui| inline(ui, rest, size, true, &mut clicked));
            } else if t == "---" || t == "***" {
                ui.add_space(6.0);
                line(ui);
                ui.add_space(6.0);
            } else if let Some(rest) = t.strip_prefix("- [ ] ").or(t.strip_prefix("- [x] ")).or(t.strip_prefix("- [X] ")) {
                let mut done = !t.starts_with("- [ ]");
                ui.horizontal_wrapped(|ui| {
                    if ui.checkbox(&mut done, "").changed() {
                        toggle = Some(ln);
                    }
                    inline(ui, rest, body, false, &mut clicked);
                });
            } else if let Some(rest) = t.strip_prefix("- ").or(t.strip_prefix("* ")).or(t.strip_prefix("+ ")) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("   •  ").size(body).color(MUTED));
                    inline(ui, rest, body, false, &mut clicked);
                });
            } else if let Some((num, rest)) = numbered(t) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("   {num}.  ")).size(body).color(MUTED));
                    inline(ui, rest, body, false, &mut clicked);
                });
            } else if let Some(rest) = t.strip_prefix('>') {
                egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 4, top: 2, bottom: 2 }).show(ui, |ui| {
                    let r = ui.horizontal_wrapped(|ui| inline(ui, rest.trim_start(), body, false, &mut clicked)).response;
                    ui.painter().vline(r.rect.left() - 12.0, r.rect.y_range(), Stroke::new(2.0, ACCENT));
                });
            } else {
                ui.horizontal_wrapped(|ui| inline(ui, t, body, false, &mut clicked));
            }
        }
        if in_code && !code.is_empty() {
            ui.label(RichText::new(code.trim_end()).monospace());
        }
        if text.trim().is_empty() {
            ui.label(RichText::new("This note is empty. Click ✏ (or Ctrl+E) to write.").color(FAINT));
        }
        if let Some(ln) = toggle {
            let note = &mut self.vault.notes[i];
            let mut lines: Vec<String> = note.text.lines().map(String::from).collect();
            let l = &mut lines[ln];
            *l = if l.contains("- [ ] ") { l.replacen("- [ ] ", "- [x] ", 1) } else { l.replacen("- [x] ", "- [ ] ", 1).replacen("- [X] ", "- [ ] ", 1) };
            let trailing = note.text.ends_with('\n');
            note.text = lines.join("\n") + if trailing { "\n" } else { "" };
            self.dirty_since = Some(Instant::now());
        }
        if let Some(target) = clicked {
            let ctrl = ui.input(|i| i.modifiers.command);
            self.open_link(&target, ctrl);
        }
    }

    fn empty_tab(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.3);
            for (label, hint) in [("Create new note", "Ctrl+N"), ("Go to file", "Ctrl+O"), ("Open graph view", "Ctrl+G"), ("Close", "Ctrl+W")] {
                if ui.add(egui::Button::new(RichText::new(format!("{label}  ({hint})")).color(ACCENT).size(15.0)).frame(false)).clicked() {
                    match label {
                        "Create new note" => self.new_note(),
                        "Go to file" => self.switcher = Some(String::new()),
                        "Open graph view" => self.open_graph(),
                        _ => {
                            let a = self.active;
                            self.close_tab(a);
                        }
                    }
                }
            }
        });
    }

    fn right_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            for (t, glyph, tip) in [(RightTab::Backlinks, "⇠", "Backlinks"), (RightTab::Outgoing, "↗", "Outgoing links"), (RightTab::Tags, "#", "Tags"), (RightTab::Outline, "≡", "Outline")] {
                if icon(ui, glyph, tip, self.right == t) {
                    self.right = t;
                }
            }
        });
        line(ui);
        let Some(i) = self.current else {
            ui.add_space(8.0);
            ui.label(RichText::new("No file is open.").color(FAINT));
            return;
        };
        let mut open: Option<String> = None;
        egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("right").auto_shrink([false, false]).show(ui, |ui| match self.right {
                RightTab::Backlinks => {
                    let back = self.vault.backlinks(i);
                    ui.label(RichText::new(format!("Backlinks for {}", self.vault.notes[i].title())).strong());
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("Linked mentions  {}", back.len())).color(MUTED));
                    for j in &back {
                        let n = &self.vault.notes[*j];
                        if ui.link(RichText::new(n.title()).color(TEXT)).clicked() {
                            open = Some(n.name.clone());
                        }
                        let title = self.vault.notes[i].title().to_lowercase();
                        if let Some(l) = n.text.lines().find(|l| l.to_lowercase().contains(&format!("[[{title}")) || l.to_lowercase().contains(&self.vault.notes[i].name.to_lowercase())) {
                            egui::Frame::new().fill(BG).inner_margin(6.0).corner_radius(4.0).show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(RichText::new(truncate(l.trim(), 120)).small().color(MUTED));
                            });
                        }
                        ui.add_space(4.0);
                    }
                    if back.is_empty() {
                        ui.label(RichText::new("No backlinks found.").color(FAINT));
                    }
                }
                RightTab::Outgoing => {
                    let out = links(&self.vault.notes[i].text);
                    ui.label(RichText::new(format!("Outgoing links from {}", self.vault.notes[i].title())).strong());
                    ui.add_space(6.0);
                    let mut seen = Vec::new();
                    for l in out {
                        if seen.contains(&l) {
                            continue;
                        }
                        let exists = self.vault.find(&l).is_some();
                        let text = RichText::new(&l).color(if exists { TEXT } else { FAINT });
                        if ui.link(text).on_hover_text(if exists { "Open" } else { "Not created yet: click to create" }).clicked() {
                            open = Some(l.clone());
                        }
                        seen.push(l);
                    }
                    if seen.is_empty() {
                        ui.label(RichText::new("No links found.").color(FAINT));
                    }
                }
                RightTab::Tags => {
                    let t = tags(&self.vault.notes[i].text);
                    ui.label(RichText::new("Tags in this note").strong());
                    ui.add_space(6.0);
                    for tag in &t {
                        if ui.link(RichText::new(format!("#{tag}")).color(ACCENT)).clicked() {
                            self.side = Side::Tags;
                            self.tag_filter = Some(tag.clone());
                        }
                    }
                    if t.is_empty() {
                        ui.label(RichText::new("No tags found.").color(FAINT));
                    }
                }
                RightTab::Outline => {
                    // shortcut: clicking a heading switches to reading but doesn't scroll to it yet.
                    let text = self.vault.notes[i].text.clone();
                    let mut any = false;
                    for l in text.lines() {
                        if let Some((level, rest)) = heading(l.trim_start()) {
                            any = true;
                            ui.horizontal(|ui| {
                                ui.add_space((level as f32 - 1.0) * 14.0);
                                if ui.link(RichText::new(rest).color(TEXT)).clicked() {
                                    self.editing = false;
                                }
                            });
                        }
                    }
                    if !any {
                        ui.label(RichText::new("No headings found.").color(FAINT));
                    }
                }
            });
        });
        if let Some(l) = open {
            let ctrl = ui.input(|i| i.modifiers.command);
            self.open_link(&l, ctrl);
        }
    }

    fn graph_view(&mut self, ui: &mut egui::Ui) {
        let n = self.vault.notes.len();
        let edges = self.vault.edges();
        if self.graph.len() != n {
            // Start nodes on a circle; the force layout below spreads them out.
            self.graph = (0..n)
                .map(|k| {
                    let a = k as f32 / n.max(1) as f32 * std::f32::consts::TAU;
                    Vec2::new(a.cos(), a.sin()) * 150.0
                })
                .collect();
            self.graph_settle = 300;
        }
        if self.graph_settle > 0 {
            self.graph_settle -= 1;
            layout_step(&mut self.graph, &edges);
            ui.ctx().request_repaint();
        }
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, BG);
        let center = rect.center().to_vec2();
        let hover = ui.input(|i| i.pointer.hover_pos());
        let pos = |k: usize| (self.graph[k] + center).to_pos2();
        let degree = |k: usize| edges.iter().filter(|(a, b)| *a == k || *b == k).count() as f32;
        let hovered = hover.and_then(|h| (0..n).find(|&k| pos(k).distance(h) < 6.0 + degree(k) * 1.5 + 4.0));
        for (a, b) in &edges {
            let lit = hovered.is_some_and(|h| h == *a || h == *b);
            painter.line_segment([pos(*a), pos(*b)], Stroke::new(if lit { 1.5 } else { 1.0 }, if lit { ACCENT } else { Color32::from_gray(70) }));
        }
        for k in 0..n {
            let r = 4.0 + degree(k) * 1.5;
            let active = self.current == Some(k) || hovered == Some(k);
            painter.circle_filled(pos(k), r, if active { ACCENT } else { Color32::from_gray(160) });
            painter.text(pos(k) + Vec2::new(0.0, r + 4.0), egui::Align2::CENTER_TOP, self.vault.notes[k].title(), egui::FontId::proportional(12.0), if active { TEXT } else { MUTED });
        }
        painter.text(rect.left_top() + Vec2::new(12.0, 10.0), egui::Align2::LEFT_TOP, format!("{n} notes · {} links", edges.len()), egui::FontId::proportional(12.0), FAINT);
        if let Some(h) = hovered {
            if ui.input(|i| i.pointer.primary_clicked()) {
                // Graph stays open in its tab; the note opens in a new tab unless one already shows it.
                self.select(Some(h), true);
            }
        }
    }

    fn switcher(&mut self, ctx: &egui::Context) {
        let Some(mut q) = self.switcher.take() else { return };
        let mut keep = true;
        let mut pick = None;
        egui::Window::new("Quick switcher").title_bar(false).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).fixed_size([520.0, 300.0]).show(ctx, |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut q).hint_text("Find or create a note...").desired_width(f32::INFINITY).font(egui::FontId::proportional(16.0)));
            r.request_focus();
            line(ui);
            let ql = q.to_lowercase();
            let matches: Vec<usize> = (0..self.vault.notes.len()).filter(|&i| self.vault.notes[i].name.to_lowercase().contains(&ql)).take(12).collect();
            for &i in &matches {
                if ui.selectable_label(false, &self.vault.notes[i].name).clicked() {
                    pick = Some(self.vault.notes[i].name.clone());
                }
            }
            if !q.trim().is_empty() && matches.is_empty() {
                ui.label(RichText::new(format!("Enter to create \"{}\"", q.trim())).color(MUTED));
            }
            ui.add_space(4.0);
            ui.label(RichText::new("↵ to open    esc to dismiss").small().color(FAINT));
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !q.trim().is_empty() {
                pick = Some(matches.first().map(|&i| self.vault.notes[i].name.clone()).unwrap_or_else(|| q.trim().to_string()));
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                keep = false;
            }
        });
        if let Some(p) = pick {
            self.open_link(&p, false);
            keep = false;
        }
        if keep {
            self.switcher = Some(q);
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings {
            return;
        }
        let mut open = true;
        let mut go = false;
        egui::Window::new("Settings").open(&mut open).collapsible(false).default_size([620.0, 480.0]).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(RichText::new("Vault folder").strong());
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.vault_input).desired_width(ui.available_width() - 70.0));
                go = ui.button("Open").clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            });
            ui.label(RichText::new("Any folder of Markdown files works, including a vault made with the original app.").small().color(MUTED));
            ui.add_space(10.0);
            line(ui);
            let list = plugins::installed(&self.vault.root);
            ui.label(RichText::new(format!("Community plugins  {}", list.len())).strong());
            ui.label(
                RichText::new("These plugins are written in JavaScript for the original app. They are bundled with this build and listed here, but this version can't run them yet.")
                    .small()
                    .color(MUTED),
            );
            ui.add_space(6.0);
            egui::ScrollArea::vertical().id_salt("plugins").show(ui, |ui| {
                for p in &list {
                    egui::Frame::new().fill(BG).inner_margin(8.0).corner_radius(4.0).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&p.name).strong());
                            ui.label(RichText::new(format!("v{}", p.version)).small().color(MUTED));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(p.source).small().color(FAINT)));
                        });
                        if !p.author.is_empty() {
                            ui.label(RichText::new(format!("By {}", p.author)).small().color(MUTED));
                        }
                        if !p.description.is_empty() {
                            ui.label(RichText::new(&p.description).small());
                        }
                    });
                    ui.add_space(4.0);
                }
                if list.is_empty() {
                    ui.label(RichText::new("No plugins found next to the app or in this vault.").color(FAINT));
                }
            });
        });
        if go {
            self.open_vault(PathBuf::from(self.vault_input.trim()));
        }
        self.settings = open;
    }

    fn take_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else { return };
        self.frames += 1;
        ctx.request_repaint();
        if self.frames >= SCREENSHOT_FRAMES && !self.shot_requested {
            self.shot_requested = true;
            let slot = self.shot.clone();
            ctx.request_screenshot(move |img| *slot.lock().unwrap() = Some(img));
        }
        let img = self.shot.lock().unwrap().take();
        if let Some(img) = img {
            let [w, h] = img.resolution();
            let bytes: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            match image::RgbaImage::from_raw(w as u32, h as u32, bytes).map(|b| b.save(&path)) {
                Some(Ok(())) => {}
                other => eprintln!("screenshot failed: {other:?}"),
            }
            let _ = std::fs::remove_dir_all(&self.vault.root);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.screenshot.is_some() {
            // Keep painting while the window sits behind others, or the picture never comes.
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
        }
        if self.dirty_since.is_some_and(|t| t.elapsed() > Duration::from_millis(800)) {
            self.flush();
        } else if self.dirty_since.is_some() {
            ctx.request_repaint_after(Duration::from_millis(850));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.sync_current();
        self.shortcuts(&ctx);
        self.sync_current();

        let side_frame = egui::Frame::new().fill(PANEL);
        egui::Panel::left("ribbon").exact_size(44.0).resizable(false).frame(side_frame.stroke(Stroke::new(1.0, BORDER))).show(ui, |ui| self.ribbon(ui));
        egui::Panel::left("sidebar").default_size(260.0).frame(side_frame.inner_margin(egui::Margin { left: 4, right: 4, top: 6, bottom: 2 })).show(ui, |ui| self.sidebar(ui));
        egui::Panel::right("right").default_size(280.0).frame(side_frame.inner_margin(egui::Margin { left: 4, right: 4, top: 6, bottom: 2 })).show(ui, |ui| self.right_panel(ui));
        egui::Panel::top("tabs").exact_size(38.0).frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin { left: 0, right: 0, top: 8, bottom: 0 })).show(ui, |ui| self.tab_bar(ui));
        egui::Panel::top("header").exact_size(38.0).frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(4, 6))).show(ui, |ui| self.view_header(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ui, |ui| match (self.tabs[self.active].clone(), self.current) {
            (Tab::Graph, _) => self.graph_view(ui),
            (_, Some(i)) => self.note_body(ui, i),
            _ => self.empty_tab(ui),
        });
        // Status bar floats at the bottom right, like the original's.
        if let Some(i) = self.current {
            let t = &self.vault.notes[i].text;
            let saved = if self.dirty_since.is_some() { "Saving…" } else { "" };
            let msg = format!("{saved}   {} backlinks   {} words   {} characters", self.vault.backlinks(i).len(), t.split_whitespace().count(), t.chars().count());
            egui::Area::new(egui::Id::unique("status")).anchor(egui::Align2::RIGHT_BOTTOM, [0.0, 0.0]).interactable(false).show(&ctx, |ui| {
                egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, BORDER)).corner_radius(egui::CornerRadius { nw: 6, ..Default::default() }).inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                    ui.label(RichText::new(msg.trim()).size(12.0).color(MUTED));
                });
            });
        }
        if !self.status.is_empty() && self.screenshot.is_none() {
            egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::RIGHT_TOP, [-300.0, 50.0]).interactable(false).show(&ctx, |ui| {
                ui.label(RichText::new(&self.status).size(12.0).color(FAINT));
            });
        }
        self.switcher(&ctx);
        self.settings_window(&ctx);
        self.take_screenshot(&ctx);
    }

    fn on_exit(&mut self) {
        self.flush();
    }
}

fn icon(ui: &mut egui::Ui, glyph: &str, tip: &str, on: bool) -> bool {
    let text = RichText::new(glyph).size(16.0).color(if on { TEXT } else { MUTED });
    let b = egui::Button::new(text).frame(on).fill(if on { HOVER } else { Color32::TRANSPARENT }).min_size(Vec2::splat(28.0));
    ui.add(b).on_hover_text(tip).clicked()
}

fn line(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, BORDER));
}

/// One file-tree row: full-width hover/selected background, indented by depth.
fn tree_row(ui: &mut egui::Ui, depth: usize, text: &str, selected: bool, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), egui::Sense::click());
    let fill = if selected { Color32::from_rgb(56, 56, 56) } else if resp.hovered() { HOVER } else { Color32::TRANSPARENT };
    ui.painter().rect_filled(rect, 4.0, fill);
    for d in 0..depth {
        let x = rect.left() + 14.0 + d as f32 * 16.0;
        ui.painter().vline(x, rect.y_range(), Stroke::new(1.0, BORDER));
    }
    ui.painter().text(rect.left_center() + Vec2::new(10.0 + depth as f32 * 16.0, 0.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(14.0), if selected { Color32::WHITE } else { color });
    resp
}

/// Display order for the file tree: folders before files at every level, then by name.
fn tree_order(v: &Vault) -> Vec<usize> {
    let key = |name: &str| -> Vec<(u8, String)> {
        let parts: Vec<&str> = name.split('/').collect();
        parts.iter().enumerate().map(|(k, p)| (u8::from(k == parts.len() - 1), p.to_lowercase())).collect()
    };
    let mut order: Vec<usize> = (0..v.notes.len()).collect();
    order.sort_by_key(|&i| key(&v.notes[i].name));
    order
}

fn ancestors(folder: &str) -> Vec<String> {
    let parts: Vec<&str> = folder.split('/').collect();
    (1..=parts.len()).map(|d| parts[..d].join("/")).collect()
}

/// One step of a simple force layout: nodes repel, links pull, everything drifts to the centre.
fn layout_step(p: &mut [Vec2], edges: &[(usize, usize)]) {
    let n = p.len();
    let mut f = vec![Vec2::ZERO; n];
    for a in 0..n {
        for b in (a + 1)..n {
            let d = p[a] - p[b];
            let dist2 = d.length_sq().max(25.0);
            let push = d / dist2.sqrt() * (6000.0 / dist2);
            f[a] += push;
            f[b] -= push;
        }
        f[a] -= p[a] * 0.01;
    }
    for &(a, b) in edges {
        let d = p[b] - p[a];
        let pull = d * 0.02;
        f[a] += pull;
        f[b] -= pull;
    }
    for k in 0..n {
        p[k] += f[k].clamp(Vec2::splat(-10.0), Vec2::splat(10.0));
    }
}

fn heading(t: &str) -> Option<(usize, &str)> {
    let level = t.chars().take_while(|&c| c == '#').count();
    (1..=6).contains(&level).then(|| t[level..].strip_prefix(' ')).flatten().map(|r| (level, r))
}

fn numbered(t: &str) -> Option<(&str, &str)> {
    let (num, rest) = t.split_once(". ")?;
    (!num.is_empty() && num.chars().all(|c| c.is_ascii_digit())).then_some((num, rest))
}

fn line_start(text: &str, byte: usize) -> usize {
    text[..byte].rfind('\n').map(|i| i + 1).unwrap_or(0)
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect::<String>() + "…"
    }
}

/// Inline Markdown: [[links]], **bold**, *italic*, `code` and #tags. Words are separate widgets so lines wrap.
// shortcut: no nested emphasis, plain [text](url) links or images; add a real Markdown parser if notes need them.
fn inline(ui: &mut egui::Ui, text: &str, size: f32, bold: bool, clicked: &mut Option<String>) {
    ui.spacing_mut().item_spacing.x = 0.0;
    let mut rest = text;
    let word = |ui: &mut egui::Ui, s: &str, rich: &dyn Fn(RichText) -> RichText| {
        for (k, w) in s.split(' ').enumerate() {
            let piece = if k == 0 { w.to_string() } else { format!(" {w}") };
            if !piece.is_empty() {
                let mut r = RichText::new(piece).size(size).color(TEXT);
                if bold {
                    r = r.strong().color(Color32::WHITE);
                }
                ui.label(rich(r));
            }
        }
    };
    while !rest.is_empty() {
        let next = ["[[", "**", "`", "*", "#"].iter().filter_map(|m| rest.find(m).map(|p| (p, *m))).min_by_key(|(p, m)| (*p, std::cmp::Reverse(m.len())));
        let Some((p, m)) = next else {
            word(ui, rest, &|r| r);
            break;
        };
        word(ui, &rest[..p], &|r| r);
        let after = &rest[p + m.len()..];
        let close = match m {
            "[[" => "]]",
            "#" => "",
            other => other,
        };
        if m == "#" {
            let tag: String = after.chars().take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '/')).collect();
            let at_word_start = p == 0 || rest[..p].ends_with(' ');
            if tag.is_empty() || !at_word_start {
                word(ui, "#", &|r| r);
                rest = after;
            } else {
                ui.label(RichText::new(format!("#{tag}")).size(size - 1.0).color(ACCENT).background_color(ACCENT.linear_multiply(0.15)));
                rest = &after[tag.len()..];
            }
            continue;
        }
        let Some(end) = after.find(close) else {
            word(ui, m, &|r| r);
            rest = after;
            continue;
        };
        let inner = &after[..end];
        match m {
            "[[" => {
                let target = inner.split('|').next().unwrap().split('#').next().unwrap().trim().to_string();
                let label = inner.split('|').nth(1).unwrap_or(inner).trim();
                let resp = ui.add(egui::Label::new(RichText::new(label).size(size).color(ACCENT).underline()).sense(egui::Sense::click()));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&target).clicked() {
                    *clicked = Some(target);
                }
            }
            "**" => word(ui, inner, &|r| r.strong().color(Color32::WHITE)),
            "*" => word(ui, inner, &|r| r.italics()),
            _ => {
                ui.label(RichText::new(inner).size(size - 2.0).monospace().color(TEXT).background_color(PANEL));
            }
        }
        rest = &after[end + close.len()..];
    }
}

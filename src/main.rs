//! Vault Notes: a local Markdown notes app with wiki-links, backlinks, tags, search and a graph view.

mod vault;

use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vault::{links, tags, Vault};

const ACCENT: Color32 = Color32::from_rgb(138, 110, 230);
const BG: Color32 = Color32::from_rgb(30, 30, 30);
const PANEL: Color32 = Color32::from_rgb(38, 38, 38);
const RIBBON: Color32 = Color32::from_rgb(44, 44, 44);
const MUTED: Color32 = Color32::from_rgb(150, 150, 150);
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
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = BG;
    v.selection.bg_fill = ACCENT.linear_multiply(0.45);
    v.hyperlink_color = ACCENT;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(60, 60, 60);
    v.widgets.active.weak_bg_fill = ACCENT.linear_multiply(0.6);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(6.0, 5.0);
        s.spacing.button_padding = Vec2::new(8.0, 4.0);
    });
}

#[derive(PartialEq, Clone, Copy)]
enum Side {
    Files,
    Search,
    Tags,
}

#[derive(PartialEq, Clone, Copy)]
enum View {
    Edit,
    Read,
    Graph,
}

struct App {
    vault: Vault,
    current: Option<usize>,
    side: Side,
    view: View,
    search: String,
    tag_filter: Option<String>,
    rename: String,
    vault_input: String,
    status: String,
    dirty_since: Option<Instant>,
    switcher: Option<String>,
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
    ("Welcome", "# Welcome to your vault\n\nThis vault is just a folder of **Markdown** files on your computer. Nothing leaves this machine.\n\n## Getting around\n- Link notes by typing double square brackets, like [[Ideas]] or [[Projects/Garden plan]].\n- Click a link to a note that doesn't exist yet to create it: [[Book notes]].\n- See every note that links here under *Linked mentions* on the right.\n- Open the **graph** to see how your notes connect.\n\n## Shortcuts\n- `Ctrl+N` new note\n- `Ctrl+O` quick switcher\n- `Ctrl+E` switch between editing and reading\n- `Ctrl+G` graph view\n\n> Tip: tag notes with words like #start to find them in the Tags panel.\n"),
    ("Ideas", "# Ideas\n\nA scratchpad for loose thoughts. #idea\n\n- [x] Try writing one note a day\n- [ ] Connect this note to [[Welcome]]\n- [ ] Plan the [[Projects/Garden plan]]\n\n---\n\nRandom thought: small notes that link to each other beat one giant document.\n"),
    ("Projects/Garden plan", "# Garden plan\n\nStatus: *planning* #project #outdoors\n\n1. Measure the beds\n2. Pick seeds from the [[Reading list]]\n3. Water schedule\n\n```\nbed A: tomatoes, basil\nbed B: beans\n```\n\nBack to [[Ideas]].\n"),
    ("Reading list", "# Reading list\n\n- A book about soil #idea\n- Notes on habits\n\nRelated: [[Ideas]]\n"),
    ("Daily/2026-12-19", "# Saturday\n\nCleaned up the [[Projects/Garden plan]] and added to [[Ideas]]. #journal\n"),
];

impl App {
    fn new(screenshot: Option<PathBuf>) -> Self {
        // Screenshots use a throwaway sample vault so a check never captures the person's own notes.
        let root = if screenshot.is_some() {
            let d = std::env::temp_dir().join(format!("vault-notes-shot-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            d
        } else {
            default_vault()
        };
        let mut app = Self {
            vault: Vault { root: root.clone(), notes: Vec::new() },
            current: None,
            side: Side::Files,
            view: View::Read,
            search: String::new(),
            tag_filter: None,
            rename: String::new(),
            vault_input: root.display().to_string(),
            status: String::new(),
            dirty_since: None,
            switcher: None,
            graph: Vec::new(),
            graph_settle: 0,
            screenshot,
            frames: 0,
            shot: Arc::new(Mutex::new(None)),
            shot_requested: false,
        };
        app.open_vault(root);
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
                self.current = None;
                self.graph.clear();
                let start = self.vault.find("Welcome").or(if self.vault.notes.is_empty() { None } else { Some(0) });
                self.select(start);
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

    fn select(&mut self, i: Option<usize>) {
        self.flush();
        self.current = i;
        self.rename = i.map(|i| self.vault.notes[i].name.clone()).unwrap_or_default();
        if self.view == View::Graph {
            self.view = View::Read;
        }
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

    fn open_link(&mut self, target: &str) {
        let i = match self.vault.find(target) {
            Some(i) => Some(i),
            None => match self.vault.create(target, &format!("# {}\n\n", vault::clean_name(target).rsplit('/').next().unwrap_or(""))) {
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
        if i.is_some() {
            self.select(i);
        }
    }

    fn new_note(&mut self) {
        let name = self.vault.unused_name("Untitled");
        match self.vault.create(&name, "") {
            Ok(i) => {
                self.graph.clear();
                self.select(Some(i));
                self.view = View::Edit;
            }
            Err(e) => self.status = format!("Couldn't create note: {e}"),
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let (n, o, e, g) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::O),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::E),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::G),
            )
        });
        if n {
            self.new_note();
        }
        if o {
            self.switcher = Some(String::new());
        }
        if e && self.current.is_some() {
            self.view = if self.view == View::Edit { View::Read } else { View::Edit };
        }
        if g {
            self.view = if self.view == View::Graph { View::Read } else { View::Graph };
        }
    }

    fn ribbon(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.vertical_centered(|ui| {
            let icon = |ui: &mut egui::Ui, glyph: &str, tip: &str, on: bool| {
                let text = RichText::new(glyph).size(18.0).color(if on { ACCENT } else { MUTED });
                ui.add(egui::Button::new(text).frame(false).min_size(Vec2::splat(32.0))).on_hover_text(tip).clicked()
            };
            if icon(ui, "📁", "Files", self.side == Side::Files) {
                self.side = Side::Files;
            }
            if icon(ui, "🔍", "Search", self.side == Side::Search) {
                self.side = Side::Search;
            }
            if icon(ui, "#", "Tags", self.side == Side::Tags) {
                self.side = Side::Tags;
            }
            ui.add_space(10.0);
            if icon(ui, "☸", "Graph view (Ctrl+G)", self.view == View::Graph) {
                self.view = if self.view == View::Graph { View::Read } else { View::Graph };
            }
            if icon(ui, "🔀", "Quick switcher (Ctrl+O)", self.switcher.is_some()) {
                self.switcher = Some(String::new());
            }
            if icon(ui, "✚", "New note (Ctrl+N)", false) {
                self.new_note();
            }
        });
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        let mut open: Option<usize> = None;
        match self.side {
            Side::Files => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("FILES").small().color(MUTED).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("✚").on_hover_text("New note").clicked() {
                            self.new_note();
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical().id_salt("files").auto_shrink([false, false]).max_height(ui.available_height() - 64.0).show(ui, |ui| {
                    let mut last_folder = String::new();
                    for (i, n) in self.vault.notes.iter().enumerate() {
                        let folder = n.name.rsplit_once('/').map(|(f, _)| f).unwrap_or("");
                        if folder != last_folder {
                            if !folder.is_empty() {
                                ui.label(RichText::new(format!("▾ {folder}")).color(MUTED));
                            }
                            last_folder = folder.to_string();
                        }
                        let indent = if folder.is_empty() { 0.0 } else { 14.0 };
                        ui.horizontal(|ui| {
                            ui.add_space(indent);
                            if ui.selectable_label(self.current == Some(i), n.title()).clicked() {
                                open = Some(i);
                            }
                        });
                    }
                });
            }
            Side::Search => {
                ui.label(RichText::new("SEARCH").small().color(MUTED).strong());
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search notes…").desired_width(f32::INFINITY));
                ui.separator();
                let q = self.search.to_lowercase();
                egui::ScrollArea::vertical().id_salt("search").auto_shrink([false, false]).max_height(ui.available_height() - 64.0).show(ui, |ui| {
                    if q.trim().is_empty() {
                        ui.label(RichText::new("Type to search names and text.").color(MUTED));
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
                            open = Some(i);
                        }
                        if let Some(p) = pos {
                            let line = n.text[line_start(&n.text, p)..].lines().next().unwrap_or("");
                            ui.label(RichText::new(truncate(line.trim(), 80)).small().color(MUTED));
                        }
                    }
                    ui.label(RichText::new(format!("{hits} result(s)")).small().color(MUTED));
                });
            }
            Side::Tags => {
                ui.label(RichText::new("TAGS").small().color(MUTED).strong());
                ui.separator();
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
                egui::ScrollArea::vertical().id_salt("tags").auto_shrink([false, false]).max_height(ui.available_height() - 64.0).show(ui, |ui| {
                    for (t, c) in &all {
                        let on = self.tag_filter.as_deref() == Some(t.as_str());
                        if ui.selectable_label(on, format!("#{t}   {c}")).clicked() {
                            self.tag_filter = if on { None } else { Some(t.clone()) };
                        }
                        if on {
                            for (i, n) in self.vault.notes.iter().enumerate() {
                                if tags(&n.text).contains(t) {
                                    ui.horizontal(|ui| {
                                        ui.add_space(14.0);
                                        if ui.link(n.title()).clicked() {
                                            open = Some(i);
                                        }
                                    });
                                }
                            }
                        }
                    }
                    if all.is_empty() {
                        ui.label(RichText::new("No #tags yet.").color(MUTED));
                    }
                });
            }
        }
        if open.is_some() {
            self.select(open);
        }
        // Vault switcher at the bottom.
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let go = ui.button("Open").on_hover_text("Open this folder as the vault").clicked();
                let r = ui.add(egui::TextEdit::singleline(&mut self.vault_input).desired_width(f32::INFINITY));
                if go || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                    self.open_vault(PathBuf::from(self.vault_input.trim()));
                }
            });
            ui.label(RichText::new("VAULT FOLDER").small().color(MUTED).strong());
            ui.separator();
        });
    }

    fn note_header(&mut self, ui: &mut egui::Ui, i: usize) {
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.rename).font(egui::TextStyle::Heading).frame(egui::Frame::NONE).desired_width(ui.available_width() - 260.0));
            if r.lost_focus() && self.rename.trim() != self.vault.notes[i].name {
                self.flush();
                match self.vault.rename(i, &self.rename) {
                    Ok(j) => {
                        self.current = Some(j);
                        self.graph.clear();
                        self.status = "Renamed".into();
                    }
                    Err(e) => self.status = format!("Couldn't rename: {e}"),
                }
                self.rename = self.vault.notes[self.current.unwrap()].name.clone();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("🗑").on_hover_text("Move to the vault's .trash folder").clicked() {
                    self.dirty_since = None;
                    match self.vault.trash(i) {
                        Ok(()) => {
                            self.current = None;
                            self.graph.clear();
                            self.status = "Moved to .trash".into();
                        }
                        Err(e) => self.status = format!("Couldn't delete: {e}"),
                    }
                    return;
                }
                ui.selectable_value(&mut self.view, View::Read, "📖 Read");
                ui.selectable_value(&mut self.view, View::Edit, "✏ Edit");
            });
        });
        ui.separator();
    }

    fn editor(&mut self, ui: &mut egui::Ui, i: usize) {
        egui::ScrollArea::vertical().id_salt("editor").auto_shrink([false, false]).show(ui, |ui| {
            let r = ui.add(
                egui::TextEdit::multiline(&mut self.vault.notes[i].text)
                    .font(egui::TextStyle::Monospace)
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .desired_rows(30)
                    .lock_focus(true),
            );
            if r.changed() {
                self.dirty_since = Some(Instant::now());
            }
        });
    }

    fn reader(&mut self, ui: &mut egui::Ui, i: usize) {
        let mut clicked: Option<String> = None;
        let mut toggle: Option<usize> = None;
        egui::ScrollArea::vertical().id_salt("reader").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(760.0_f32.min(ui.available_width()));
            let text = self.vault.notes[i].text.clone();
            let mut in_code = false;
            let mut code = String::new();
            for (ln, line) in text.lines().enumerate() {
                let t = line.trim_start();
                if t.starts_with("```") {
                    if in_code {
                        egui::Frame::new().fill(BG).inner_margin(8.0).corner_radius(4.0).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(RichText::new(code.trim_end()).monospace());
                        });
                        code.clear();
                    }
                    in_code = !in_code;
                    continue;
                }
                if in_code {
                    code.push_str(line);
                    code.push('\n');
                    continue;
                }
                if t.is_empty() {
                    ui.add_space(6.0);
                } else if let Some((level, rest)) = heading(t) {
                    let size = [26.0, 21.0, 18.0, 16.0, 15.0, 14.0][level - 1];
                    ui.add_space(if level <= 2 { 8.0 } else { 4.0 });
                    ui.horizontal_wrapped(|ui| inline(ui, rest, size, true, &mut clicked));
                } else if t == "---" || t == "***" {
                    ui.separator();
                } else if let Some(rest) = t.strip_prefix("- [ ] ").or(t.strip_prefix("- [x] ")).or(t.strip_prefix("- [X] ")) {
                    let mut done = !t.starts_with("- [ ]");
                    ui.horizontal_wrapped(|ui| {
                        if ui.checkbox(&mut done, "").changed() {
                            toggle = Some(ln);
                        }
                        inline(ui, rest, 14.0, false, &mut clicked);
                    });
                } else if let Some(rest) = t.strip_prefix("- ").or(t.strip_prefix("* ")).or(t.strip_prefix("+ ")) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("  •").color(ACCENT));
                        inline(ui, rest, 14.0, false, &mut clicked);
                    });
                } else if let Some((num, rest)) = numbered(t) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("  {num}.")).color(MUTED));
                        inline(ui, rest, 14.0, false, &mut clicked);
                    });
                } else if let Some(rest) = t.strip_prefix('>') {
                    egui::Frame::new().stroke(Stroke::new(0.0, ACCENT)).inner_margin(egui::Margin { left: 12, right: 4, top: 2, bottom: 2 }).show(ui, |ui| {
                        let r = ui.horizontal_wrapped(|ui| inline(ui, rest.trim_start(), 14.0, false, &mut clicked)).response;
                        let rect = r.rect;
                        ui.painter().vline(rect.left() - 8.0, rect.y_range(), Stroke::new(3.0, ACCENT));
                    });
                } else {
                    ui.horizontal_wrapped(|ui| inline(ui, t, 14.0, false, &mut clicked));
                }
            }
            if in_code && !code.is_empty() {
                ui.label(RichText::new(code.trim_end()).monospace());
            }
            if text.trim().is_empty() {
                ui.label(RichText::new("This note is empty. Press Edit (Ctrl+E) to write.").color(MUTED));
            }
        });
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
            self.open_link(&target);
        }
    }

    fn right_panel(&mut self, ui: &mut egui::Ui) {
        let Some(i) = self.current else {
            ui.label(RichText::new("No note open").color(MUTED));
            return;
        };
        let mut open: Option<String> = None;
        egui::ScrollArea::vertical().id_salt("right").auto_shrink([false, false]).show(ui, |ui| {
            let back = self.vault.backlinks(i);
            ui.label(RichText::new(format!("LINKED MENTIONS  {}", back.len())).small().color(MUTED).strong());
            ui.separator();
            for j in &back {
                let n = &self.vault.notes[*j];
                if ui.link(n.title()).clicked() {
                    open = Some(n.name.clone());
                }
                let title = self.vault.notes[i].title().to_lowercase();
                if let Some(line) = n.text.lines().find(|l| l.to_lowercase().contains(&format!("[[{title}")) || l.to_lowercase().contains(&self.vault.notes[i].name.to_lowercase())) {
                    ui.label(RichText::new(truncate(line.trim(), 90)).small().color(MUTED));
                }
                ui.add_space(4.0);
            }
            if back.is_empty() {
                ui.label(RichText::new("No notes link here yet.").small().color(MUTED));
            }
            ui.add_space(12.0);
            let out = links(&self.vault.notes[i].text);
            ui.label(RichText::new(format!("OUTGOING LINKS  {}", out.len())).small().color(MUTED).strong());
            ui.separator();
            let mut seen = Vec::new();
            for l in out {
                if seen.contains(&l) {
                    continue;
                }
                let exists = self.vault.find(&l).is_some();
                let text = RichText::new(&l).color(if exists { ACCENT } else { MUTED });
                if ui.link(text).on_hover_text(if exists { "Open" } else { "Not created yet: click to create" }).clicked() {
                    open = Some(l.clone());
                }
                seen.push(l);
            }
            ui.add_space(12.0);
            let t = tags(&self.vault.notes[i].text);
            ui.label(RichText::new("TAGS").small().color(MUTED).strong());
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                for tag in &t {
                    if ui.link(format!("#{tag}")).clicked() {
                        self.side = Side::Tags;
                        self.tag_filter = Some(tag.clone());
                    }
                }
                if t.is_empty() {
                    ui.label(RichText::new("None").small().color(MUTED));
                }
            });
        });
        if let Some(l) = open {
            self.open_link(&l);
        }
    }

    fn graph_view(&mut self, ui: &mut egui::Ui) {
        let n = self.vault.notes.len();
        let edges = self.vault.edges();
        if self.graph.len() != n {
            // Start nodes on a circle; the force layout below spreads them out.
            self.graph = (0..n).map(|k| { let a = k as f32 / n.max(1) as f32 * std::f32::consts::TAU; Vec2::new(a.cos(), a.sin()) * 150.0 }).collect();
            self.graph_settle = 300;
        }
        if self.graph_settle > 0 {
            self.graph_settle -= 1;
            layout_step(&mut self.graph, &edges);
            ui.ctx().request_repaint();
        }
        ui.label(RichText::new(format!("Graph view · {n} notes · {} links · click a note to open it", edges.len())).color(MUTED));
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, BG);
        let center = rect.center().to_vec2();
        let hover = ui.input(|i| i.pointer.hover_pos());
        let pos = |k: usize| (self.graph[k] + center).to_pos2();
        let degree = |k: usize| edges.iter().filter(|(a, b)| *a == k || *b == k).count() as f32;
        let hovered = hover.and_then(|h| (0..n).find(|&k| pos(k).distance(h) < 6.0 + degree(k) * 1.5 + 4.0));
        for (a, b) in &edges {
            let lit = hovered.is_some_and(|h| h == *a || h == *b);
            painter.line_segment([pos(*a), pos(*b)], Stroke::new(if lit { 2.0 } else { 1.0 }, if lit { ACCENT } else { Color32::from_gray(80) }));
        }
        let mut open = None;
        for k in 0..n {
            let r = 5.0 + degree(k) * 1.5;
            let active = self.current == Some(k) || hovered == Some(k);
            painter.circle_filled(pos(k), r, if active { ACCENT } else { Color32::from_gray(170) });
            painter.text(pos(k) + Vec2::new(0.0, r + 4.0), egui::Align2::CENTER_TOP, self.vault.notes[k].title(), egui::FontId::proportional(12.0), if active { Color32::WHITE } else { MUTED });
        }
        if let Some(h) = hovered {
            if ui.input(|i| i.pointer.primary_clicked()) {
                open = Some(h);
            }
        }
        if open.is_some() {
            self.select(open);
        }
    }

    fn switcher(&mut self, ctx: &egui::Context) {
        let Some(mut q) = self.switcher.take() else { return };
        let mut keep = true;
        let mut pick = None;
        egui::Window::new("Quick switcher").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).fixed_size([420.0, 300.0]).show(ctx, |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut q).hint_text("Find or create a note…").desired_width(f32::INFINITY));
            r.request_focus();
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
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !q.trim().is_empty() {
                pick = Some(matches.first().map(|&i| self.vault.notes[i].name.clone()).unwrap_or_else(|| q.trim().to_string()));
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                keep = false;
            }
        });
        if let Some(p) = pick {
            self.open_link(&p);
            keep = false;
        }
        if keep {
            self.switcher = Some(q);
        }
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
        self.shortcuts(&ctx);
        if self.current.is_some_and(|i| i >= self.vault.notes.len()) {
            self.current = None;
        }

        egui::Panel::left("ribbon").exact_size(46.0).resizable(false).frame(egui::Frame::new().fill(RIBBON)).show(ui, |ui| self.ribbon(ui));
        egui::Panel::left("sidebar").default_size(250.0).frame(egui::Frame::new().fill(PANEL).inner_margin(8.0)).show(ui, |ui| self.sidebar(ui));
        egui::Panel::bottom("status").frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(10, 3))).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&self.status).small().color(MUTED));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(i) = self.current {
                        let t = &self.vault.notes[i].text;
                        let saved = if self.dirty_since.is_some() { "Saving…" } else { "Saved" };
                        ui.label(RichText::new(format!("{saved}   {} backlinks   {} words   {} characters", self.vault.backlinks(i).len(), t.split_whitespace().count(), t.chars().count())).small().color(MUTED));
                    }
                });
            });
        });
        if self.view != View::Graph {
            egui::Panel::right("right").default_size(260.0).frame(egui::Frame::new().fill(PANEL).inner_margin(10.0)).show(ui, |ui| self.right_panel(ui));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(28, 16))).show(ui, |ui| {
            if self.view == View::Graph {
                self.graph_view(ui);
                return;
            }
            match self.current {
                Some(i) => {
                    self.note_header(ui, i);
                    match (self.current, self.view) {
                        (Some(i), View::Edit) => self.editor(ui, i),
                        (Some(i), _) => self.reader(ui, i),
                        _ => {}
                    }
                }
                None => {
                    ui.centered_and_justified(|ui| {
                        ui.label(RichText::new("No note open.\nPick one on the left, or press Ctrl+N for a new note.").color(MUTED));
                    });
                }
            }
        });
        self.switcher(&ctx);
        self.take_screenshot(&ctx);
    }

    fn on_exit(&mut self) {
        self.flush();
    }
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
    if s.chars().count() <= max { s.to_string() } else { s.chars().take(max).collect::<String>() + "…" }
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
                let mut r = RichText::new(piece).size(size).color(Color32::from_gray(220));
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
                ui.label(RichText::new(format!("#{tag}")).size(size).color(ACCENT).background_color(ACCENT.linear_multiply(0.15)));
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
                ui.label(RichText::new(inner).size(size - 1.0).monospace().background_color(Color32::from_gray(50)));
            }
        }
        rest = &after[end + close.len()..];
    }
}

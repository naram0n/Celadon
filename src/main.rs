//! Vault Notes: a local Markdown notes app laid out like the person's vault: a drill-down explorer with search,
//! their ribbon, an editing toolbar, "/" commands, a command palette, graph code blocks and their plugins' features.

mod chrome;
mod editor;
mod graphs;
mod icons;
mod markdown;
mod plugins;
mod sankey;
mod showcase;
mod vault;

use eframe::egui::{self, text::CCursor, text_selection::CCursorRange, Color32, FontFamily, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use vault::Vault;

pub const ACCENT: Color32 = Color32::from_rgb(138, 92, 245);
const SCREENSHOT_FRAMES: u64 = 120;

/// Theme colors of the original's default theme (the person's vault uses no custom theme).
#[derive(Clone, Copy)]
pub struct Pal {
    pub bg: Color32,
    pub panel: Color32,
    pub border: Color32,
    pub hover: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
}

static LIGHT: AtomicBool = AtomicBool::new(false);
static NO_TIPS: AtomicBool = AtomicBool::new(false);

pub fn pal() -> Pal {
    if LIGHT.load(Ordering::Relaxed) {
        Pal { bg: Color32::WHITE, panel: Color32::from_gray(246), border: Color32::from_gray(224), hover: Color32::from_gray(232), text: Color32::from_gray(34), muted: Color32::from_gray(92), faint: Color32::from_gray(160) }
    } else {
        Pal { bg: Color32::from_gray(28), panel: Color32::from_gray(40), border: Color32::from_gray(54), hover: Color32::from_gray(52), text: Color32::from_gray(218), muted: Color32::from_gray(153), faint: Color32::from_gray(102) }
    }
}

pub fn hide_tooltips() -> bool {
    NO_TIPS.load(Ordering::Relaxed)
}

fn tip(r: egui::Response, text: &str) -> egui::Response {
    if hide_tooltips() { r } else { r.on_hover_text(text) }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let screenshot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1)).map(PathBuf::from);

    let mut viewport = egui::ViewportBuilder::default().with_title("Vault Notes").with_inner_size([1440.0, 860.0]).with_min_inner_size([640.0, 400.0]);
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
    options.viewport = if screenshot.is_some() { viewport } else { viewport.with_maximized(true) };
    eframe::run_native(
        "Vault Notes",
        options,
        Box::new(move |cc| {
            fonts(&cc.egui_ctx);
            Ok(Box::new(App::new(screenshot)))
        }),
    )
}

fn fonts(ctx: &egui::Context) {
    // The Windows interface font (regular, bold, italic) when present, like the original; egui's own otherwise.
    let mut defs = egui::FontDefinitions::default();
    let base = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (key, file) in [("ui", "segoeui.ttf"), ("bold", "segoeuib.ttf"), ("italic", "segoeuii.ttf")] {
        match std::fs::read(format!("C:/Windows/Fonts/{file}")) {
            Ok(b) => {
                defs.font_data.insert(key.into(), Arc::new(egui::FontData::from_owned(b)));
                if key == "ui" {
                    defs.families.entry(FontFamily::Proportional).or_default().insert(0, key.into());
                } else {
                    defs.families.insert(FontFamily::Name(key.into()), [vec![key.to_string()], base.clone()].concat());
                }
            }
            Err(_) if key != "ui" => {
                defs.families.insert(FontFamily::Name(key.into()), base.clone());
            }
            Err(_) => {}
        }
    }
    ctx.set_fonts(defs);
}

fn style(ctx: &egui::Context, hide_scroll: bool) {
    let p = pal();
    let mut v = if LIGHT.load(Ordering::Relaxed) { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.extreme_bg_color = p.bg;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = ACCENT.linear_multiply(0.45);
    v.hyperlink_color = ACCENT;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.active.weak_bg_fill = p.hover;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(6.0, 4.0);
        s.spacing.button_padding = Vec2::new(6.0, 3.0);
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.0));
        let mut sc = egui::style::ScrollStyle::floating();
        if hide_scroll {
            sc.bar_width = 0.0;
            sc.floating_width = 0.0;
            sc.floating_allocated_width = 0.0;
        }
        s.spacing.scroll = sc;
    });
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

// ---------------------------------------------------------------- settings (kept in the app's own folder, never in the vault)

/// Hider plugin switches: (key, label).
const HIDER: [(&str, &str); 8] = [
    ("tabs", "Hide tab bar"),
    ("status", "Hide status bar"),
    ("vault", "Hide vault name"),
    ("scroll", "Hide scroll bars"),
    ("tips", "Hide tooltips"),
    ("explorer-buttons", "Hide file explorer buttons"),
    ("inline-title", "Hide inline title"),
    ("sidebar-toggle", "Hide sidebar toggle button"),
];
const H_TABS: usize = 0;
const H_STATUS: usize = 1;
const H_VAULT: usize = 2;
const H_SCROLL: usize = 3;
const H_TIPS: usize = 4;
const H_EXPLORER: usize = 5;
const H_TITLE: usize = 6;
const H_TOGGLE: usize = 7;

/// Ribbon from the person's vault, top to bottom: (command, plugin that adds it).
const RIBBON: [(&str, &str); 6] = [("app:theme", "theme-toggle"), ("app:palette", "command-palette"), ("app:random", "improved-random-note"), ("app:readable", "cmdr"), ("app:template", "templates"), ("app:workspaces", "workspaces")];

#[derive(Clone)]
struct Settings {
    light: bool,
    readable: bool,
    bionic: bool,
    width: f32,
    widths: Vec<(String, f32)>,
    disabled: Vec<String>,
    ribbon_hidden: Vec<String>,
    template_folder: String,
    workspaces: Vec<(String, Vec<String>)>,
    hide: [bool; 8],
    toolbar: bool,
}

impl Default for Settings {
    fn default() -> Self {
        // Hider: scroll bars and tooltips hidden by default (estimated: the vault has no Hider settings file).
        Self { light: false, readable: true, bionic: true, width: 50.0, widths: Vec::new(), disabled: Vec::new(), ribbon_hidden: Vec::new(), template_folder: String::new(), workspaces: Vec::new(), hide: [false, false, false, true, true, false, false, false], toolbar: true }
    }
}

fn app_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME")).map(|d| PathBuf::from(d).join("vault-notes"))
}

impl Settings {
    fn load() -> Self {
        let mut s = Self::default();
        let Some(text) = app_dir().and_then(|d| std::fs::read_to_string(d.join("settings.txt")).ok()) else { return s };
        let list = |v: &str| v.split('|').filter(|x| !x.is_empty()).map(String::from).collect::<Vec<_>>();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k {
                "light" => s.light = v == "1",
                "readable" => s.readable = v == "1",
                "bionic" => s.bionic = v == "1",
                "toolbar" => s.toolbar = v == "1",
                "width" => s.width = v.parse().unwrap_or(50.0),
                "disabled" => s.disabled = list(v),
                "ribbon_hidden" => s.ribbon_hidden = list(v),
                "template_folder" => s.template_folder = v.into(),
                "widths" => s.widths = list(v).iter().filter_map(|e| e.rsplit_once('~').and_then(|(n, w)| Some((n.to_string(), w.parse().ok()?)))).collect(),
                "workspace" => {
                    let mut parts = list(v).into_iter();
                    if let Some(name) = parts.next() {
                        s.workspaces.push((name, parts.collect()));
                    }
                }
                _ => {
                    if let Some(i) = k.strip_prefix("hide.").and_then(|h| HIDER.iter().position(|(key, _)| *key == h)) {
                        s.hide[i] = v == "1";
                    }
                }
            }
        }
        s
    }

    fn save(&self) {
        let Some(dir) = app_dir() else { return };
        let b = |x: bool| if x { "1" } else { "0" };
        let mut out = format!(
            "light={}\nreadable={}\nbionic={}\ntoolbar={}\nwidth={}\ndisabled={}\nribbon_hidden={}\ntemplate_folder={}\nwidths={}\n",
            b(self.light),
            b(self.readable),
            b(self.bionic),
            b(self.toolbar),
            self.width,
            self.disabled.join("|"),
            self.ribbon_hidden.join("|"),
            self.template_folder,
            self.widths.iter().map(|(n, w)| format!("{n}~{w}")).collect::<Vec<_>>().join("|")
        );
        for (i, (k, _)) in HIDER.iter().enumerate() {
            out += &format!("hide.{k}={}\n", b(self.hide[i]));
        }
        for (name, tabs) in &self.workspaces {
            out += &format!("workspace={name}|{}\n", tabs.join("|"));
        }
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("settings.txt"), out);
    }
}

// ---------------------------------------------------------------- app state

#[derive(PartialEq, Clone)]
enum Tab {
    Home,
    Note(String),
}

#[derive(PartialEq, Clone, Copy)]
enum Side {
    Explorer,
    Files,
}

#[derive(PartialEq, Clone, Copy)]
enum SettingsTab {
    General,
    Plugins,
    Hider,
    Commander,
    Toolbar,
    Width,
    Templates,
}

/// Where the explorer is: a folder ("" = vault top) or the Recents list.
#[derive(PartialEq, Clone)]
enum Loc {
    Folder(String),
    Recents,
}

struct Slash {
    start: usize,
    query: String,
    sel: usize,
    at: Pos2,
    /// Where the menu was drawn last frame.
    rect: Rect,
}

struct App {
    vault: Vault,
    set: Settings,
    current: Option<usize>,
    tabs: Vec<Tab>,
    active: usize,
    history: Vec<String>,
    hist_pos: usize,
    side: Side,
    left_open: bool,
    editing: bool,
    loc: Loc,
    back: Vec<Loc>,
    fwd: Vec<Loc>,
    highlight: Option<(String, Instant)>,
    search: String,
    collapsed: Vec<String>,
    home_query: String,
    rename: String,
    vault_input: String,
    status: String,
    dirty_since: Option<Instant>,
    palette: Option<(String, usize)>,
    slash: Option<Slash>,
    templates: bool,
    workspaces: Option<String>,
    settings: Option<SettingsTab>,
    brush: Option<&'static str>,
    hide_cursor: bool,
    screenshot: Option<PathBuf>,
    frames: u64,
    shot: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    shot_requested: bool,
    styled: Option<(bool, bool)>,
    /// Width of the left sidebar last frame, so the note tabs line up with the note.
    side_w: f32,
    /// From the open vault's own plugin settings.
    icon_map: HashMap<String, (String, Option<Color32>)>,
    vault_widths: HashMap<String, f32>,
    /// Search results (note, matching line) and the (query, vault revision) they are for: big vaults are too slow to search every frame.
    hits: Vec<(usize, String)>,
    hits_for: Option<(String, u32)>,
    /// Position of a "/" whose menu was closed with Escape.
    slash_off: Option<usize>,
}

fn last_vault_file() -> Option<PathBuf> {
    app_dir().map(|d| d.join("last-vault.txt"))
}

/// Throwaway folder for the sample vault a screenshot uses.
fn shot_dir() -> PathBuf {
    std::env::temp_dir().join(format!("vault-notes-shot-{}", std::process::id()))
}

fn default_vault() -> PathBuf {
    if let Some(p) = last_vault_file().and_then(|f| std::fs::read_to_string(f).ok()) {
        let p = PathBuf::from(p.trim());
        if p.is_dir() {
            return p;
        }
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| ".".into());
    home.join("Documents").join("Vault Notes")
}

impl App {
    fn new(screenshot: Option<PathBuf>) -> Self {
        // Screenshots use a throwaway sample vault and default settings, so a check never captures the person's notes.
        let root = if screenshot.is_some() {
            let d = shot_dir().join("Sample vault");
            let _ = std::fs::remove_dir_all(&d);
            d
        } else {
            default_vault()
        };
        let set = if screenshot.is_some() { Settings::default() } else { Settings::load() };
        let mut app = Self {
            vault: Vault { root: root.clone(), notes: Vec::new(), files: Vec::new(), folders: Vec::new(), rev: 0 },
            set,
            current: None,
            tabs: vec![Tab::Home],
            active: 0,
            history: Vec::new(),
            hist_pos: 0,
            side: Side::Explorer,
            left_open: true,
            editing: false,
            loc: Loc::Folder(String::new()),
            back: Vec::new(),
            fwd: Vec::new(),
            highlight: None,
            search: String::new(),
            collapsed: Vec::new(),
            home_query: String::new(),
            rename: String::new(),
            vault_input: root.display().to_string(),
            status: String::new(),
            dirty_since: None,
            palette: None,
            slash: None,
            templates: false,
            workspaces: None,
            settings: None,
            brush: None,
            hide_cursor: false,
            screenshot,
            frames: 0,
            shot: Arc::new(Mutex::new(None)),
            shot_requested: false,
            styled: None,
            side_w: 300.0,
            icon_map: HashMap::new(),
            vault_widths: HashMap::new(),
            hits: Vec::new(),
            hits_for: None,
            slash_off: None,
        };
        LIGHT.store(app.set.light, Ordering::Relaxed);
        app.open_vault(root);
        app
    }

    fn on(&self, plugin: &str) -> bool {
        matches!(plugin, "command-palette" | "templates" | "workspaces") || (plugins::native(plugin).is_some() && !self.set.disabled.iter().any(|d| d == plugin))
    }

    fn hidden(&self, h: usize) -> bool {
        self.on("obsidian-hider") && self.set.hide[h]
    }

    fn save_settings(&self) {
        if self.screenshot.is_none() {
            self.set.save();
        }
    }

    fn open_vault(&mut self, root: PathBuf) {
        self.flush();
        match Vault::open(root.clone()) {
            Ok(mut v) => {
                let own = !root.join(".obsidian").exists();
                if v.notes.is_empty() {
                    for (name, text) in showcase::SAMPLES {
                        let _ = v.create(name, text);
                    }
                } else if own && v.find(showcase::SHOWCASE).is_none() {
                    // Notes made by this app (not a vault of the original app) also get the showcase.
                    let _ = v.create(showcase::SHOWCASE, showcase::SHOWCASE_TEXT);
                }
                self.icon_map = plugins::sidebar_icons(&root);
                self.vault_widths = plugins::note_widths(&root);
                self.hits_for = None;
                self.vault = v;
                self.vault_input = root.display().to_string();
                self.tabs = vec![Tab::Home];
                self.active = 0;
                self.history.clear();
                self.hist_pos = 0;
                self.current = None;
                self.loc = Loc::Folder(String::new());
                self.back.clear();
                self.fwd.clear();
                // The person's vault opens "Hometab" on start; otherwise the showcase.
                let start = self.vault.find("Hometab").or_else(|| self.vault.find(showcase::SHOWCASE)).or(if self.vault.notes.is_empty() { None } else { Some(0) });
                self.select(start, false);
                self.status = format!("Opened {} notes", self.vault.notes.len());
                if self.screenshot.is_none() {
                    if let Some(f) = last_vault_file() {
                        let _ = std::fs::create_dir_all(f.parent().unwrap());
                        let _ = std::fs::write(f, root.display().to_string());
                    }
                }
            }
            Err(e) => self.status = format!("Couldn't open that folder: {e}"),
        }
    }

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
        self.slash = None;
        self.sync_current();
        if let Some(i) = self.current {
            self.vault.refresh(i);
            // shortcut: reading view lays out the whole note every frame, so huge notes open for editing; draw only visible lines if that matters.
            if self.vault.notes[i].text.len() > 300_000 {
                self.editing = true;
            }
        }
        self.rename = self.current.map(|i| self.vault.notes[i].title().to_string()).unwrap_or_default();
    }

    /// Open note `i` in the active tab or a new one; a note already open in a tab is switched to (Open Tab Settings).
    fn select(&mut self, i: Option<usize>, new_tab: bool) {
        let Some(i) = i else { return };
        let name = self.vault.notes[i].name.clone();
        let tab = Tab::Note(name.clone());
        let k = if let Some(k) = self.tabs.iter().position(|t| *t == tab).filter(|_| self.on("open-tab-settings")) {
            k
        } else if new_tab {
            self.tabs.insert(self.active + 1, tab);
            self.active + 1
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
            self.tabs.push(Tab::Home);
        }
        if self.active >= k && self.active > 0 {
            self.active -= 1;
        }
        let a = self.active;
        self.activate(a);
    }

    fn new_tab(&mut self) {
        // Home Tab replaces new empty tabs; Open Tab Settings puts them after the active one.
        let at = if self.on("open-tab-settings") { self.active + 1 } else { self.tabs.len() };
        self.tabs.insert(at, Tab::Home);
        self.home_query.clear();
        self.activate(at);
    }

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

    fn here(&self) -> String {
        match &self.loc {
            Loc::Folder(f) => f.clone(),
            Loc::Recents => String::new(),
        }
    }

    fn new_note(&mut self) {
        self.flush();
        let folder = self.here();
        let base = if folder.is_empty() { "Untitled".to_string() } else { format!("{folder}/Untitled") };
        let name = self.vault.unused_name(&base);
        match self.vault.create(&name, "") {
            Ok(i) => {
                self.select(Some(i), false);
                self.editing = true;
            }
            Err(e) => self.status = format!("Couldn't create note: {e}"),
        }
    }

    fn trash_current(&mut self) {
        let Some(i) = self.current else { return };
        self.flush();
        let name = self.vault.notes[i].name.clone();
        match self.vault.trash(i) {
            Ok(()) => {
                self.tabs.retain(|t| *t != Tab::Note(name.clone()));
                if self.tabs.is_empty() {
                    self.tabs.push(Tab::Home);
                }
                self.history.retain(|h| *h != name);
                self.hist_pos = self.history.len().saturating_sub(1);
                self.status = "Moved to .trash".into();
                let a = self.active;
                self.activate(a);
            }
            Err(e) => self.status = format!("Couldn't delete: {e}"),
        }
    }

    fn rename_current(&mut self) {
        let Some(i) = self.current else { return };
        let note = &self.vault.notes[i];
        let old = note.name.clone();
        let folder = note.folder().to_string();
        let new = if folder.is_empty() { self.rename.trim().to_string() } else { format!("{folder}/{}", self.rename.trim()) };
        if self.rename.trim().is_empty() || new == old {
            self.rename = note.title().to_string();
            return;
        }
        self.flush();
        match self.vault.rename(i, &new) {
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
                self.status = "Renamed".into();
            }
            Err(e) => self.status = format!("Couldn't rename: {e}"),
        }
        self.sync_current();
        self.rename = self.current.map(|i| self.vault.notes[i].title().to_string()).unwrap_or_default();
    }

    fn random_note(&mut self) {
        let n = self.vault.notes.len();
        if n == 0 {
            return;
        }
        let seed = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(0);
        let mut i = seed % n;
        if Some(i) == self.current && n > 1 {
            i = (i + 1) % n;
        }
        self.select(Some(i), false);
    }

    fn set_loc(&mut self, l: Loc) {
        if l != self.loc {
            self.back.push(self.loc.clone());
            self.fwd.clear();
            self.loc = l;
        }
    }

    /// Reveal Active File: show the open note's folder in the explorer and flash its row.
    fn reveal(&mut self) {
        if let Some(i) = self.current {
            let n = &self.vault.notes[i];
            let (f, name) = (n.folder().to_string(), n.name.clone());
            self.side = Side::Explorer;
            self.left_open = true;
            self.search.clear();
            self.set_loc(Loc::Folder(f));
            self.highlight = Some((name, Instant::now()));
        }
    }

    fn note_width(&self) -> f32 {
        let name = self.current.map(|i| self.vault.notes[i].name.as_str()).unwrap_or("");
        self.set.widths.iter().find(|(n, _)| n == name).map(|w| w.1).or_else(|| self.vault_widths.get(name).copied()).unwrap_or(self.set.width)
    }

    /// Run a command from the palette, the "/" menu, the ribbon or the toolbar.
    fn run(&mut self, ctx: &egui::Context, id: &str) {
        match id {
            "app:new-note" => self.new_note(),
            "app:toggle-mode" => self.editing = !self.editing,
            "app:palette" => self.palette = Some((String::new(), 0)),
            "app:random" => self.random_note(),
            "app:readable" => {
                self.set.readable = !self.set.readable;
                self.save_settings();
            }
            "app:theme" => {
                self.set.light = !self.set.light;
                LIGHT.store(self.set.light, Ordering::Relaxed);
                self.save_settings();
            }
            "app:template" => self.templates = true,
            "app:workspaces" => self.workspaces = Some(String::new()),
            "app:bionic" => {
                self.set.bionic = !self.set.bionic;
                self.save_settings();
            }
            "app:reveal" => self.reveal(),
            "app:home" => self.new_tab(),
            "app:settings" => self.settings = Some(SettingsTab::General),
            "app:delete" => self.trash_current(),
            "app:close" => {
                let a = self.active;
                self.close_tab(a);
            }
            "app:width-reset" => {
                if let Some(i) = self.current {
                    let n = self.vault.notes[i].name.clone();
                    self.set.widths.retain(|w| w.0 != n);
                    self.save_settings();
                }
            }
            "brush" => match self.brush {
                Some(b) => self.edit(ctx, b),
                None => self.status = "Format Brush: use a format button first, then the brush repeats it".into(),
            },
            other => self.edit(ctx, other),
        }
    }

    fn editor_id(&self, i: usize) -> egui::Id {
        egui::Id::unique(("editor", &self.vault.notes[i].name))
    }

    /// Apply an edit command to the open note's selection.
    fn edit(&mut self, ctx: &egui::Context, id: &str) {
        let Some(i) = self.current else {
            self.status = "Open a note first".into();
            return;
        };
        let eid = self.editor_id(i);
        let mut state = egui::text_edit::TextEditState::load(ctx, eid).unwrap_or_default();
        let len = self.vault.notes[i].text.chars().count();
        let (a, b) = state.cursor.char_range().map(|r| (r.primary.index.0, r.secondary.index.0)).unwrap_or((len, len));
        let Some((text, na, nb)) = editor::apply(id, &self.vault.notes[i].text, a.min(len), b.min(len)) else { return };
        if editor::is_wrap(id) {
            self.brush = editor::find(id).map(|c| c.id);
        }
        self.vault.notes[i].text = text;
        state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(na), CCursor::new(nb))));
        state.store(ctx, eid);
        ctx.memory_mut(|m| m.request_focus(eid));
        self.editing = true;
        self.dirty_since = Some(Instant::now());
    }

    fn insert_template(&mut self, ctx: &egui::Context, tpl: usize) {
        let title = self.current.map(|i| self.vault.notes[i].title().to_string()).unwrap_or_default();
        let now = chrono::Local::now();
        let body = self.vault.notes[tpl].text.replace("{{title}}", &title).replace("{{date}}", &now.format("%m-%d-%Y").to_string()).replace("{{time}}", &now.format("%H:%M").to_string());
        let Some(i) = self.current else { return };
        let eid = self.editor_id(i);
        let mut state = egui::text_edit::TextEditState::load(ctx, eid).unwrap_or_default();
        let text = &self.vault.notes[i].text;
        let at = state.cursor.char_range().map(|r| r.primary.index.0).unwrap_or(text.chars().count()).min(text.chars().count());
        let byte = char_byte(text, at);
        self.vault.notes[i].text.insert_str(byte, &body);
        let end = at + body.chars().count();
        state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(end))));
        state.store(ctx, eid);
        self.editing = true;
        self.dirty_since = Some(Instant::now());
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let keys = ctx.input_mut(|i| [egui::Key::N, egui::Key::P, egui::Key::E, egui::Key::W, egui::Key::T, egui::Key::B, egui::Key::I].map(|k| i.consume_key(egui::Modifiers::COMMAND, k)));
        if keys[0] {
            self.new_note();
        }
        if keys[1] {
            self.palette = Some((String::new(), 0));
        }
        if keys[2] && self.current.is_some() {
            self.editing = !self.editing;
        }
        if keys[3] {
            let a = self.active;
            self.close_tab(a);
        }
        if keys[4] {
            self.new_tab();
        }
        if keys[5] && self.editing {
            self.edit(ctx, "bold");
        }
        if keys[6] && self.editing {
            self.edit(ctx, "italic");
        }
    }

    // ------------------------------------------------------------ note body

    fn note_body(&mut self, ui: &mut egui::Ui, i: usize) {
        let p = pal();
        let avail = ui.available_width();
        let width = if !self.set.readable {
            avail - 60.0
        } else if self.on("custom-note-width") {
            (avail * self.note_width() / 100.0).clamp(280.0_f32.min(avail - 40.0), avail - 40.0)
        } else {
            700.0_f32.min(avail - 40.0)
        };
        let pad = ((avail - width) / 2.0).max(0.0);
        egui::ScrollArea::vertical().id_salt(("note", &self.vault.notes[i].name)).auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.add_space(24.0);
                    if !self.hidden(H_TITLE) {
                        let r = ui.add(egui::TextEdit::singleline(&mut self.rename).font(bold(26.0)).margin(egui::Margin::ZERO).frame(egui::Frame::NONE).desired_width(width).text_color(p.text));
                        if r.lost_focus() {
                            self.rename_current();
                        }
                        ui.add_space(10.0);
                    }
                    if self.editing {
                        self.editor(ui, i);
                    } else {
                        self.reader(ui, i);
                    }
                    ui.add_space(80.0);
                });
            });
        });
    }

    /// Take the typed "/query" out of the note, then run the picked command at that spot.
    fn accept_slash(&mut self, ctx: &egui::Context, i: usize, k: usize) {
        let Some(s) = self.slash.take() else { return };
        let Some(cmd) = find_commands(&s.query).get(k).copied() else { return };
        let eid = self.editor_id(i);
        let text = &mut self.vault.notes[i].text;
        let (ba, bb) = (char_byte(text, s.start), char_byte(text, s.start + s.query.chars().count() + 1));
        text.replace_range(ba..bb, "");
        let mut st = egui::text_edit::TextEditState::load(ctx, eid).unwrap_or_default();
        st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(s.start))));
        st.store(ctx, eid);
        ctx.memory_mut(|m| m.request_focus(eid));
        self.dirty_since = Some(Instant::now());
        self.run(ctx, cmd.id);
        ctx.request_repaint();
    }

    fn editor(&mut self, ui: &mut egui::Ui, i: usize) {
        let ctx = ui.ctx().clone();
        let eid = self.editor_id(i);
        let focused = ctx.memory(|m| m.has_focus(eid));
        // "/" menu keys go to the menu, not the text.
        let mut pick: Option<usize> = None;
        if let Some(s) = &mut self.slash {
            let (up, down, enter, esc) = ctx.input_mut(|inp| {
                (inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp), inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown), inp.consume_key(egui::Modifiers::NONE, egui::Key::Enter) || inp.consume_key(egui::Modifiers::NONE, egui::Key::Tab), inp.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            });
            let n = find_commands(&s.query).len();
            if down && n > 0 {
                s.sel = (s.sel + 1) % n;
            }
            if up && n > 0 {
                s.sel = (s.sel + n - 1) % n;
            }
            if enter && n > 0 {
                pick = Some(s.sel.min(n - 1));
            }
            if esc {
                self.slash_off = self.slash.take().map(|s| s.start);
            }
        }
        // URL into selection: pasting a link over selected text makes [text](link).
        if focused && self.on("url-into-selection") {
            let range = egui::text_edit::TextEditState::load(&ctx, eid).and_then(|s| s.cursor.char_range()).map(|r| (r.primary.index.0.min(r.secondary.index.0), r.primary.index.0.max(r.secondary.index.0)));
            if let Some((a, b)) = range.filter(|(a, b)| a != b) {
                let url = ctx.input_mut(|inp| {
                    let pos = inp.events.iter().position(|e| matches!(e, egui::Event::Paste(s) if s.trim().starts_with("http") && !s.trim().contains(' ')));
                    pos.map(|k| match inp.events.remove(k) {
                        egui::Event::Paste(s) => s.trim().to_string(),
                        _ => String::new(),
                    })
                });
                if let Some(url) = url {
                    let text = &mut self.vault.notes[i].text;
                    let (ba, bb) = (char_byte(text, a), char_byte(text, b));
                    let link = format!("[{}]({url})", &text[ba..bb]);
                    text.replace_range(ba..bb, &link);
                    let mut st = egui::text_edit::TextEditState::load(&ctx, eid).unwrap_or_default();
                    st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(a + link.chars().count()))));
                    st.store(&ctx, eid);
                    self.dirty_since = Some(Instant::now());
                }
            }
        }
        // Cursor Goaway: hide the pointer while typing.
        if self.on("cursor-goaway") {
            let (typed, moved) = ctx.input(|inp| (inp.events.iter().any(|e| matches!(e, egui::Event::Text(_))), inp.pointer.delta() != Vec2::ZERO));
            if typed && focused {
                self.hide_cursor = true;
            }
            if moved {
                self.hide_cursor = false;
            }
        }
        let selected = egui::text_edit::TextEditState::load(&ctx, eid).and_then(|s| s.cursor.char_range()).filter(|r| r.primary != r.secondary);
        let mut out = egui::TextEdit::multiline(&mut self.vault.notes[i].text).id(eid).font(FontId::proportional(16.0)).frame(egui::Frame::NONE).desired_width(f32::INFINITY).desired_rows(24).lock_focus(true).show(ui);
        if out.response.changed() {
            self.dirty_since = Some(Instant::now());
        }
        // Commander: editor right-click menu. A right-click keeps the selection the menu is meant for.
        if selected.is_some() && ctx.input(|inp| inp.pointer.button_pressed(egui::PointerButton::Secondary)) {
            out.state.cursor.set_char_range(selected);
            out.state.clone().store(&ctx, eid);
        }
        let mut menu_cmd: Option<&'static str> = None;
        out.response.response.context_menu(|ui| {
            for id in ["list-table", "bold", "italic", "table"] {
                let c = editor::find(id).unwrap();
                if ui.button(c.name.trim_start_matches("Editing Toolbar: ")).clicked() {
                    menu_cmd = Some(c.id);
                    ui.close();
                }
            }
        });
        if let Some(c) = menu_cmd {
            self.edit(&ctx, c);
            return;
        }
        // Find a "/query" right before the cursor (at line start or after a space).
        let cursor = out.cursor_range.filter(|r| r.primary == r.secondary).map(|r| r.primary.index.0);
        let text = &self.vault.notes[i].text;
        self.slash = match (cursor, out.response.has_focus()) {
            (Some(c), true) => {
                let before: String = text.chars().take(c).collect();
                let line = before.rsplit('\n').next().unwrap_or("");
                line.rfind('/').and_then(|k| {
                    let q = &line[k + 1..];
                    let ok = (k == 0 || line[..k].ends_with(' ') || line[..k].ends_with('\t')) && !q.contains(' ') && q.chars().count() <= 30;
                    ok.then(|| {
                        let start = c - q.chars().count() - 1;
                        let at = out.galley_pos + out.galley.pos_from_cursor(CCursor::new(c)).left_bottom().to_vec2();
                        let old = self.slash.as_ref();
                        let sel = old.filter(|s| s.start == start && s.query == q).map(|s| s.sel).unwrap_or(0);
                        Slash { start, query: q.to_string(), sel, at, rect: old.map(|s| s.rect).unwrap_or(Rect::NOTHING) }
                    })
                })
            }
            // Pressing the mouse on the menu takes the focus off the note; the menu must outlive that to be clicked.
            _ => self.slash.take().filter(|s| ctx.pointer_latest_pos().is_some_and(|q| s.rect.contains(q))),
        };
        if self.slash_off.is_some() && self.slash.as_ref().map(|s| s.start) == self.slash_off {
            self.slash = None;
        } else {
            self.slash_off = None;
        }
        let Some(s) = &self.slash else { return };
        let matches = find_commands(&s.query);
        let p = pal();
        let mut clicked = pick;
        let menu = egui::Area::new(egui::Id::unique("slash")).fixed_pos(s.at + Vec2::new(0.0, 4.0)).order(egui::Order::Foreground).show(&ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(320.0);
                if matches.is_empty() {
                    ui.label(RichText::new("No commands found.").color(p.faint));
                }
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for (k, c) in matches.iter().enumerate() {
                        let r = command_row(ui, c, k == s.sel, &p);
                        if k == s.sel {
                            r.scroll_to_me(None);
                        }
                        if r.clicked() {
                            clicked = Some(k);
                        }
                    }
                });
            });
        });
        if let Some(s) = &mut self.slash {
            s.rect = menu.response.rect;
        }
        // Last thing this frame: the text box must be drawn every frame to keep the keyboard, and the command may change which note `i` is.
        if let Some(k) = clicked {
            self.accept_slash(&ctx, i, k);
        }
    }

    fn reader(&mut self, ui: &mut egui::Ui, i: usize) {
        let text = self.vault.notes[i].text.clone();
        let mut clicked: Option<String> = None;
        let mut toggle: Option<usize> = None;
        let opts = markdown::Md { size: 16.0, bionic: self.set.bionic && self.on("bionic-reading"), icons: self.on("obsidian-icon-shortcodes"), plugins: true };
        markdown::render(ui, &text, &opts, &mut clicked, &mut toggle);
        if text.trim().is_empty() {
            ui.label(RichText::new("This note is empty. Click the pencil (or Ctrl+E) to write.").color(pal().faint));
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

    /// Home Tab: a logo, a search box over every note and a few shortcuts.
    fn home(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let mut open = None;
        let mut run = None;
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.18).max(20.0));
            let (r, _) = ui.allocate_exact_size(Vec2::splat(96.0), egui::Sense::hover());
            icons::paint(ui.painter(), r, "martini", ACCENT);
            ui.add_space(18.0);
            let w = 520.0_f32.min(ui.available_width() - 40.0);
            egui::Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).corner_radius(8.0).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.set_width(w);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
                    icons::paint(ui.painter(), r, "search", p.faint);
                    ui.add(egui::TextEdit::singleline(&mut self.home_query).hint_text("Type to start search...").frame(egui::Frame::NONE).font(FontId::proportional(16.0)).desired_width(f32::INFINITY));
                });
            });
            let q = self.home_query.trim().to_lowercase();
            if !q.is_empty() {
                let hits: Vec<usize> = (0..self.vault.notes.len()).filter(|&i| self.vault.notes[i].name.to_lowercase().contains(&q)).take(20).collect();
                ui.add_space(4.0);
                egui::Frame::new().fill(p.panel).corner_radius(8.0).inner_margin(6.0).show(ui, |ui| {
                    ui.set_width(w);
                    for &i in &hits {
                        let n = &self.vault.notes[i];
                        if ui.add(egui::Button::new(RichText::new(n.title()).color(p.text)).frame(false)).clicked() {
                            open = Some(i);
                        }
                        if !n.folder().is_empty() {
                            ui.label(RichText::new(n.folder()).size(11.0).color(p.faint));
                        }
                    }
                    if hits.is_empty() {
                        ui.label(RichText::new("No notes found").color(p.faint));
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        open = open.or(hits.first().copied());
                    }
                });
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 340.0).max(0.0) / 2.0);
                for (icon, label, cmd) in [("square-pen", "New note", "app:new-note"), ("dice", "Random note", "app:random"), ("terminal", "Commands", "app:palette")] {
                    let r = ui.add(egui::Button::new(RichText::new(format!("      {label}")).color(p.muted)).min_size(Vec2::new(108.0, 30.0)));
                    icons::paint(ui.painter(), Rect::from_center_size(r.rect.left_center() + Vec2::new(16.0, 0.0), Vec2::splat(14.0)), icon, p.muted);
                    if r.clicked() {
                        run = Some(cmd);
                    }
                }
            });
        });
        if let Some(i) = open {
            self.home_query.clear();
            self.select(Some(i), false);
        }
        if let Some(c) = run {
            let ctx = ui.ctx().clone();
            self.run(&ctx, c);
        }
    }

    // ------------------------------------------------------------ dialogs

    fn command_palette(&mut self, ctx: &egui::Context) {
        let Some((mut q, mut sel)) = self.palette.take() else { return };
        let p = pal();
        let mut keep = true;
        let mut pick: Option<&'static str> = None;
        let matches = find_commands(&q);
        let (up, down, enter, esc) = ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown), i.consume_key(egui::Modifiers::NONE, egui::Key::Enter), i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)));
        if !matches.is_empty() {
            if down {
                sel = (sel + 1) % matches.len();
            }
            if up {
                sel = (sel + matches.len() - 1) % matches.len();
            }
            sel = sel.min(matches.len() - 1);
            if enter {
                pick = Some(matches[sel].id);
            }
        }
        if esc {
            keep = false;
        }
        egui::Window::new("Command palette").title_bar(false).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).fixed_size([560.0, 380.0]).show(ctx, |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut q).hint_text("Select a command...").desired_width(f32::INFINITY).font(FontId::proportional(16.0)));
            r.request_focus();
            if r.changed() {
                sel = 0;
            }
            line(ui, p.border);
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for (k, c) in matches.iter().enumerate() {
                    let row = command_row(ui, c, k == sel, &p);
                    if k == sel && (up || down) {
                        row.scroll_to_me(None);
                    }
                    if row.clicked() {
                        pick = Some(c.id);
                    }
                }
            });
            ui.label(RichText::new("↑↓ to navigate    ↵ to use    esc to dismiss").small().color(p.faint));
        });
        if let Some(id) = pick {
            self.run(ctx, id);
            keep = false;
        }
        if keep && self.palette.is_none() {
            self.palette = Some((q, sel));
        }
    }

    fn template_picker(&mut self, ctx: &egui::Context) {
        if !self.templates {
            return;
        }
        let p = pal();
        let mut open = true;
        let mut pick = None;
        let folder = self.set.template_folder.trim().trim_matches('/').to_string();
        let mut new_folder = None;
        egui::Window::new("Insert template").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 90.0]).fixed_size([440.0, 300.0]).show(ctx, |ui| {
            if folder.is_empty() {
                ui.label(RichText::new("Template folder location isn't set.").color(p.text));
                ui.label(RichText::new("Pick the folder that holds your templates:").color(p.muted));
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    for f in &self.vault.folders {
                        if ui.button(f).clicked() {
                            new_folder = Some(f.clone());
                        }
                    }
                });
                return;
            }
            let list: Vec<usize> = (0..self.vault.notes.len()).filter(|&i| self.vault.notes[i].name.starts_with(&format!("{folder}/"))).collect();
            if list.is_empty() {
                ui.label(RichText::new(format!("No templates in \"{folder}\".")).color(p.faint));
            }
            for i in list {
                if ui.button(self.vault.notes[i].title()).clicked() {
                    pick = Some(i);
                }
            }
            ui.add_space(6.0);
            if ui.small_button("Change folder").clicked() {
                new_folder = Some(String::new());
            }
        });
        if let Some(f) = new_folder {
            self.set.template_folder = f;
            self.save_settings();
        }
        if let Some(t) = pick {
            if self.current.is_some() {
                self.insert_template(ctx, t);
            } else {
                self.status = "Open a note first".into();
            }
            open = false;
        }
        self.templates = open;
    }

    fn workspace_manager(&mut self, ctx: &egui::Context) {
        let Some(mut name) = self.workspaces.take() else { return };
        let p = pal();
        let mut open = true;
        let mut load = None;
        let mut delete = None;
        let mut save = false;
        egui::Window::new("Manage workspace layouts").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 90.0]).fixed_size([440.0, 300.0]).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut name).hint_text("Name of workspace layout").desired_width(300.0));
                save = ui.button("Save").clicked() && !name.trim().is_empty();
            });
            line(ui, p.border);
            if self.set.workspaces.is_empty() {
                ui.label(RichText::new("No saved layouts. Saving keeps the open tabs.").color(p.faint));
            }
            for (k, (n, tabs)) in self.set.workspaces.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.button(RichText::new(n).strong()).clicked() {
                        load = Some(k);
                    }
                    ui.label(RichText::new(plural(tabs.len(), "tab")).small().color(p.faint));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icons::button(ui, "x", "Delete", 20.0, p.muted, p.hover, false).clicked() {
                            delete = Some(k);
                        }
                    });
                });
            }
        });
        if save {
            let tabs: Vec<String> = self.tabs.iter().filter_map(|t| if let Tab::Note(n) = t { Some(n.clone()) } else { None }).collect();
            self.set.workspaces.retain(|w| w.0 != name.trim());
            self.set.workspaces.push((name.trim().to_string(), tabs));
            self.save_settings();
            name.clear();
        }
        if let Some(k) = load {
            let tabs: Vec<Tab> = self.set.workspaces[k].1.iter().filter(|n| self.vault.find(n).is_some()).map(|n| Tab::Note(n.clone())).collect();
            self.tabs = if tabs.is_empty() { vec![Tab::Home] } else { tabs };
            self.activate(0);
            open = false;
        }
        if let Some(k) = delete {
            self.set.workspaces.remove(k);
            self.save_settings();
        }
        if open {
            self.workspaces = Some(name);
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(mut tab) = self.settings else { return };
        let p = pal();
        let mut open = true;
        let mut go = false;
        let mut changed = false;
        egui::Window::new("Settings").open(&mut open).collapsible(false).default_size([720.0, 520.0]).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(150.0);
                    for (t, label) in [(SettingsTab::General, "General"), (SettingsTab::Plugins, "Community plugins"), (SettingsTab::Hider, "Hider"), (SettingsTab::Commander, "Commander"), (SettingsTab::Toolbar, "Editing Toolbar"), (SettingsTab::Width, "Custom Note Width"), (SettingsTab::Templates, "Templates")] {
                        if ui.selectable_label(tab == t, label).clicked() {
                            tab = t;
                        }
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical().id_salt("settings").max_height(480.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match tab {
                            SettingsTab::General => {
                                ui.label(RichText::new("Vault folder").strong());
                                ui.horizontal(|ui| {
                                    let r = ui.add(egui::TextEdit::singleline(&mut self.vault_input).desired_width(ui.available_width() - 70.0));
                                    go = ui.button("Open").clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                                });
                                ui.label(RichText::new("Any folder of Markdown files works, including a vault made with the original app. Settings stay in this app's own folder.").small().color(p.muted));
                                ui.add_space(8.0);
                                changed |= ui.checkbox(&mut self.set.light, "Light mode").changed();
                                changed |= ui.checkbox(&mut self.set.readable, "Readable line length").changed();
                                changed |= ui.checkbox(&mut self.set.bionic, "Bionic reading in reading view").changed();
                            }
                            SettingsTab::Plugins => {
                                ui.label(RichText::new("Plugins this app runs natively. Switch one off to turn its feature off.").small().color(p.muted));
                                ui.add_space(6.0);
                                for pl in &plugins::installed(&self.vault.root) {
                                    let native = plugins::native(&pl.id);
                                    egui::Frame::new().fill(p.bg).inner_margin(8.0).corner_radius(4.0).show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(&pl.name).strong());
                                            if !pl.version.is_empty() {
                                                ui.label(RichText::new(format!("v{}  {}", pl.version, pl.author)).small().color(p.muted));
                                            }
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if native.is_some() {
                                                    let mut on = !self.set.disabled.contains(&pl.id);
                                                    if ui.checkbox(&mut on, "").changed() {
                                                        self.set.disabled.retain(|d| d != &pl.id);
                                                        if !on {
                                                            self.set.disabled.push(pl.id.clone());
                                                        }
                                                        changed = true;
                                                    }
                                                } else {
                                                    ui.label(RichText::new("No version for this app yet").small().color(p.faint));
                                                }
                                            });
                                        });
                                        ui.label(RichText::new(native.unwrap_or(&pl.description)).small().color(if native.is_some() { p.text } else { p.muted }));
                                    });
                                    ui.add_space(4.0);
                                }
                            }
                            SettingsTab::Hider => {
                                if !self.on("obsidian-hider") {
                                    ui.label(RichText::new("Hider is switched off under Community plugins.").color(p.faint));
                                }
                                for (k, (_, label)) in HIDER.iter().enumerate() {
                                    changed |= ui.checkbox(&mut self.set.hide[k], *label).changed();
                                }
                            }
                            SettingsTab::Commander => {
                                ui.label(RichText::new("Left ribbon").strong());
                                for (cmd, _) in RIBBON {
                                    let c = editor::find(cmd).unwrap();
                                    let mut shown = !self.set.ribbon_hidden.iter().any(|h| h == cmd);
                                    if ui.checkbox(&mut shown, c.name).changed() {
                                        self.set.ribbon_hidden.retain(|h| h != cmd);
                                        if !shown {
                                            self.set.ribbon_hidden.push(cmd.to_string());
                                        }
                                        changed = true;
                                    }
                                }
                                ui.add_space(8.0);
                                ui.label(RichText::new("Editor menu").strong());
                                ui.label(RichText::new("Right-click while editing: List to Table, Bold, Italic, Insert table.").color(p.muted));
                            }
                            SettingsTab::Toolbar => {
                                changed |= ui.checkbox(&mut self.set.toolbar, "Show the toolbar at the top of notes").changed();
                                ui.label(RichText::new(format!("Font color {}   Background color {}", editor::FONT_COLOR, editor::BG_COLOR)).small().color(p.muted));
                            }
                            SettingsTab::Width => {
                                ui.label("Default note width (% of the editor)");
                                changed |= ui.add(egui::Slider::new(&mut self.set.width, 10.0..=100.0).suffix("%")).changed();
                                ui.label(RichText::new(format!("{} with their own width; use the status bar slider to change a note's width.", plural(self.set.widths.len(), "note"))).small().color(p.muted));
                            }
                            SettingsTab::Templates => {
                                ui.label("Template folder location");
                                changed |= ui.text_edit_singleline(&mut self.set.template_folder).changed();
                                ui.label(RichText::new("{{title}}, {{date}} (MM-DD-YYYY) and {{time}} are filled in when inserting.").small().color(p.muted));
                            }
                        }
                    });
                });
            });
        });
        if changed {
            LIGHT.store(self.set.light, Ordering::Relaxed);
            self.save_settings();
        }
        if go {
            self.open_vault(PathBuf::from(self.vault_input.trim()));
        }
        self.settings = open.then_some(tab);
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        let Some(i) = self.current else { return };
        let p = pal();
        let name = self.vault.notes[i].name.clone();
        let mut w = self.note_width();
        let mut changed = false;
        egui::Area::new(egui::Id::unique("status")).anchor(egui::Align2::RIGHT_BOTTOM, [0.0, 0.0]).show(ctx, |ui| {
            egui::Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).corner_radius(egui::CornerRadius { nw: 6, ..Default::default() }).inner_margin(egui::Margin::symmetric(10, 3)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if self.dirty_since.is_some() {
                        ui.label(RichText::new("Saving…").size(12.0).color(p.faint));
                    }
                    if self.on("custom-note-width") && self.set.readable {
                        ui.spacing_mut().slider_width = 85.0;
                        changed = ui.add(egui::Slider::new(&mut w, 10.0..=100.0).show_value(false)).changed();
                        changed |= ui.add(egui::DragValue::new(&mut w).range(10.0..=100.0).max_decimals(0)).changed();
                        ui.label(RichText::new("%").size(12.0).color(p.muted));
                        ui.add_space(8.0);
                    }
                    let (icon, label) = if self.editing { ("pencil-line", "Editing: click to read") } else { ("book-open", "Reading: click to edit") };
                    if icons::button(ui, icon, label, 24.0, p.muted, p.hover, false).clicked() {
                        self.editing = !self.editing;
                    }
                });
            });
        });
        if changed {
            self.set.widths.retain(|x| x.0 != name);
            self.set.widths.push((name, w.round()));
            self.save_settings();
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
            let _ = std::fs::remove_dir_all(shot_dir());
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
        self.draw(ui);
    }

    fn on_exit(&mut self) {
        self.flush();
    }
}

impl App {
    /// One frame of the whole window (apart from eframe, so tests can run it without one).
    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let key = (self.set.light, self.hidden(H_SCROLL));
        if self.styled != Some(key) {
            style(&ctx, key.1);
            self.styled = Some(key);
        }
        NO_TIPS.store(self.hidden(H_TIPS), Ordering::Relaxed);
        let p = pal();
        self.sync_current();
        self.shortcuts(&ctx);
        self.sync_current();
        if self.hide_cursor {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }

        let (panel, bg) = (egui::Frame::new().fill(p.panel), egui::Frame::new().fill(p.bg));
        egui::Panel::top("top").exact_size(40.0).frame(panel).show(ui, |ui| self.top_row(ui));
        egui::Panel::left("ribbon").exact_size(44.0).resizable(false).frame(panel).show(ui, |ui| self.ribbon(ui));
        if self.left_open {
            // The original's sidebar takes about a fifth of the window.
            let width = (ctx.content_rect().width() * 0.19).clamp(280.0, 490.0);
            self.side_w = egui::Panel::left("sidebar").default_size(width).min_size(220.0).frame(bg).show(ui, |ui| self.sidebar(ui)).response.rect.width();
        }
        egui::Panel::top("header").exact_size(38.0).show_separator_line(false).frame(bg).show(ui, |ui| self.view_header(ui));
        if self.current.is_some() && self.on("editing-toolbar") && self.set.toolbar {
            egui::Panel::top("toolbar").exact_size(38.0).show_separator_line(false).frame(bg).show(ui, |ui| self.toolbar(ui));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| match self.current {
            Some(i) => self.note_body(ui, i),
            None => self.home(ui),
        });
        if !self.hidden(H_STATUS) {
            self.status_bar(&ctx);
        }
        if !self.status.is_empty() && self.screenshot.is_none() {
            egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::RIGHT_TOP, [-16.0, 90.0]).interactable(false).show(&ctx, |ui| {
                ui.label(RichText::new(&self.status).size(12.0).color(p.faint));
            });
        }
        self.command_palette(&ctx);
        self.template_picker(&ctx);
        self.workspace_manager(&ctx);
        self.settings_window(&ctx);
        self.take_screenshot(&ctx);
    }
}

// ---------------------------------------------------------------- small UI pieces

fn line(ui: &mut egui::Ui, c: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, c));
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

fn command_row(ui: &mut egui::Ui, c: &editor::Cmd, sel: bool, p: &Pal) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(200.0), 28.0), egui::Sense::click());
    if sel || resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, p.hover);
    }
    icons::paint(ui.painter(), Rect::from_center_size(rect.left_center() + Vec2::new(14.0, 0.0), Vec2::splat(15.0)), c.icon, p.muted);
    ui.painter().text(rect.left_center() + Vec2::new(30.0, 0.0), egui::Align2::LEFT_CENTER, c.name, FontId::proportional(13.5), p.text);
    resp
}

fn find_commands(q: &str) -> Vec<&'static editor::Cmd> {
    let q = q.to_lowercase();
    let mut found: Vec<_> = editor::COMMANDS.iter().filter(|c| fuzzy(&c.name.to_lowercase(), &q)).collect();
    found.sort_by_key(|c| !c.name.to_lowercase().contains(&q)); // exact words before loose matches
    found
}

/// Every letter of `q` appears in `s` in order (the palette's loose matching).
fn fuzzy(s: &str, q: &str) -> bool {
    let mut it = s.chars();
    q.chars().filter(|c| !c.is_whitespace()).all(|c| it.any(|x| x == c))
}

fn char_byte(s: &str, ch: usize) -> usize {
    s.char_indices().nth(ch).map(|(b, _)| b).unwrap_or(s.len())
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { s.chars().take(max).collect::<String>() + "…" }
}

fn local(t: SystemTime) -> chrono::DateTime<chrono::Local> {
    chrono::DateTime::<chrono::Local>::from(t)
}

/// Mobile Explorer's date: time today, "Yesterday", weekday this week, else "Dec 3" (with the year if older).
fn short_date(t: SystemTime) -> String {
    let d = local(t);
    let now = chrono::Local::now();
    let days = (now.date_naive() - d.date_naive()).num_days();
    let same_year = d.format("%Y").to_string() == now.format("%Y").to_string();
    match days {
        i64::MIN..=0 => d.format("%-I:%M %p").to_string(),
        1 => "Yesterday".into(),
        2..=6 => d.format("%A").to_string(),
        _ if same_year => d.format("%b %-d").to_string(),
        _ => d.format("%b %-d, %Y").to_string(),
    }
}

fn full_date(t: SystemTime) -> String {
    local(t).format("%Y-%m-%d %H:%M").to_string()
}

/// Recents groups: Today, Yesterday, Previous 7 Days, Previous 30 Days, then month names, then years.
fn time_group(t: SystemTime) -> String {
    let d = local(t);
    let now = chrono::Local::now();
    let days = (now.date_naive() - d.date_naive()).num_days();
    let same_year = d.format("%Y").to_string() == now.format("%Y").to_string();
    match days {
        i64::MIN..=0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=7 => "Previous 7 Days".into(),
        8..=30 => "Previous 30 Days".into(),
        _ if same_year => d.format("%B").to_string(),
        _ => d.format("%Y").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_matching_and_counts() {
        assert!(fuzzy("editing toolbar: toggle bold", "tbold"));
        assert!(!fuzzy("bold", "x"));
        assert_eq!(plural(1, "note"), "1 note");
        assert_eq!(plural(3, "folder"), "3 folders");
        assert_eq!(char_byte("héllo", 2), 3);
    }

    /// Drives the real window without a screen: types, clicks and checks what lands in the note.
    #[test]
    fn using_the_window() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 860.0)));
            let mut out = ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| app.draw(ui));
            out.textures_delta.clear();
        };
        let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let click = |pos, button, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE };
        let left = egui::PointerButton::Primary;
        frame(&mut app, vec![]);
        assert_eq!(app.vault.notes[app.current.unwrap()].name, showcase::SHOWCASE);

        // Typing "/toggle bold" and Enter runs the command.
        app.new_note();
        let i = app.current.unwrap();
        ctx.memory_mut(|m| m.request_focus(app.editor_id(i)));
        frame(&mut app, vec![]);
        frame(&mut app, vec![egui::Event::Text("/bold".into())]);
        assert!(app.slash.is_some());
        frame(&mut app, vec![key(egui::Key::Enter)]);
        assert_eq!(app.vault.notes[i].text, "****");

        // Escape closes the menu and leaves the text; clicking a row with the mouse works too.
        app.vault.notes[i].text.clear();
        frame(&mut app, vec![egui::Event::Text("/italic".into())]);
        frame(&mut app, vec![key(egui::Key::Escape)]);
        frame(&mut app, vec![]);
        assert!(app.slash.is_none());
        assert_eq!(app.vault.notes[i].text, "/italic");
        ctx.memory_mut(|m| m.request_focus(app.editor_id(i)));
        app.vault.notes[i].text.clear();
        frame(&mut app, vec![]);
        frame(&mut app, vec![egui::Event::Text("/toggle italics".replace(' ', "").into())]);
        frame(&mut app, vec![]);
        let row = app.slash.as_ref().unwrap().rect.left_top() + Vec2::new(60.0, 20.0);
        frame(&mut app, vec![egui::Event::PointerMoved(row)]);
        frame(&mut app, vec![click(row, left, true)]);
        frame(&mut app, vec![click(row, left, false)]);
        assert_eq!(app.vault.notes[i].text, "**");

        // A right-click keeps the selection for the menu.
        app.vault.notes[i].text = "- a\n- b".into();
        let eid = app.editor_id(i);
        let mut st = egui::text_edit::TextEditState::load(&ctx, eid).unwrap();
        st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(7))));
        st.store(&ctx, eid);
        frame(&mut app, vec![]);
        let at = ctx.read_response(eid).unwrap().rect.left_top() + Vec2::new(8.0, 8.0);
        frame(&mut app, vec![egui::Event::PointerMoved(at)]);
        frame(&mut app, vec![click(at, egui::PointerButton::Secondary, true)]);
        frame(&mut app, vec![click(at, egui::PointerButton::Secondary, false)]);
        app.edit(&ctx, "list-table");
        assert_eq!(app.vault.notes[i].text, "| a |\n| --- |\n| b |");

        // Search finds text inside notes; every dialog, tab and settings page draws.
        app.search = "tomatoes".into();
        frame(&mut app, vec![]);
        assert_eq!(app.hits.len(), 1);
        app.search.clear();
        app.side = Side::Files;
        for loc in [Loc::Recents, Loc::Folder("Projects".into())] {
            app.side = if loc == Loc::Recents { Side::Files } else { Side::Explorer };
            frame(&mut app, vec![]);
            app.side = Side::Explorer;
            app.loc = loc;
            frame(&mut app, vec![]);
        }
        for tab in [SettingsTab::General, SettingsTab::Plugins, SettingsTab::Hider, SettingsTab::Commander, SettingsTab::Toolbar, SettingsTab::Width, SettingsTab::Templates] {
            app.settings = Some(tab);
            frame(&mut app, vec![]);
        }
        app.settings = None;
        for c in editor::COMMANDS {
            app.run(&ctx, c.id);
            frame(&mut app, vec![]);
        }
        app.set.hide = [true; 8];
        frame(&mut app, vec![]);
    }
}

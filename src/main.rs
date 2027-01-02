#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window behind the app
//! Celadon: a local Markdown notes app laid out like the person's vault: a drill-down explorer with search,
//! an editing toolbar, "/" commands, a command palette, graph code blocks and their plugins' features.

#[cfg(target_os = "android")]
mod android;
mod backup;
mod blocks;
mod blur;
mod boards;
mod canvas;
mod chrome;
mod editor;
mod files;
mod graphs;
mod icons;
mod ink;
mod markdown;
mod marks;
mod math;
mod note;
mod pictures;
mod player;
mod media;
mod plugins;
mod sankey;
mod settings;
mod showcase;
mod toolbar;
mod typeface;
mod vault;
mod warframe;
mod yaml;

use eframe::egui::{self, text::CCursor, text_selection::CCursorRange, Color32, FontFamily, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use std::collections::HashMap;
use std::path::PathBuf;
use settings::{app_dir, in_folders, Page, Settings, F};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use vault::Vault;

pub const DEFAULT_ACCENT: [u8; 3] = [138, 92, 245];
const SCREENSHOT_FRAMES: u64 = 120;
const COULD_NOT_SAVE: &str = "Couldn't save";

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
static ACCENT: AtomicU32 = AtomicU32::new(0);

pub fn accent() -> Color32 {
    let [_, r, g, b] = ACCENT.load(Ordering::Relaxed).to_be_bytes();
    Color32::from_rgb(r, g, b)
}

pub fn pal() -> Pal {
    if LIGHT.load(Ordering::Relaxed) {
        Pal { bg: Color32::WHITE, panel: Color32::from_gray(246), border: Color32::from_gray(224), hover: Color32::from_gray(232), text: Color32::from_gray(34), muted: Color32::from_gray(92), faint: Color32::from_gray(160) }
    } else {
        Pal { bg: Color32::from_gray(28), panel: Color32::from_gray(40), border: Color32::from_gray(54), hover: Color32::from_gray(52), text: Color32::from_gray(218), muted: Color32::from_gray(153), faint: Color32::from_gray(102) }
    }
}

#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result {
    start(Default::default())
}

fn start(mut options: eframe::NativeOptions) -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let screenshot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1)).map(PathBuf::from);

    // One app at a time: each saves all settings, so two would undo each other's. (Held until the app ends.)
    let lock = app_dir().filter(|_| screenshot.is_none()).and_then(|d| {
        std::fs::create_dir_all(&d).ok()?;
        std::fs::File::create(d.join("running.lock")).ok()
    });
    if lock.as_ref().is_some_and(|l| matches!(l.try_lock(), Err(std::fs::TryLockError::WouldBlock))) {
        #[cfg(windows)]
        show_running();
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default().with_title("Celadon").with_inner_size([1440.0, 860.0]).with_min_inner_size([640.0, 400.0]);
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    options.viewport = if screenshot.is_some() { viewport } else { viewport.with_maximized(true) };
    options.renderer = eframe::Renderer::Glow; // opens the window ~0.3 s sooner than wgpu
    eframe::run_native(
        "Celadon",
        options,
        Box::new(move |cc| {
            #[cfg(target_os = "android")]
            android::started(&cc.egui_ctx);
            fonts(&cc.egui_ctx);
            Ok(Box::new(App::new(screenshot)))
        }),
    )
}

/// Bring the window of the app that is already open to the front.
#[cfg(windows)]
fn show_running() {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        // (The class too: a folder window may be called "celadon".)
        match FindWindowW(w!("Window Class"), w!("Celadon")) {
            Ok(h) => {
                if IsIconic(h).as_bool() {
                    let _ = ShowWindow(h, SW_RESTORE);
                }
                let _ = SetForegroundWindow(h);
            }
            Err(_) => _ = MessageBoxW(None, w!("Celadon is already open."), w!("Celadon"), MB_OK),
        }
    }
}

fn fonts(ctx: &egui::Context) {
    // The Windows interface font (regular, bold, italic) when present, like the original; egui's own otherwise.
    let mut defs = egui::FontDefinitions::default();
    let base = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (key, file) in [("ui", "segoeui.ttf"), ("bold", "segoeuib.ttf"), ("italic", "segoeuii.ttf"), ("bold italic", "segoeuiz.ttf")] {
        // Android's own has all weights in one file.
        let path = if !cfg!(target_os = "android") { format!("C:/Windows/Fonts/{file}") } else { format!("/system/fonts/Roboto-{}.ttf", if key.contains("italic") { "Italic" } else { "Regular" }) };
        match std::fs::read(path) {
            Ok(b) => {
                let mut font = egui::FontData::from_owned(b);
                if cfg!(target_os = "android") && key.contains("bold") {
                    font.tweak.coords.push(b"wght", 700.0);
                }
                defs.font_data.insert(key.into(), Arc::new(font));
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
    // Code is on one line with the text around it, which has letters of 16 where it has 14.
    if let (Some(ui), Some(code)) = (defs.font_data.get("ui").cloned(), defs.families[&FontFamily::Monospace].first().and_then(|n| defs.font_data.get_mut(n))) {
        let code = Arc::make_mut(code);
        code.tweak.y_offset_factor = typeface::middle(&ui) * 16.0 / 14.0 - typeface::middle(code);
    }
    // Twitter's emoji as vectors (see emoji/README.md), before egui's own black and white ones.
    defs.font_data.insert("emoji".into(), Arc::new(typeface::emoji_font()));
    for f in defs.families.values_mut() {
        f.insert(1.min(f.len()), "emoji".into());
    }
    defs.font_data.insert("lucide".into(), Arc::new(egui::FontData::from_static(include_bytes!("lucide/lucide.ttf"))));
    defs.families.insert(FontFamily::Name("lucide".into()), vec!["lucide".into()]);
    ctx.set_fonts(defs);
    typeface::color_text_emoji(ctx);
}

fn style(ctx: &egui::Context) {
    let p = pal();
    let mut v = if LIGHT.load(Ordering::Relaxed) { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.extreme_bg_color = p.bg;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = accent().linear_multiply(0.45);
    v.hyperlink_color = accent();
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    // Scroll bar handles and slider rails.
    v.widgets.inactive.bg_fill = if v.dark_mode { Color32::from_gray(76) } else { Color32::from_gray(196) };
    v.widgets.hovered.bg_fill = p.faint;
    v.widgets.active.bg_fill = p.muted;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.active.weak_bg_fill = p.hover;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        // Quick fades and jumps, so the app answers at once (egui: 0.2 and up to 0.3 seconds).
        s.animation_time = 0.05;
        s.scroll_animation = egui::style::ScrollAnimation::duration(0.05);
        s.spacing.item_spacing = Vec2::new(6.0, 4.0);
        s.spacing.button_padding = Vec2::new(6.0, 3.0);
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.0));
        // Always there and wide enough to grab, like the original's.
        let mut sc = egui::style::ScrollStyle::solid();
        sc.bar_width = 9.0;
        sc.handle_min_length = 36.0;
        sc.bar_inner_margin = 2.0;
        sc.bar_outer_margin = 1.0;
        s.spacing.scroll = sc;
    });
}

/// Where the mouse is, or where the screen was last touched: the buttons that show there are still there for the next tap.
fn pointer_at(ctx: &egui::Context) -> Option<Pos2> {
    ctx.pointer_interact_pos().or_else(|| ctx.data(|d| d.get_temp(egui::Id::unique("touched"))))
}

/// A window's width, or as much of it as the screen has room for.
fn fit(ctx: &egui::Context, width: f32) -> f32 {
    width.min(ctx.content_rect().width() - 40.0)
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

// ---------------------------------------------------------------- app state

#[derive(PartialEq, Clone)]
enum Tab {
    Home,
    Note(String),
    /// An image board, by its folder in the vault.
    Board(String),
}

/// Where the explorer is: a folder ("" = vault top) or the bookmarks.
#[derive(PartialEq, Clone)]
enum Loc {
    Folder(String),
    Bookmarks,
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
    left_open: bool,
    /// A phone's screen: the explorer and the note take turns.
    narrow: bool,
    /// Where the ribbon starts: beside the explorer, also while that is hidden, so its buttons stay under the mouse.
    ribbon_left: f32,
    editing: bool,
    loc: Loc,
    back: Vec<Loc>,
    fwd: Vec<Loc>,
    highlight: Option<(String, Instant)>,
    search: String,
    home_query: String,
    logo: Option<egui::TextureHandle>,
    /// The explorer's rows can be dragged into another order.
    arranging: bool,
    rename: String,
    vault_input: String,
    status: String,
    dirty_since: Option<Instant>,
    /// When everything was last saved, or saving was last tried.
    saved_at: Instant,
    palette: Option<(String, usize)>,
    slash: Option<Slash>,
    settings: Option<Page>,
    /// The command whose new hotkey the settings window is waiting for.
    capture: Option<&'static str>,
    hotkey_query: String,
    /// What the settings window's search box looks for.
    settings_query: String,
    /// How many settings it found.
    settings_found: usize,
    /// Read from the vault when the settings first list them.
    installed: Option<Vec<plugins::Plugin>>,
    /// The note the delete dialog is about.
    confirm_delete: Option<String>,
    ask: Option<files::Ask>,
    /// Reading view: the piece being typed in, and the note's earlier texts for Ctrl+Z.
    live: Option<note::Live>,
    serial: u64,
    /// Counts renames that changed links in the open note: its text box then starts over, without the old undo steps.
    relinked: u64,
    undo: Vec<String>,
    /// The graph block that was changed last, so one round of edits is one step back.
    block: Option<usize>,
    /// Heights of the reading view's pieces when last drawn, by a hash of what they show.
    heights: HashMap<u64, f32>,
    player: player::Player,
    blur: blur::Blur,
    /// For the next frame: start typing in the note; show it from its top.
    focus_note: bool,
    /// Give the keyboard back to the text.
    type_on: bool,
    to_top: bool,
    /// Zoom last frame, to notice Ctrl+plus and Ctrl+minus.
    zoom_seen: f32,
    brush: Option<&'static str>,
    /// The toolbar's last picked text and highlight colors, and what is typed in its font list.
    ink: String,
    mark: String,
    font_query: String,
    previews: Option<typeface::Previews>,
    /// The message on show and since when.
    toast: (String, f64),
    /// The windows for drawing an equation and for symbols or emoji.
    board: Option<ink::Board>,
    ink_reader: Option<ink::Reader>,
    picker: Option<toolbar::Picker>,
    /// A backup of the vault that is being made: what it says when it is done.
    backup: Option<std::sync::mpsc::Receiver<String>>,
    /// The image boards opened so far, by their folder in the vault.
    boards: HashMap<String, boards::Sheet>,
    device: String,
    hide_cursor: bool,
    screenshot: Option<PathBuf>,
    frames: u64,
    shot: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    shot_requested: bool,
    styled: Option<(bool, [u8; 3])>,
    /// Icons by path in the vault: from the vault's own plugin settings, then ours.
    icon_map: HashMap<String, (String, Option<Color32>)>,
    vault_widths: HashMap<String, f32>,
    /// Search results (note, matching line) and the (query, vault revision) they are for: big vaults are too slow to search every frame.
    hits: Vec<(usize, String)>,
    hits_for: Option<(String, u32)>,
    /// The settings file couldn't be read, so it is left alone.
    unread: bool,
    /// Position of a "/" whose menu was closed with Escape.
    slash_off: Option<usize>,
    /// Whether the window had the keyboard last frame.
    focused: bool,
}

fn last_vault_file() -> Option<PathBuf> {
    app_dir().map(|d| d.join("last-vault.txt"))
}

/// What to say at the start when notes or boards had to be put in `dir` as the app closed.
fn rescued(dir: &std::path::Path) -> Option<String> {
    let n = std::fs::read_dir(dir).ok()?.flatten().count();
    (n > 0).then(|| format!("Not everything could be saved in your vault when Celadon closed. Files kept: {n}, in {}. Move a board's .json file into its .board folder and a note into your vault. This message stops once that folder is empty.", dir.display()))
}

/// Throwaway folder for the sample vault a screenshot uses.
fn shot_dir() -> PathBuf {
    // (Per thread too, for tests that run side by side.)
    std::env::temp_dir().join(format!("celadon-shot-{}-{:?}", std::process::id(), std::thread::current().id()))
}

#[cfg(not(target_os = "android"))]
fn default_vault() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| ".".into());
    home.join("Documents").join("Celadon")
}

#[cfg(target_os = "android")]
fn default_vault() -> PathBuf {
    PathBuf::from(android::DOCUMENTS).join("Celadon")
}

impl App {
    fn new(screenshot: Option<PathBuf>) -> Self {
        // Screenshots use a throwaway sample vault and default settings, so a check never captures the person's notes.
        let last = last_vault_file().filter(|_| screenshot.is_none()).and_then(|f| std::fs::read_to_string(f).ok()).map(|p| PathBuf::from(p.trim())).filter(|p| p.is_absolute());
        let root = if screenshot.is_some() {
            let d = shot_dir().join("Sample vault");
            let _ = std::fs::remove_dir_all(&d);
            d
        } else {
            last.clone().filter(|p| p.is_dir()).unwrap_or_else(default_vault)
        };
        let loaded = if screenshot.is_some() { Ok(Settings::default()) } else { Settings::load() };
        let unread = loaded.as_ref().err().map(|e| format!("Couldn't read your settings ({e}), so nothing you change in them is saved. Start the app again to get them back."));
        let set = loaded.unwrap_or_default();
        let mut app = Self {
            vault: Vault { root: root.clone(), ..Default::default() },
            current: None,
            tabs: vec![Tab::Home],
            active: 0,
            history: Vec::new(),
            hist_pos: 0,
            left_open: true,
            narrow: false,
            ribbon_left: 0.0,
            editing: set.open_editing,
            set,
            loc: Loc::Folder(String::new()),
            back: Vec::new(),
            fwd: Vec::new(),
            highlight: None,
            search: String::new(),
            home_query: String::new(),
            logo: None,
            arranging: false,
            rename: String::new(),
            vault_input: root.display().to_string(),
            status: String::new(),
            dirty_since: None,
            saved_at: Instant::now(),
            palette: None,
            slash: None,
            settings: None,
            capture: None,
            hotkey_query: String::new(),
            settings_query: String::new(),
            settings_found: 0,
            installed: None,
            confirm_delete: None,
            ask: None,
            live: None,
            serial: 0,
            relinked: 0,
            undo: Vec::new(),
            block: None,
            heights: HashMap::new(),
            player: Default::default(),
            blur: Default::default(),
            focus_note: false,
            type_on: false,
            to_top: false,
            zoom_seen: 1.0,
            brush: None,
            ink: editor::FONT_COLOR.into(),
            mark: "#ffd000".into(),
            font_query: String::new(),
            previews: None,
            toast: Default::default(),
            board: None,
            ink_reader: None,
            picker: None,
            backup: None,
            boards: HashMap::new(),
            device: if screenshot.is_some() { boards::random_id() } else { boards::device() },
            hide_cursor: false,
            screenshot,
            frames: 0,
            shot: Arc::new(Mutex::new(None)),
            shot_requested: false,
            styled: None,
            icon_map: HashMap::new(),
            vault_widths: HashMap::new(),
            hits: Vec::new(),
            hits_for: None,
            slash_off: None,
            focused: true,
            unread: unread.is_some(),
        };
        app.open_vault(root);
        if let Some(said) = app_dir().filter(|_| app.screenshot.is_none()).and_then(|d| rescued(&d.join("unsaved"))) {
            app.status = said;
        }
        if let Some(l) = last.filter(|l| *l != app.vault.root) {
            app.status = format!("Can't find your vault {}, so this is the default one. Start the app again once it is back.", l.display());
        }
        if let Some(u) = unread {
            app.status = u;
        }
        app
    }

    fn on(&self, plugin: &str) -> bool {
        plugins::native(plugin).is_some() && !self.set.disabled.iter().any(|d| d == plugin)
    }

    fn save_settings(&mut self) {
        if self.screenshot.is_none() && !self.unread {
            if let Err(e) = self.set.save() {
                self.status = format!("Couldn't save the settings: {e}");
            }
        }
    }

    fn open_vault(&mut self, root: PathBuf) {
        self.tend_boards(true);
        self.flush();
        if self.dirty_since.is_some() {
            return; // the message says which note isn't saved; it would be lost with this vault
        }
        // Only a new or completely empty folder gets the sample notes.
        let new = std::fs::read_dir(&root).map_or(true, |mut d| d.next().is_none());
        match Vault::open(root.clone()) {
            Ok(mut v) => {
                if new {
                    for (name, text) in showcase::SAMPLES {
                        let _ = v.create(name, text);
                    }
                }
                self.icon_map = plugins::sidebar_icons(&root);
                for (path, icon, color) in &self.set.icons {
                    if let Ok(rel) = std::path::Path::new(path).strip_prefix(&root) {
                        self.icon_map.insert(rel.to_string_lossy().replace('\\', "/"), (icon.clone(), graphs::color(color)));
                    }
                }
                self.installed = None;
                warframe::open_vault(&root);
                media::open_vault(&root, &self.set.media_keys);
                pictures::open_vault(&root, v.files.iter().cloned());
                self.vault_widths = plugins::note_widths(&root);
                // Older versions kept widths by name only: they go to the first vault opened that has the note.
                for w in self.set.widths.iter_mut() {
                    if let Some(n) = v.notes.iter().find(|n| n.name == w.0) {
                        w.0 = n.path.display().to_string();
                    }
                }
                self.hits_for = None;
                self.boards.clear();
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
                self.status.clear();
            }
            Err(e) => self.status = format!("Couldn't open that folder: {e}"),
        }
    }

    /// Pick up what other programs changed while the window was in the background.
    fn rescan(&mut self) {
        self.flush();
        let open = |a: &App| a.current.map(|i| a.vault.notes[i].text.clone());
        let before = open(self);
        self.vault.rescan();
        self.boards.retain(|_, s| s.dirty || s.importing() || s.dir.is_dir());
        pictures::refresh();
        pictures::open_vault(&self.vault.root, self.vault.files.iter().cloned());
        self.sync_current();
        if open(self) != before {
            self.live = None;
            self.slash = None;
            self.undo.clear();
            self.block = None;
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
        self.tend_boards(false);
        self.flush();
        self.active = k;
        self.left_open &= !self.narrow;
        pictures::forget_board(|_, _| true); // they load again in a moment
        self.slash = None;
        self.live = None;
        self.undo.clear();
        self.block = None;
        self.sync_current();
        if let Some(i) = self.current {
            self.vault.refresh(i);
        }
        self.rename = self.current.map(|i| self.vault.notes[i].title().to_string()).unwrap_or_default();
    }

    /// Open note `i` in the active tab or a new one; a note already open in a tab is switched to (Open Tab Settings).
    fn select(&mut self, i: Option<usize>, new_tab: bool) {
        let Some(i) = i else { return };
        let name = self.vault.notes[i].name.clone();
        self.open_tab(Tab::Note(name.clone()), name, new_tab);
    }

    /// The same for any tab; `name` is what the history calls it.
    fn open_tab(&mut self, tab: Tab, name: String, new_tab: bool) {
        let k = if let Some(k) = self.tabs.iter().position(|t| *t == tab).filter(|_| self.on("open-tab-settings")) {
            k
        } else if new_tab {
            self.tabs.insert(self.active + 1, tab);
            if !self.set.is(F::FocusTabs) {
                return;
            }
            self.editing = self.set.open_editing;
            self.to_top = true;
            self.active + 1
        } else {
            // The window remembers how far each note was scrolled; one opened anew starts at its title.
            self.to_top |= self.tabs[self.active] != tab;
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
        } else if vault::is_board(&name) && self.vault.folders.contains(&name) {
            self.tabs[self.active] = Tab::Board(name);
            self.activate(self.active);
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

    /// Note `i` was changed: save it soon.
    fn touch(&mut self, i: usize) {
        self.vault.notes[i].unsaved = true;
        self.dirty_since = Some(Instant::now());
    }

    /// Save after a short pause, and every few seconds when there is none: a crash never takes more than that.
    fn save_in_time(&mut self, ctx: &egui::Context) {
        let Some(t) = self.dirty_since else {
            self.saved_at = Instant::now();
            return;
        };
        if t.elapsed() > Duration::from_millis(800) || self.saved_at.elapsed() > Duration::from_secs(5) {
            self.saved_at = Instant::now();
            self.flush();
        } else {
            ctx.request_repaint_after(Duration::from_millis(850));
        }
    }

    /// Save every changed note. One that can't be written (locked by a sync tool, say) keeps its text and is tried again.
    fn flush(&mut self) {
        if self.dirty_since.take().is_none() {
            return;
        }
        let mut failed = None;
        for i in 0..self.vault.notes.len() {
            if self.vault.notes[i].unsaved {
                if let Err(e) = self.vault.save(i) {
                    failed = Some(format!("{COULD_NOT_SAVE} {}, trying again: {e}", self.vault.notes[i].title()));
                }
            }
        }
        for s in self.boards.values_mut().filter(|s| s.dirty) {
            if let Err(e) = s.save() {
                failed = Some(format!("{COULD_NOT_SAVE} {}, trying again: {e}", s.dir.display()));
            }
        }
        if let Some(e) = failed {
            self.status = e;
            self.dirty_since = Some(Instant::now());
        } else if let Some(title) = self.vault.kept.take() {
            self.status = format!("Another program changed {title} too. Your text is saved; the other version is in .trash");
        } else if self.status.starts_with(COULD_NOT_SAVE) {
            self.status = "Saved".into();
        }
    }

    fn open_link(&mut self, target: &str, new_tab: bool) {
        let folder = self.current.map(|i| self.vault.notes[i].folder()).unwrap_or("");
        let near = vault::near(folder, target);
        let i = match self.vault.find_from(folder, target) {
            Some(i) => Some(i),
            // A picture, PDF and so on: never make a note with its name.
            None if pictures::is_file(target) => {
                match pictures::find(target) {
                    Some(f) => {
                        if let Err(e) = chrome::open_outside(&f) {
                            self.status = format!("Couldn't open that file: {e}");
                        }
                    }
                    None => self.status = format!("{target} isn't in this vault"),
                }
                return;
            }
            None => match self.vault.create(near.as_deref().unwrap_or(target), "") {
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
            Loc::Bookmarks => String::new(),
        }
    }

    /// Where new notes and boards go.
    fn new_folder(&self) -> String {
        match self.set.new_in.as_str() {
            "vault" => String::new(),
            "current" => self.current.map(|i| self.vault.notes[i].folder().to_string()).unwrap_or_default(),
            "folder" => vault::clean_name(&self.set.new_folder).trim_start_matches("Untitled").to_string(),
            _ => self.here(),
        }
    }

    fn new_note(&mut self) {
        self.flush();
        let folder = self.new_folder();
        let base = if folder.is_empty() { "Untitled".to_string() } else { format!("{folder}/Untitled") };
        let name = self.vault.unused_name(&base);
        match self.vault.create(&name, "") {
            Ok(i) => {
                self.select(Some(i), false);
                self.focus_note = true;
            }
            Err(e) => self.status = format!("Couldn't create note: {e}"),
        }
    }

    /// Also for an image board.
    fn trash_note(&mut self, name: &str) {
        self.tend_boards(true);
        self.flush();
        let board = vault::is_board(name) && self.vault.folders.iter().any(|f| f == name);
        let note = self.vault.notes.iter().position(|n| n.name == name);
        let unsaved = if board { self.boards.get(name).is_some_and(|s| s.dirty) } else { note.is_some_and(|i| self.vault.notes[i].unsaved) };
        if unsaved && !self.set.delete_forever {
            return; // the message says it isn't saved; .trash would get the old text and the new one would be lost
        }
        let path = self.vault.file(&files::key(name, board)).display().to_string();
        let done = match note {
            _ if board => self.vault.trash_board(name, self.set.delete_forever),
            Some(i) => self.vault.trash(i, self.set.delete_forever),
            None => return,
        };
        match done {
            Ok(()) => {
                self.boards.remove(name);
                self.set.bookmarks.retain(|b| *b != path);
                self.set.icons.retain(|i| i.0 != path);
                self.set.order.retain(|o| *o != path);
                self.set.colors.retain(|c| c.0 != path);
                self.set.widths.retain(|w| w.0 != path);
                self.icon_map.remove(&files::key(name, board));
                self.save_settings();
                // The open tab and the place in the history stay where they are when another note goes.
                let gone = if board { Tab::Board(name.into()) } else { Tab::Note(name.into()) };
                self.active -= self.tabs.iter().take(self.active).filter(|t| **t == gone).count();
                self.tabs.retain(|t| *t != gone);
                if self.tabs.is_empty() {
                    self.tabs.push(Tab::Home);
                }
                self.hist_pos = self.history.iter().take(self.hist_pos + 1).filter(|h| *h != name).count().saturating_sub(1);
                self.history.retain(|h| h != name);
                self.status = if self.set.delete_forever { "Deleted" } else { "Moved to .trash" }.into();
                let a = self.active.min(self.tabs.len() - 1);
                self.activate(a);
            }
            Err(e) => self.status = format!("Couldn't delete: {e}"),
        }
    }

    /// The title above the note was edited.
    fn rename_current(&mut self) {
        let Some(i) = self.current else { return };
        let note = &self.vault.notes[i];
        let (old, folder) = (note.name.clone(), note.folder());
        let new = if folder.is_empty() { self.rename.trim().to_string() } else { format!("{folder}/{}", self.rename.trim()) };
        if !self.rename.trim().is_empty() {
            self.relocate(&old, &new, false);
        }
        self.rename = self.current.map(|i| self.vault.notes[i].title().to_string()).unwrap_or_default();
    }

    fn random_note(&mut self) {
        let from: Vec<usize> = (0..self.vault.notes.len()).filter(|&i| Some(i) != self.current && !in_folders(&self.vault.notes[i].name, &self.set.random_skip)).collect();
        if from.is_empty() {
            return;
        }
        let seed = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| (d.as_nanos() / 100) as usize).unwrap_or(0);
        self.select(Some(from[seed % from.len()]), self.set.is(F::RandomNewTab));
    }

    fn bookmarked(&self, i: usize) -> bool {
        let path = self.vault.notes[i].path.as_os_str();
        self.set.bookmarks.iter().any(|b| path == b.as_str())
    }

    fn bookmark(&mut self, i: usize) {
        let path = self.vault.notes[i].path.display().to_string();
        if self.bookmarked(i) {
            self.set.bookmarks.retain(|b| *b != path);
        } else {
            self.set.bookmarks.push(path);
        }
        self.save_settings();
    }

    /// Bookmarked notes of this vault, in the order they were added.
    fn bookmarks(&self) -> Vec<usize> {
        self.set.bookmarks.iter().filter_map(|b| self.vault.notes.iter().position(|n| n.path.as_os_str() == b.as_str())).collect()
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
            self.left_open = true;
            self.search.clear();
            self.set_loc(Loc::Folder(f));
            self.highlight = Some((name, Instant::now()));
        }
    }

    fn note_width(&self) -> f32 {
        let own = self.current.map(|i| &self.vault.notes[i]).and_then(|n| {
            self.set.widths.iter().find(|w| n.path.as_os_str() == w.0.as_str()).map(|w| w.1).or_else(|| self.vault_widths.get(&n.name).copied())
        });
        own.unwrap_or(self.set.width)
    }

    /// Run a command from the palette, the "/" menu or the toolbar.
    fn run(&mut self, ctx: &egui::Context, id: &str) {
        match id {
            "app:new-note" => self.new_note(),
            "app:new-board" => self.new_board(),
            "app:toggle-mode" => {
                self.editing = !self.editing;
                self.live = None;
                self.slash = None;
            }
            "app:palette" if self.set.is(F::Palette) => self.palette = Some((String::new(), 0)),
            "app:palette" => self.status = "The command palette is off (Settings, Core plugins)".into(),
            "app:bookmark" => {
                if let Some(i) = self.current {
                    self.bookmark(i);
                }
            }
            "app:bookmarks" => {
                self.left_open = true;
                self.search.clear();
                self.set_loc(Loc::Bookmarks);
            }
            "app:random" => self.random_note(),
            "app:readable" => {
                self.set.flip(F::Readable);
                self.save_settings();
            }
            "app:theme" => {
                self.set.scheme = if LIGHT.load(Ordering::Relaxed) { "dark" } else { "light" }.into();
                self.save_settings();
            }
            "app:bionic" => {
                self.set.flip(F::Bionic);
                self.save_settings();
            }
            "app:blur" => self.blur_screen(ctx),
            "app:reveal" => self.reveal(),
            "app:sidebar" => self.left_open = !self.left_open,
            "app:home" => self.new_tab(),
            "app:settings" => self.settings = Some(Page::General),
            "app:delete" => {
                if let Some(name) = self.current.map(|i| self.vault.notes[i].name.clone()).or_else(|| self.board_name()) {
                    self.act(files::Act::Delete, name, false);
                }
            }
            "app:equation" | "app:symbols" | "app:emoji" | "app:backup-note" if self.current.is_none() => self.status = "Open a note first".into(),
            "app:backup-note" => {
                if let Some(i) = self.current {
                    self.backup_note(i);
                }
            }
            "app:backup-vault" => self.backup_vault(ctx),
            "app:equation" => self.board = Some(self.board.take().unwrap_or_default()),
            "app:symbols" | "app:emoji" => {
                self.picker.get_or_insert_default().show(id == "app:emoji");
            }
            "app:close" => {
                let a = self.active;
                self.close_tab(a);
            }
            "app:width-reset" => {
                if let Some(i) = self.current {
                    let path = self.vault.notes[i].path.display().to_string();
                    self.set.widths.retain(|w| w.0 != path);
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

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.capture.is_some() {
            return;
        }
        // The ones with more modifiers first: Ctrl+N would otherwise also take Ctrl+Shift+N.
        let mut keys: Vec<_> = self.set.hotkeys.clone();
        keys.sort_by_key(|(_, k)| std::cmp::Reverse([k.modifiers.command, k.modifiers.alt, k.modifiers.shift].iter().filter(|m| **m).count()));
        let hit: Vec<&str> = keys.iter().filter(|(_, k)| ctx.input_mut(|i| i.consume_shortcut(k))).filter_map(|(c, _)| editor::find(c)).map(|c| c.id).collect();
        for id in hit {
            // Formatting needs a place in the text.
            if id.starts_with("app:") || self.editing || self.live.is_some() {
                self.run(ctx, id);
                self.sync_current();
            }
        }
    }

    /// Home Tab: a logo, a search box over every note and a few shortcuts.
    fn home(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let mut open = None;
        let mut run = None;
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.18).max(20.0));
            let logo = self.logo.get_or_insert_with(|| {
                let img = image::load_from_memory(include_bytes!("obsidian.png")).expect("the logo is a PNG").to_rgba8();
                let img = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img);
                ui.ctx().load_texture("logo", img, egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)))
            });
            ui.add(egui::Image::new((logo.id(), Vec2::splat(0.96 * self.set.logo_size))));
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
                let hits: Vec<usize> = (0..self.vault.notes.len()).filter(|&i| self.vault.notes[i].name.to_lowercase().contains(&q)).collect();
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    open = hits.first().copied();
                }
                ui.add_space(4.0);
                egui::Frame::new().fill(p.panel).corner_radius(8.0).inner_margin(6.0).show(ui, |ui| {
                    ui.set_width(w + 8.0); // as wide as the search box
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if hits.is_empty() {
                        ui.label(RichText::new("No notes found").color(p.faint));
                    }
                    let path = self.set.is(F::HomePath);
                    let row = if path { 40.0 } else { 32.0 };
                    // Room for the buttons below; a longer list scrolls.
                    let height = (ui.available_height() - 80.0).max(row * 3.0);
                    egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).auto_shrink([false, true]).show_rows(ui, row, hits.len(), |ui, rows| {
                        for &i in &hits[rows] {
                            let n = &self.vault.notes[i];
                            let folder = path.then(|| if n.folder().is_empty() { self.vault_name() } else { n.folder().to_string() });
                            if chrome::item(ui, self.own_icon(&n.name, false), n.title(), self.text_color(&n.path.display().to_string(), false), folder.as_deref(), None, false, &p).clicked() {
                                open = Some(i);
                            }
                        }
                    });
                });
            }
            let marks = if q.is_empty() && self.set.is(F::Bookmarks) && self.set.is(F::HomeBookmarks) { self.bookmarks() } else { Vec::new() };
            if !marks.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new("Bookmarks").size(12.0).color(p.faint));
                for i in marks {
                    if ui.add(egui::Button::new(RichText::new(self.vault.notes[i].title()).color(p.text)).frame(false)).clicked() {
                        open = Some(i);
                    }
                }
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
        egui::Window::new("Command palette").title_bar(false).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).fixed_size([fit(ctx, 560.0), 380.0]).show(ctx, |ui| {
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

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(name) = self.confirm_delete.clone() else { return };
        let p = pal();
        let title = chrome::title(&name);
        let mut done = false;
        let modal = egui::Modal::new(egui::Id::unique("confirm-delete")).show(ctx, |ui| {
            ui.set_width(fit(ctx, 380.0));
            ui.label(RichText::new("Delete file").font(bold(18.0)));
            ui.add_space(8.0);
            let to = if self.set.delete_forever { "It will be permanently deleted." } else { "It will be moved to the vault's .trash folder." };
            ui.label(RichText::new(format!("Are you sure you want to delete \"{title}\"? {to}")).color(p.muted));
            ui.add_space(14.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                done = ui.add(egui::Button::new("Cancel").fill(p.hover)).clicked();
                if ui.add(egui::Button::new(RichText::new("Delete").color(Color32::WHITE)).fill(Color32::from_rgb(200, 50, 60))).clicked() {
                    self.trash_note(&name);
                    done = true;
                }
            });
        });
        if done || modal.should_close() {
            self.confirm_delete = None;
        }
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        let Some(i) = self.current else { return };
        let p = pal();
        let mut w = self.note_width();
        let mut changed = false;
        let slider = self.on("custom-note-width") && self.set.is(F::WidthSlider) && self.set.is(F::Readable) && !self.narrow;
        let mut toggle = false;
        if !slider && self.dirty_since.is_none() && !self.set.is(F::Words) && !self.set.is(F::ModeStatus) {
            return;
        }
        // Beside the scroll bar, so that can be dragged all the way down.
        let bar = ctx.global_style().spacing.scroll.allocated_width();
        egui::Area::new(egui::Id::unique("status")).anchor(egui::Align2::RIGHT_BOTTOM, [-bar, 0.0]).show(ctx, |ui| {
            egui::Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).corner_radius(egui::CornerRadius { nw: 6, ..Default::default() }).inner_margin(egui::Margin::symmetric(10, 3)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if self.dirty_since.is_some() {
                        ui.label(RichText::new("Saving…").size(12.0).color(p.faint));
                    }
                    if self.set.is(F::Words) {
                        let text = &self.vault.notes[i].text;
                        ui.label(RichText::new(format!("{}    {}", plural(text.split_whitespace().count(), "word"), plural(text.chars().count(), "character"))).size(12.0).color(p.muted));
                        ui.add_space(8.0);
                    }
                    if slider {
                        ui.spacing_mut().slider_width = 85.0;
                        changed = ui.add(egui::Slider::new(&mut w, 10.0..=100.0).show_value(false)).changed();
                        changed |= ui.add(egui::DragValue::new(&mut w).range(10.0..=100.0).max_decimals(0)).changed();
                        ui.label(RichText::new("%").size(12.0).color(p.muted));
                        ui.add_space(8.0);
                    }
                    let (icon, label) = if self.editing { ("pencil-line", "Editing: click to read") } else { ("book-open", "Reading: click to edit") };
                    toggle = self.set.is(F::ModeStatus) && icons::button(ui, icon, label, 24.0, p.muted, p.hover, false).clicked();
                });
            });
        });
        if toggle {
            self.run(ctx, "app:toggle-mode");
        }
        if changed {
            let path = self.vault.notes[i].path.display().to_string();
            self.set.widths.retain(|x| x.0 != path);
            self.set.widths.push((path, w.round()));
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
        self.save_in_time(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // (On a phone, system bars and the keyboard cover the rest.)
        let free = ui.ctx().content_rect();
        ui.scope_builder(egui::UiBuilder::new().max_rect(free), |ui| self.draw(ui));
        // A video stops when its note is left.
        let note = self.current.filter(|_| !self.editing).map(|i| &self.vault.notes[i].name);
        if self.player.playing.as_ref().is_some_and(|p| Some(&p.0) != note) {
            self.player.playing = None;
        }
        self.player.place(ui.ctx(), frame);
    }

    #[cfg(target_os = "android")]
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        android::input(ctx, raw);
    }

    #[cfg(target_os = "android")]
    fn output_hook(&mut self, ctx: &egui::Context, out: &mut egui::FullOutput) {
        android::output(ctx, out);
    }

    /// Android puts the app in the background, and may end it there without a word.
    #[cfg(target_os = "android")]
    fn save(&mut self, _: &mut dyn eframe::Storage) {
        for s in self.boards.values_mut() {
            s.finish_typing();
        }
        // (Not waiting for pictures: the picker may be what is in front.)
        self.tend_boards(false);
        self.flush();
    }

    /// Only then, and not while the person types.
    #[cfg(target_os = "android")]
    fn auto_save_interval(&self) -> Duration {
        Duration::MAX
    }

    #[cfg(target_os = "android")]
    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.tend_boards(true);
        self.flush();
        if let Some(b) = self.backup.take() {
            let _ = b.recv(); // closing now would leave half a copy
        }
        // A lock usually lasts moments; after two seconds the text goes to a file of its own.
        for _ in 0..10 {
            self.flush();
            if self.dirty_since.is_none() {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        for i in (0..self.vault.notes.len()).filter(|&i| self.vault.notes[i].unsaved) {
            if let Err(e) = self.vault.rescue(i, app_dir().map(|d| d.join("unsaved"))) {
                eprintln!("{COULD_NOT_SAVE} {}: {e}", self.vault.notes[i].name);
            }
        }
        for s in self.boards.values().filter(|s| s.dirty) {
            if let Some(Err(e)) = app_dir().map(|d| s.rescue(&d.join("unsaved"))) {
                eprintln!("{COULD_NOT_SAVE} {}: {e}", s.dir.display());
            }
        }
    }
}

impl App {
    /// Android's back: close what is open on top, then go to the explorer, up its folders, and out of the app.
    #[cfg(target_os = "android")]
    fn back_key(&mut self, ctx: &egui::Context) {
        if !ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::BrowserBack)) {
            return;
        }
        let up = match &self.loc {
            Loc::Folder(f) if f.is_empty() => None,
            Loc::Folder(f) => Some(chrome::parent(f).to_string()),
            Loc::Bookmarks => Some(String::new()),
        };
        if egui::Popup::is_any_open(ctx) {
            egui::Popup::close_all(ctx);
        } else if self.palette.is_some() || self.slash.is_some() || ctx.memory(|m| m.top_modal_layer().is_some()) {
            // These close with Escape.
            ctx.input_mut(|i| i.events.push(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }));
        } else if self.settings.is_some() || self.picker.is_some() || self.board.is_some() {
            (self.settings, self.picker, self.board) = (None, None, None);
        } else if !self.left_open {
            self.left_open = true;
        } else if let Some(f) = up {
            self.set_loc(Loc::Folder(f));
        } else {
            android::leave();
        }
    }

    /// One frame of the whole window (apart from eframe, so tests can run it without one).
    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        typeface::load(&ctx);
        if let Some(at) = ctx.input(|i| i.pointer.interact_pos().filter(|_| i.any_touches())) {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique("touched"), at));
        }
        let light = match self.set.scheme.as_str() {
            "light" => true,
            "system" => ctx.system_theme() == Some(egui::Theme::Light),
            _ => false,
        };
        if self.styled.is_none() {
            ctx.set_zoom_factor(self.set.zoom);
        } else if self.zoom_seen != ctx.zoom_factor() {
            self.zoom_seen = ctx.zoom_factor();
            if self.zoom_seen != self.set.zoom {
                self.set.zoom = self.zoom_seen;
                self.save_settings();
            }
        }
        if self.styled != Some((light, self.set.accent)) {
            let [r, g, b] = self.set.accent;
            ACCENT.store(u32::from_be_bytes([0, r, g, b]), Ordering::Relaxed);
            LIGHT.store(light, Ordering::Relaxed);
            // Without this egui swaps in its own look whenever the system changes between light and dark.
            ctx.set_theme(if light { egui::Theme::Light } else { egui::Theme::Dark });
            style(&ctx);
            self.styled = Some((light, self.set.accent));
        }
        ctx.options_mut(|o| o.input_options.line_scroll_speed = self.set.scroll);
        let pinch = ctx.input(|i| i.zoom_delta());
        if pinch != 1.0 && self.current.is_some() && self.set.is(F::QuickFont) {
            self.set.font_size = (self.set.font_size * pinch).clamp(10.0, 30.0);
            self.save_settings();
        }
        let p = pal();
        self.sync_current();
        let focused = ctx.input(|i| i.focused);
        if focused && !std::mem::replace(&mut self.focused, focused) {
            self.rescan();
        }
        self.focused = focused;
        if self.blurred(ui) {
            return;
        }
        #[cfg(target_os = "android")]
        self.back_key(&ctx);
        self.shortcuts(&ctx);
        self.sync_current();
        if self.hide_cursor {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }

        let (panel, bg) = (egui::Frame::new().fill(p.panel), egui::Frame::new().fill(p.bg));
        self.narrow = ctx.content_rect().width() < 600.0;
        if self.left_open && !self.narrow {
            // The original's sidebar takes about a fifth of the window.
            let width = (ctx.content_rect().width() * 0.19).clamp(280.0, 490.0);
            egui::Panel::left("sidebar").default_size(width).min_size(220.0).frame(bg).show(ui, |ui| self.sidebar(ui));
            self.ribbon_left = ui.available_rect_before_wrap().left();
        }
        egui::Panel::top("top").exact_size(40.0).frame(panel).show(ui, |ui| self.top_row(ui));
        if self.narrow {
            self.ribbon_left = ui.available_rect_before_wrap().left();
        }
        let covered = self.narrow && self.left_open;
        if self.set.is(F::TabTitle) && !covered {
            egui::Panel::top("header").exact_size(38.0).show_separator_line(false).frame(bg).show(ui, |ui| self.view_header(ui));
        }
        if !covered && self.current.is_some() && self.on("editing-toolbar") && self.set.is(F::Toolbar) {
            egui::Panel::top("toolbar").exact_size(if self.set.folded { toolbar::FOLDED } else { toolbar::HEIGHT }).show_separator_line(false).frame(panel).show(ui, |ui| self.toolbar(ui));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| match (self.current, self.board_name()) {
            _ if covered => self.sidebar(ui),
            (Some(i), _) => self.note_body(ui, i),
            (_, Some(b)) => self.board_body(ui, b),
            _ => self.home(ui),
        });
        self.tend_boards(false);
        if !covered {
            self.status_bar(&ctx);
        }
        if let Some(said) = self.backup.as_ref().and_then(|b| b.try_recv().ok()) {
            self.status = said;
            self.backup = None;
        }
        if !self.status.is_empty() && self.screenshot.is_none() {
            let now = ctx.input(|i| i.time);
            if self.toast.0 != self.status {
                self.toast = (self.status.clone(), now);
            }
            egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -40.0]).order(egui::Order::Tooltip).interactable(false).show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(ctx.content_rect().width() * 0.7);
                    ui.add(egui::Label::new(RichText::new(&self.status).color(p.text)).wrap_mode(if self.status.len() < 90 { egui::TextWrapMode::Extend } else { egui::TextWrapMode::Wrap }));
                });
            });
            // Gone after a time to read it; a note that can't be saved stays on show.
            let left = 3.0 + self.status.len() as f64 / 20.0 - (now - self.toast.1);
            if self.status.starts_with(COULD_NOT_SAVE) {
            } else if left <= 0.0 {
                self.status.clear();
                self.toast.0.clear();
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(left));
            }
        }
        self.board_window(&ctx);
        self.picker_window(&ctx);
        self.command_palette(&ctx);
        self.confirm_dialog(&ctx);
        self.ask_dialog(&ctx);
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

    /// On a phone's screen the explorer and the note take turns, and a finger that is lifted leaves no mouse behind.
    #[test]
    fn a_narrow_screen_and_touch() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(411.0, 860.0)));
            let mut out = ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| app.draw(ui));
            out.textures_delta.clear();
        };
        frame(&mut app, vec![]);
        assert!(app.narrow && app.left_open, "it starts with the explorer");
        let i = app.vault.find("Welcome");
        app.select(i, false);
        assert!(!app.left_open, "the note takes its place");
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        // (Tabs, header, toolbar, title: the first paragraph is below.)
        let pos = Pos2::new(120.0, 285.0);
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        frame(&mut app, vec![egui::Event::PointerMoved(pos), button(true)]);
        frame(&mut app, vec![button(false), egui::Event::PointerGone]);
        assert!(app.live.is_some(), "a tap on the text types there");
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

        // Typing "/toggle bold" and Enter runs the command. A new note takes the keyboard by itself, in reading view.
        app.new_note();
        let i = app.current.unwrap();
        frame(&mut app, vec![]);
        assert!(!app.editing && app.live.is_some());
        frame(&mut app, vec![egui::Event::Text("/bold".into())]);
        assert!(app.slash.is_some());
        frame(&mut app, vec![key(egui::Key::Enter)]);
        assert_eq!(app.vault.notes[i].text, "****");

        // Escape closes the menu and leaves the text; clicking a row with the mouse works too.
        app.vault.notes[i].text.clear();
        app.live = None;
        app.focus_note = true;
        frame(&mut app, vec![]);
        frame(&mut app, vec![egui::Event::Text("/italic".into())]);
        frame(&mut app, vec![key(egui::Key::Escape)]);
        frame(&mut app, vec![]);
        assert!(app.slash.is_none());
        assert_eq!(app.vault.notes[i].text, "/italic");
        app.vault.notes[i].text.clear();
        app.live = None;
        app.focus_note = true;
        frame(&mut app, vec![]);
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
        app.live = None;
        app.run(&ctx, "app:toggle-mode");
        app.focus_note = true;
        frame(&mut app, vec![]);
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

        // Reading view: clicking a line and typing changes that line only.
        let press = |app: &mut App, pos: Pos2| {
            frame(app, vec![egui::Event::PointerMoved(pos)]);
            frame(app, vec![click(pos, left, true)]);
            frame(app, vec![click(pos, left, false)]);
            frame(app, vec![]);
        };
        let type_in = |app: &mut App, t: &str| frame(app, vec![egui::Event::Text(t.into())]);
        app.run(&ctx, "app:toggle-mode");
        app.set.flip(F::Bionic);
        app.vault.notes[i].text = "# One\n\ntwo\n- three\n".into();
        frame(&mut app, vec![]);
        // Find the line "two" by clicking down the page until its text is the piece being edited.
        let x = ctx.read_response(title_id()).map(|r| r.rect.left()).unwrap_or(700.0) + 2.0;
        let mut y = 180.0;
        loop {
            press(&mut app, Pos2::new(x, y));
            if app.live.is_some() && app.piece() == "two" {
                break;
            }
            app.live = None;
            y += 6.0;
            assert!(y < 700.0, "no line can be clicked");
        }
        type_in(&mut app, "X");
        assert_eq!(app.vault.notes[i].text, "# One\n\nXtwo\n- three\n");
        // Dragging from formatted text down over the next line selects across both, like the original.
        app.live = None;
        frame(&mut app, vec![]);
        let from = Pos2::new(x, y);
        frame(&mut app, vec![egui::Event::PointerMoved(from)]);
        frame(&mut app, vec![click(from, left, true)]);
        for k in 1..=12 {
            frame(&mut app, vec![egui::Event::PointerMoved(from + Vec2::new(40.0, 8.0 * k as f32))]);
        }
        let (a, b) = note::selection(&ctx, app.editor_id(i)).unwrap();
        assert!(app.piece().starts_with("Xtwo\n- three"), "{:?}", app.piece());
        assert!(a == 0 && b > "Xtwo\n".len(), "selected {a}..{b}");
        frame(&mut app, vec![click(from + Vec2::new(40.0, 96.0), left, false)]);
        assert_eq!(app.vault.notes[i].text, "# One\n\nXtwo\n- three\n");
        // The empty line above it can be clicked too.
        app.live = None;
        frame(&mut app, vec![]);
        press(&mut app, Pos2::new(x, y - 16.0));
        assert_eq!(app.piece(), "");
        frame(&mut app, vec![key(egui::Key::ArrowDown)]);
        frame(&mut app, vec![]);
        assert_eq!(app.piece(), "Xtwo");
        // Down goes on to the list item, Enter continues it, Backspace at the start joins lines, Ctrl+Z steps back past the piece.
        frame(&mut app, vec![key(egui::Key::End)]);
        frame(&mut app, vec![key(egui::Key::ArrowDown)]);
        frame(&mut app, vec![]);
        assert_eq!(app.piece(), "- three");
        frame(&mut app, vec![key(egui::Key::End)]);
        frame(&mut app, vec![key(egui::Key::Enter)]);
        type_in(&mut app, "4");
        assert_eq!(app.vault.notes[i].text, "# One\n\nXtwo\n- three\n- 4\n");
        frame(&mut app, vec![key(egui::Key::Home)]);
        frame(&mut app, vec![key(egui::Key::ArrowUp)]);
        frame(&mut app, vec![key(egui::Key::Home)]);
        frame(&mut app, vec![key(egui::Key::Backspace)]);
        frame(&mut app, vec![]);
        assert_eq!(app.vault.notes[i].text, "# One\n\nXtwo- three\n- 4\n");
        let undo = || egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
        for _ in 0..12 {
            if app.vault.notes[i].text != "# One\n\ntwo\n- three\n" {
                frame(&mut app, vec![undo()]);
            }
        }
        assert_eq!(app.vault.notes[i].text, "# One\n\ntwo\n- three\n");
        // Escape goes back to the formatted note; toolbar buttons then type at the end.
        frame(&mut app, vec![key(egui::Key::Escape)]);
        assert!(app.live.is_none());
        app.edit(&ctx, "bold");
        assert_eq!(app.vault.notes[i].text, "# One\n\ntwo\n- three\n****");

        // A note that was left scrolled down opens at its title again.
        let long = app.vault.create("Long", &"line\n".repeat(400)).unwrap();
        app.select(Some(long), false);
        frame(&mut app, vec![]);
        assert_eq!(app.rename, "Long");
        let top = title_y(&ctx);
        frame(&mut app, vec![egui::Event::PointerMoved(Pos2::new(800.0, 500.0))]);
        for _ in 0..30 {
            frame(&mut app, vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: Vec2::new(0.0, -3.0), phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::NONE, source: egui::MouseWheelSource::Wheel }]);
        }
        assert!(title_y(&ctx) < top - 300.0, "the wheel barely scrolls: {top} {}", title_y(&ctx));
        let other = app.vault.find("Ideas");
        app.select(other, false);
        frame(&mut app, vec![]);
        let long = app.vault.find("Long");
        app.select(long, false);
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        assert_eq!(title_y(&ctx), top);

        // Bookmarks follow a renamed note, links do too when that is on, and deleting asks first.
        app.set.flip(F::Relink);
        let l = app.vault.create("Linker", "[[Long]]").unwrap();
        assert_eq!(app.vault.notes[l].name, "Linker");
        app.sync_current();
        app.run(&ctx, "app:bookmark");
        app.rename = "Longer".into();
        app.rename_current();
        assert_eq!(app.vault.notes[app.bookmarks()[0]].name, "Longer");
        assert_eq!(app.vault.notes[app.vault.find("Linker").unwrap()].text, "[[Longer]]");
        app.run(&ctx, "app:delete");
        frame(&mut app, vec![]);
        assert!(app.confirm_delete.is_some() && app.vault.find("Longer").is_some());
        app.confirm_delete = None;
        app.trash_note("Longer");
        assert!(app.bookmarks().is_empty() && app.vault.find("Longer").is_none());

        // Search finds text inside notes; every dialog, view and settings page draws.
        app.search = "tomatoes".into();
        frame(&mut app, vec![]);
        assert_eq!(app.hits.len(), 1);
        app.search.clear();
        for loc in [Loc::Bookmarks, Loc::Folder("Projects".into())] {
            app.loc = loc;
            frame(&mut app, vec![]);
        }
        for page in [Page::General, Page::Editor, Page::Files, Page::Appearance, Page::Home, Page::Random, Page::Hotkeys, Page::Core, Page::Community, Page::Plugin("custom-note-width"), Page::Plugin("editing-toolbar")] {
            app.settings = Some(page);
            frame(&mut app, vec![]);
        }
        // A new hotkey: the next key combination goes to the waiting command.
        app.settings = Some(Page::Hotkeys);
        app.capture = Some("app:random");
        frame(&mut app, vec![egui::Event::Key { key: egui::Key::N, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }]);
        assert!(app.capture.is_none() && app.set.hotkeys.iter().filter(|h| h.1.logical_key == egui::Key::N).all(|h| h.0 == "app:random"));
        // Searching the settings shows matching rows of every page; picking a page ends it.
        let shown = |app: &mut App, q: &str| {
            app.settings_query = q.into();
            frame(app, vec![]);
            app.settings_found
        };
        assert_eq!((shown(&mut app, "LOGO"), shown(&mut app, "home bookmarked"), shown(&mut app, "no such thing")), (1, 1, 0));
        assert!(shown(&mut app, "dark") > 0 && shown(&mut app, "bold") > 0);
        // A hotkey can be set from the results.
        app.capture = Some("app:random");
        frame(&mut app, vec![]);
        assert!(app.capture.is_some());
        let nav = ctx.memory(|m| m.area_rect(egui::Id::unique("settings"))).unwrap().left_top();
        for y in (90..200).step_by(10) {
            press(&mut app, nav + Vec2::new(60.0, y as f32));
        }
        assert!(app.settings_query.is_empty() && app.capture.is_none());
        app.settings = Some(Page::General);
        frame(&mut app, vec![]);
        // The settings window can be dragged by its title.
        let place = |ctx: &egui::Context| ctx.memory(|m| m.area_rect(egui::Id::unique("settings"))).unwrap();
        let was = place(&ctx);
        let grab = was.center_top() + Vec2::new(0.0, 14.0);
        frame(&mut app, vec![egui::Event::PointerMoved(grab)]);
        frame(&mut app, vec![click(grab, left, true)]);
        frame(&mut app, vec![egui::Event::PointerMoved(grab + Vec2::new(60.0, 40.0))]);
        frame(&mut app, vec![click(grab + Vec2::new(60.0, 40.0), left, false)]);
        frame(&mut app, vec![]);
        assert_ne!(place(&ctx).min, was.min);
        app.settings = None;
        for c in editor::COMMANDS {
            app.run(&ctx, c.id);
            frame(&mut app, vec![]);
        }
        // Every on/off setting the other way round.
        app.select(Some(0), false);
        for f in settings::FLAGS {
            app.set.flip(f.0);
        }
        for editing in [false, true] {
            app.editing = editing;
            frame(&mut app, vec![]);
        }
    }

    /// Dragging a window off the place where it was grabbed selects nothing in the note behind it.
    #[test]
    fn dragging_a_window_leaves_the_note_alone() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            // Tall, so the settings window has room to move down.
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 1600.0)));
            ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| app.draw(ui)).textures_delta.clear();
        };
        let i = app.vault.create("Lines", &"some words in a line\n".repeat(60)).unwrap();
        app.select(Some(i), false);
        app.settings = Some(Page::General);
        for _ in 0..3 {
            frame(&mut app, vec![]);
        }
        let place = || ctx.memory(|m| m.area_rect(egui::Id::unique("settings"))).unwrap();
        // By its title: down until text is behind the title, then off that text. Then by the corner that resizes it.
        for (title, step) in [(true, Vec2::new(-10.0, 5.0)), (true, Vec2::new(0.0, 15.0)), (false, Vec2::new(-15.0, -20.0))] {
            let was = place();
            let grab = if title { was.center_top() + Vec2::new(0.0, 14.0) } else { was.right_bottom() - Vec2::splat(2.0) };
            let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            frame(&mut app, vec![egui::Event::PointerMoved(grab)]);
            frame(&mut app, vec![button(grab, true)]);
            for k in 1..=10 {
                frame(&mut app, vec![egui::Event::PointerMoved(grab + step * k as f32)]);
                assert!(app.live.is_none(), "the note took the drag (title: {title})");
            }
            frame(&mut app, vec![button(grab + step * 10.0, false)]);
            frame(&mut app, vec![]);
            assert!(app.live.is_none());
            assert_ne!(place(), was, "the window didn't follow (title: {title})");
        }
    }

    /// Every graph draws with its editor and its notes open, and a click in one changes only its own text.
    #[test]
    fn editing_graphs() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 860.0)));
            ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| app.draw(ui)).textures_delta.clear();
        };
        let open = |note: &str, editing: bool, notes: bool| {
            for k in 1..=8usize {
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("graph", note, k)), {
                    let mut st = blocks::State::default();
                    (st.editing, st.notes) = (editing, notes);
                    st
                }));
            }
        };
        for (editing, notes) in [(true, false), (true, true), (false, true)] {
            let mut app = App::new(Some(PathBuf::from("unused.png")));
            open(showcase::SHOWCASE, editing, notes);
            frame(&mut app, vec![]);
            frame(&mut app, vec![]);
            assert_eq!(app.vault.notes[app.current.unwrap()].text, showcase::SHOWCASE_TEXT, "only looking changed the note");
        }
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        let block = |v: &str| format!("before\n```graph-scale\ntitle: T\nsubtitle:\nsteps: 3\nlines:\n  - left: A\n    right: B\n    value:{v}\n```\nafter\n");
        let i = app.vault.create("Scale", &block(" 1")).unwrap();
        app.select(Some(i), false);
        open("Scale", true, false);
        frame(&mut app, vec![]);
        // The second of three circles is in the middle of the note.
        let x = ctx.read_response(title_id()).unwrap().rect.center().x;
        let press = |app: &mut App, pos| {
            for pressed in [true, false] {
                frame(app, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }]);
            }
        };
        let hit = (20..75).map(|k| Pos2::new(x, k as f32 * 10.0)).find(|&pos| {
            press(&mut app, pos);
            app.vault.notes[i].text != block(" 1")
        });
        assert_eq!(app.vault.notes[i].text, block(" 2"));
        assert!(app.dirty_since.is_some());
        // The same circle again clears the value.
        press(&mut app, hit.unwrap());
        assert_eq!(app.vault.notes[i].text, block(""));
        // The trash can in the corner, then Ctrl+Z.
        open("Scale", false, false);
        frame(&mut app, vec![]);
        let trash = (20..60).flat_map(|y| (20..23).map(move |k| Pos2::new(x + 10.0 * k as f32, y as f32 * 10.0))).find(|&pos| {
            press(&mut app, pos);
            let gone = !app.vault.notes[i].text.contains("graph-scale");
            if !gone {
                app.vault.notes[i].text = block("");
                app.live = None;
                open("Scale", false, false);
                frame(&mut app, vec![]);
            }
            gone
        });
        assert!(trash.is_some());
        assert_eq!(app.vault.notes[i].text, "before\nafter\n");
        frame(&mut app, vec![]);
        frame(&mut app, vec![egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }]);
        assert_eq!(app.vault.notes[i].text, block(""));
    }

    /// A note whose file can't be written keeps its text through a tab change and is saved once it can be.
    #[test]
    fn names_links_and_other_programs() {
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        for n in ["Box/In", "Box/Sub/Deep", "In"] {
            app.vault.create(n, "x").unwrap();
        }
        let open = |a: &mut App, n: &str| {
            let i = a.vault.notes.iter().position(|x| x.name == n);
            a.select(i, false);
        };
        let name = |a: &App| a.vault.notes[a.current.unwrap()].name.clone();
        // A name with nothing usable in it changes nothing.
        open(&mut app, "Box/In");
        app.rename = "???".into();
        app.rename_current();
        assert_eq!((name(&app).as_str(), app.rename.as_str()), ("Box/In", "In"));
        // [text](x.md) starts at the note's own folder.
        for (link, to) in [("Sub/Deep.md", "Box/Sub/Deep"), ("../In.md", "Box/In"), ("../../In.md", "In"), ("Box/In.md", "Box/In"), ("./New.md", "Box/New")] {
            app.open_link(link, false);
            assert_eq!(name(&app), to, "{link}");
        }
        // Widths belong to one note of one vault; ones an older version saved by name find their note.
        app.set.widths = vec![("Box/In".into(), 70.0), ("Elsewhere".into(), 20.0)];
        let root = app.vault.root.clone();
        app.trash_note(showcase::SHOWCASE);
        app.open_vault(root.clone());
        assert!(app.vault.find(showcase::SHOWCASE).is_none(), "the showcase came back");
        open(&mut app, "Box/In");
        assert_eq!((app.note_width(), app.set.widths[0].0.clone()), (70.0, app.vault.notes[app.current.unwrap()].path.display().to_string()));
        open(&mut app, "In");
        assert_eq!(app.note_width(), app.set.width);
        // Coming back to the window shows what changed meanwhile, in the open note too.
        std::fs::write(root.join("In.md"), "from the phone").unwrap();
        std::fs::write(root.join("A first.md"), "new").unwrap();
        app.undo.push("x".into());
        app.rescan();
        assert_eq!((name(&app).as_str(), app.vault.notes[app.current.unwrap()].text.as_str(), app.undo.len()), ("In", "from the phone", 0));
        assert!(app.vault.find("A first").is_some());
        // Changed in both places: ours stays, and a message says where the other one is.
        std::fs::write(root.join("In.md"), "phone again, longer").unwrap();
        let i = app.current.unwrap();
        app.vault.notes[i].modified = SystemTime::UNIX_EPOCH;
        app.vault.notes[i].text = "typed".into();
        app.touch(i);
        app.rescan();
        assert!(app.status.contains("other version is in .trash"), "{}", app.status);
        assert_eq!((std::fs::read_to_string(root.join("In.md")).unwrap(), std::fs::read_to_string(root.join(".trash/In.md")).unwrap()), ("typed".into(), "phone again, longer".into()));
    }

    #[test]
    fn typing_without_a_pause_is_saved_too() {
        let ctx = egui::Context::default();
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        let i = app.vault.create("Long", "").unwrap();
        let path = app.vault.notes[i].path.clone();
        app.save_in_time(&ctx);
        app.vault.notes[i].text = "typing".into();
        app.touch(i);
        app.save_in_time(&ctx);
        assert!(app.dirty_since.is_some(), "not at every key");
        app.saved_at -= Duration::from_secs(6);
        app.touch(i);
        app.save_in_time(&ctx);
        assert!(app.dirty_since.is_none());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "typing");
    }

    #[test]
    fn rescued_files_are_mentioned() {
        let dir = shot_dir().join("unsaved");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(rescued(&dir), None);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(rescued(&dir), None);
        std::fs::write(dir.join("Trip.board.json"), "{}").unwrap();
        assert!(rescued(&dir).unwrap().contains(&dir.display().to_string()));
    }

    #[test]
    fn failed_saves_are_retried() {
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        let a = app.vault.create("Locked", "old").unwrap();
        app.select(Some(a), false);
        let path = app.vault.notes[a].path.clone();
        let lock = |on: bool| {
            let mut p = std::fs::metadata(&path).unwrap().permissions();
            p.set_readonly(on);
            std::fs::set_permissions(&path, p).unwrap();
        };
        lock(true);
        app.vault.notes[a].text = "new".into();
        app.touch(a);
        app.flush();
        assert!(app.status.starts_with(COULD_NOT_SAVE) && app.dirty_since.is_some());
        // Neither another note, nor coming back, nor another vault loses the text or touches the other note.
        let ideas = app.vault.find("Ideas").unwrap();
        let before = app.vault.notes[ideas].modified;
        app.select(Some(ideas), false);
        app.vault.notes[a].modified = SystemTime::UNIX_EPOCH;
        app.select(Some(a), false);
        app.open_vault(std::env::temp_dir().join("celadon-not-opened"));
        assert_eq!((app.vault.notes[a].text.as_str(), app.vault.notes[a].unsaved), ("new", true));
        assert_eq!(app.vault.notes[ideas].modified, before);
        let copy = app.vault.rescue(a, None).unwrap();
        assert_eq!(std::fs::read_to_string(copy).unwrap(), "new");
        // Nor does deleting it.
        app.trash_note("Locked");
        assert!(app.vault.find("Locked").is_some() && app.status.starts_with(COULD_NOT_SAVE), "{}", app.status);
        lock(false);
        app.flush();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert!(app.dirty_since.is_none() && app.status.contains("other version is in .trash"));
        // A link to a file never makes a note.
        let n = app.vault.notes.len();
        app.open_link("photo.png", false);
        assert_eq!(app.vault.notes.len(), n);
    }

    fn title_id() -> egui::Id {
        egui::Id::unique("title")
    }

    fn title_y(ctx: &egui::Context) -> f32 {
        ctx.read_response(title_id()).unwrap().rect.top()
    }
}

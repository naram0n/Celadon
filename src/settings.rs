//! Settings: what is kept (in the app's own folder, never in the vault) and the window that shows it, laid out like the original's.

use crate::*;
use eframe::egui::{Key, KeyboardShortcut, Modifiers};

/// Every on/off setting, in the order of `FLAGS`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum F {
    FocusTabs,
    ModeStatus,
    Title,
    Divider,
    Readable,
    Strict,
    Numbers,
    Pair,
    PairMarkdown,
    SmartLists,
    Tabs,
    Bionic,
    HidePointer,
    Relink,
    AllFiles,
    Confirm,
    QuickFont,
    TabTitle,
    Bookmarks,
    Palette,
    Slash,
    Words,
    Toolbar,
    WidthSlider,
    HomePath,
    HomeBookmarks,
    RandomNewTab,
}

/// (setting, name in the settings file, label, description, on at first)
pub const FLAGS: [(F, &str, &str, &str, bool); 27] = [
    (F::FocusTabs, "focus-tabs", "Always focus new tabs", "When you open a link in a new tab, switch to it immediately.", true),
    (F::ModeStatus, "mode-status", "Show editing mode in status bar", "Adds an editing mode toggle to the status bar.", true),
    (F::Title, "inline-title", "Inline title", "Displays the filename as a title at the top of the note. Edit it to rename the note.", true),
    (F::Divider, "title-divider", "Line below title", "Draws a divider between the title and the note.", true),
    (F::Readable, "readable", "Readable line length", "Limits the width of notes, so lines stay easy to read.", true),
    (F::Strict, "strict-breaks", "Strict line breaks", "Reading view ignores single line breaks, as Markdown specifies. Turn off to make them visible.", false),
    (F::Numbers, "line-numbers", "Show line numbers", "Shows line numbers beside the note.", false),
    (F::Pair, "pair-brackets", "Auto-pair brackets", "Pairs brackets and quotes automatically.", true),
    (F::PairMarkdown, "pair-markdown", "Auto-pair Markdown syntax", "Pairs symbols for bold, italic and code automatically.", true),
    (F::SmartLists, "smart-lists", "Smart lists", "Enter continues a list with the next bullet, number or checkbox.", true),
    (F::Tabs, "indent-tabs", "Indent using tabs", "Tab inserts a tab. Turn off to indent with 4 spaces.", true),
    (F::Bionic, "bionic-reading", "Bionic reading", "Bolds the start of each word.", false),
    (F::HidePointer, "hide-pointer", "Hide pointer while typing", "The mouse pointer comes back when you move it.", true),
    (F::Relink, "relink", "Automatically update internal links", "Renaming a note also changes the links to it in your other notes.", false),
    (F::AllFiles, "all-files", "Show all file types", "Lists pictures, PDFs and other files in the explorer. They open in their own programs.", true),
    (F::Confirm, "confirm-delete", "Confirm file deletion", "Asks before deleting a file.", true),
    (F::QuickFont, "quick-font", "Quick font size adjustment", "Ctrl+scroll changes the font size.", true),
    (F::TabTitle, "tab-title", "Show tab title bar", "Shows the header with the note's name at the top of the tab.", true),
    (F::Bookmarks, "bookmarks-on", "Bookmarks", "Keep the notes you use most in one list.", true),
    (F::Palette, "palette-on", "Command palette", "Run any command by typing its name.", true),
    (F::Slash, "slash-on", "Slash commands", "Type / while editing to pick a command.", true),
    (F::Words, "words-on", "Word count", "Shows words and characters in the status bar.", true),
    (F::Toolbar, "toolbar", "Show the toolbar", "Shows the formatting toolbar above notes.", true),
    (F::WidthSlider, "width-slider", "Status bar slider", "Changes the width of the open note from the status bar.", true),
    (F::HomePath, "home-path", "Show file path", "Shows the folder below each search result.", true),
    (F::HomeBookmarks, "home-bookmarks", "Show bookmarked files", "Shows bookmarked files under the search bar.", true),
    (F::RandomNewTab, "random-new-tab", "Open in new tab", "Opens the random note in a new tab.", false),
];

const HOTKEYS: [(&str, &str); 8] = [("app:new-note", "Ctrl+N"), ("app:palette", "Ctrl+P"), ("app:toggle-mode", "Ctrl+E"), ("app:close", "Ctrl+W"), ("app:home", "Ctrl+T"), ("bold", "Ctrl+B"), ("italic", "Ctrl+I"), ("app:settings", "Ctrl+Comma")];

/// Community plugins with a settings page of their own.
const PAGES: [(&str, &str); 3] = [("custom-note-width", "Custom Note Width"), ("editing-toolbar", "Editing Toolbar"), ("media-backlog-tracker", "Media Backlog Tracker")];

/// The pages under "Options".
const OPTIONS: [(Page, &str); 9] = [(Page::General, "General"), (Page::Editor, "Editor"), (Page::Files, "Files and links"), (Page::Appearance, "Appearance"), (Page::Home, "Home tab"), (Page::Random, "Random note"), (Page::Hotkeys, "Hotkeys"), (Page::Core, "Core plugins"), (Page::Community, "Community plugins")];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    General,
    Editor,
    Files,
    Appearance,
    Home,
    Random,
    Hotkeys,
    Core,
    Community,
    Plugin(&'static str),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    flags: [bool; FLAGS.len()],
    /// "system", "light" or "dark".
    pub scheme: String,
    pub accent: [u8; 3],
    pub font_size: f32,
    pub zoom: f32,
    /// Points a wheel notch scrolls.
    pub scroll: f32,
    pub fixation: u32,
    pub width: f32,
    pub widths: Vec<(String, f32)>,
    pub disabled: Vec<String>,
    pub toolbar_hidden: Vec<String>,
    /// The toolbar is folded up to its arrow, for every note.
    pub folded: bool,
    /// Full paths of bookmarked notes, so every vault has its own.
    pub bookmarks: Vec<String>,
    /// Icons given to notes and folders: (full path, icon, color as #rrggbb or empty).
    pub icons: Vec<(String, String, String)>,
    pub hotkeys: Vec<(String, KeyboardShortcut)>,
    /// "explorer", "vault", "current" or "folder" (then `new_folder`).
    pub new_in: String,
    pub new_folder: String,
    pub delete_forever: bool,
    /// Folders left out of search, separated by commas.
    pub excluded: String,
    /// "visible", "hidden" or "source".
    pub properties: String,
    pub open_editing: bool,
    /// Size of the logo on the Home tab, in %.
    pub logo_size: f32,
    /// Notes, files and folders arranged by hand in the explorer, by full path. Those not in here come after, by name.
    pub order: Vec<String>,
    /// Text colors given to notes and folders in the explorer: (full path, #rrggbb).
    pub colors: Vec<(String, String)>,
    /// Names shown for vaults instead of their folder's: (full path, name).
    pub names: Vec<(String, String)>,
    /// Text colors of all other folders and notes; empty for the theme's.
    pub folder_color: String,
    pub note_color: String,
    /// Folders the random note never comes from, separated by commas.
    pub random_skip: String,
    /// Keys for covers from TMDB and SteamGridDB; empty for the ones in the vault.
    pub media_keys: [String; 2],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            flags: FLAGS.map(|f| f.4),
            scheme: "dark".into(),
            accent: DEFAULT_ACCENT,
            font_size: 16.0,
            zoom: 1.0,
            scroll: 120.0,
            fixation: 3,
            width: 50.0,
            widths: Vec::new(),
            disabled: Vec::new(),
            toolbar_hidden: Vec::new(),
            folded: false,
            bookmarks: Vec::new(),
            icons: Vec::new(),
            hotkeys: HOTKEYS.iter().map(|(c, k)| (c.to_string(), parse_keys(k).unwrap())).collect(),
            new_in: "explorer".into(),
            new_folder: String::new(),
            delete_forever: false,
            excluded: String::new(),
            properties: "visible".into(),
            open_editing: false,
            logo_size: 100.0,
            order: Vec::new(),
            colors: Vec::new(),
            names: Vec::new(),
            folder_color: String::new(),
            note_color: String::new(),
            random_skip: String::new(),
            media_keys: Default::default(),
        }
    }
}

pub fn app_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME")).map(|d| PathBuf::from(d).join("celadon"))
}

/// "Ctrl+Shift+K" to a shortcut; `show_keys` is the way back.
fn parse_keys(s: &str) -> Option<KeyboardShortcut> {
    let mut parts: Vec<&str> = s.split('+').collect();
    let key = Key::from_name(parts.pop()?)?;
    let mut m = Modifiers::NONE;
    for p in parts {
        m = m | match p {
            "Ctrl" => Modifiers::COMMAND,
            "Alt" => Modifiers::ALT,
            "Shift" => Modifiers::SHIFT,
            _ => return None,
        };
    }
    Some(KeyboardShortcut::new(m, key))
}

fn show_keys(k: &KeyboardShortcut) -> String {
    let m = k.modifiers;
    let parts = [(m.command, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Shift+")];
    parts.iter().filter(|p| p.0).map(|p| p.1).collect::<String>() + k.logical_key.name()
}

/// Is note `name` inside one of the comma-separated `folders`?
pub fn in_folders(name: &str, folders: &str) -> bool {
    let name = name.to_lowercase();
    folders.split(',').map(|f| f.trim().trim_matches('/').to_lowercase()).filter(|f| !f.is_empty()).any(|f| name.starts_with(&(f + "/")))
}

impl Settings {
    pub fn is(&self, f: F) -> bool {
        self.flags[f as usize]
    }

    pub fn flip(&mut self, f: F) {
        self.flags[f as usize] ^= true;
    }

    /// Only a missing file means default settings: saving those over a file that can't be read right now would lose it.
    pub fn load() -> std::io::Result<Self> {
        app_dir().map_or(Ok(Self::default()), |d| Self::read(&d.join("settings.txt")))
    }

    fn read(file: &std::path::Path) -> std::io::Result<Self> {
        let mut tries = 0;
        loop {
            match std::fs::read(file) {
                Ok(b) => return Ok(Self::parse(&String::from_utf8_lossy(&b))),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
                Err(e) if tries == 10 => return Err(e),
                // A backup or virus scanner is done with it in a moment.
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
            }
            tries += 1;
        }
    }

    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        let list = |v: &str| v.split('|').filter(|x| !x.is_empty()).map(String::from).collect::<Vec<_>>();
        let num = |v: &str, lo: f32, hi: f32, or: f32| v.parse::<f32>().ok().filter(|n| n.is_finite()).unwrap_or(or).clamp(lo, hi);
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k {
                "light" if v == "1" => s.scheme = "light".into(), // older files
                "scheme" => s.scheme = v.into(),
                "accent" => s.accent = graphs::color(v).map(|c| [c.r(), c.g(), c.b()]).unwrap_or(DEFAULT_ACCENT),
                "font_size" => s.font_size = num(v, 10.0, 30.0, 16.0),
                "zoom" => s.zoom = num(v, 0.5, 2.5, 1.0),
                "scroll" => s.scroll = num(v, 20.0, 400.0, 120.0),
                "fixation" => s.fixation = num(v, 1.0, 5.0, 3.0) as u32,
                "width" => s.width = num(v, 10.0, 100.0, 50.0),
                "disabled" => s.disabled = list(v),
                "toolbar_hidden" => s.toolbar_hidden = list(v),
                "toolbar_folded" => s.folded = v == "1",
                "bookmarks" => s.bookmarks = list(v),
                "icons" => s.icons = list(v).iter().filter_map(|e| e.rsplit_once('~').and_then(|(e, c)| e.rsplit_once('~').map(|(p, i)| (p.into(), i.into(), c.into())))).collect(),
                "hotkeys" => s.hotkeys = list(v).iter().filter_map(|e| e.split_once('~').and_then(|(c, k)| Some((c.to_string(), parse_keys(k)?)))).collect(),
                "new_in" => s.new_in = v.into(),
                "new_folder" => s.new_folder = v.into(),
                "delete_forever" => s.delete_forever = v == "1",
                "excluded" => s.excluded = v.into(),
                "properties" => s.properties = v.into(),
                "open_editing" => s.open_editing = v == "1",
                "logo_size" => s.logo_size = num(v, 25.0, 400.0, 100.0),
                "order" => s.order = list(v),
                "names" => s.names = list(v).iter().filter_map(|e| e.rsplit_once('~').map(|(p, n)| (p.into(), n.into()))).collect(),
                "colors" => s.colors = list(v).iter().filter_map(|e| e.rsplit_once('~').map(|(p, c)| (p.into(), c.into()))).collect(),
                "folder_color" => s.folder_color = v.into(),
                "note_color" => s.note_color = v.into(),
                "tmdb_key" => s.media_keys[0] = v.into(),
                "steamgriddb_key" => s.media_keys[1] = v.into(),
                "random_skip" => s.random_skip = v.into(),
                "widths" => s.widths = list(v).iter().filter_map(|e| e.rsplit_once('~').and_then(|(n, w)| Some((n.to_string(), w.parse().ok()?)))).collect(),
                _ => {
                    if let Some(i) = FLAGS.iter().position(|f| f.1 == k) {
                        s.flags[i] = v == "1";
                    }
                }
            }
        }
        s
    }

    fn to_text(&self) -> String {
        let b = |x: bool| if x { "1" } else { "0" }.to_string();
        let [r, g, bl] = self.accent;
        let pairs = [
            ("scheme", self.scheme.clone()),
            ("accent", format!("#{r:02x}{g:02x}{bl:02x}")),
            ("font_size", self.font_size.to_string()),
            ("zoom", self.zoom.to_string()),
            ("scroll", self.scroll.to_string()),
            ("fixation", self.fixation.to_string()),
            ("width", self.width.to_string()),
            ("widths", self.widths.iter().map(|(n, w)| format!("{n}~{w}")).collect::<Vec<_>>().join("|")),
            ("disabled", self.disabled.join("|")),
            ("toolbar_hidden", self.toolbar_hidden.join("|")),
            ("toolbar_folded", b(self.folded)),
            ("bookmarks", self.bookmarks.join("|")),
            ("icons", self.icons.iter().map(|(p, i, c)| format!("{p}~{i}~{c}")).collect::<Vec<_>>().join("|")),
            ("hotkeys", self.hotkeys.iter().map(|(c, k)| format!("{c}~{}", show_keys(k))).collect::<Vec<_>>().join("|")),
            ("new_in", self.new_in.clone()),
            ("new_folder", self.new_folder.clone()),
            ("delete_forever", b(self.delete_forever)),
            ("excluded", self.excluded.clone()),
            ("properties", self.properties.clone()),
            ("open_editing", b(self.open_editing)),
            ("logo_size", self.logo_size.to_string()),
            ("order", self.order.join("|")),
            ("names", self.names.iter().map(|(p, n)| format!("{p}~{n}")).collect::<Vec<_>>().join("|")),
            ("colors", self.colors.iter().map(|(p, c)| format!("{p}~{c}")).collect::<Vec<_>>().join("|")),
            ("folder_color", self.folder_color.clone()),
            ("note_color", self.note_color.clone()),
            ("random_skip", self.random_skip.clone()),
            ("tmdb_key", self.media_keys[0].clone()),
            ("steamgriddb_key", self.media_keys[1].clone()),
        ];
        pairs.into_iter().chain(FLAGS.iter().zip(self.flags).map(|(f, on)| (f.1, b(on)))).map(|(k, v)| format!("{k}={v}\n")).collect()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(dir) = app_dir() else { return Ok(()) };
        std::fs::create_dir_all(&dir)?;
        crate::vault::write_safe(&dir.join("settings.txt"), &self.to_text())
    }

    /// Rows for on/off settings.
    fn flags(&mut self, ui: &mut egui::Ui, flags: &[F]) {
        for &f in flags {
            let (_, _, name, desc, _) = FLAGS[f as usize];
            row(ui, name, desc, |ui| {
                toggle(ui, &mut self.flags[f as usize], name);
            });
        }
    }
}

// ---------------------------------------------------------------- the window

/// One setting: name and description on the left, its control on the right, a line below.
fn row(ui: &mut egui::Ui, name: &str, desc: &str, control: impl FnOnce(&mut egui::Ui)) {
    if let Some(mut f) = Filter::get(ui) {
        let text = format!("{} {name} {desc}", f.page).to_lowercase();
        if !f.words.iter().all(|w| text.contains(w)) {
            return;
        }
        if f.found == 0 {
            title(ui, f.page);
        }
        f.found += 1;
        ui.data_mut(|d| d.insert_temp(Filter::id(), f));
    }
    let p = pal();
    let w = ui.available_width();
    let text = |ui: &mut egui::Ui, width: f32| {
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(name).size(15.0).color(p.text));
            if !desc.is_empty() {
                ui.label(RichText::new(desc).size(12.5).color(p.muted));
            }
        });
    };
    let side = egui::Layout::right_to_left(egui::Align::Center);
    if w < 300.0 {
        // No room beside each other on a phone.
        text(ui, w);
        ui.allocate_ui_with_layout(Vec2::new(w, 28.0), side, control);
    } else {
        ui.horizontal(|ui| {
            text(ui, (w - 270.0).max(w * 0.5));
            ui.with_layout(side, control);
        });
    }
    ui.add_space(8.0);
    line(ui, p.border);
    ui.add_space(8.0);
}

/// A heading inside a page. Search results only name the page.
fn heading(ui: &mut egui::Ui, t: &str) {
    if Filter::get(ui).is_none() {
        title(ui, t);
    }
}

/// While the settings are searched: `row` leaves out what doesn't match. Kept in egui's memory for the page being drawn.
#[derive(Clone)]
struct Filter {
    words: Vec<String>,
    page: &'static str,
    found: usize,
}

impl Filter {
    fn id() -> egui::Id {
        egui::Id::unique("settings-filter")
    }

    fn get(ui: &egui::Ui) -> Option<Self> {
        ui.data(|d| d.get_temp(Self::id()))
    }
}

fn title(ui: &mut egui::Ui, t: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(t).font(bold(16.0)).color(pal().text));
    ui.add_space(8.0);
}

/// The original's pill switch. True when it was just switched.
fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), egui::Sense::click());
    if r.clicked() {
        *on = !*on;
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, label));
    let t = ui.ctx().animate_bool(r.id, *on);
    ui.painter().rect_filled(rect, 11.0, if *on { accent() } else { pal().border });
    if r.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), 13.0, Stroke::new(1.5, pal().text), egui::StrokeKind::Outside);
    }
    ui.painter().circle_filled(Pos2::new(egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t), rect.center().y), 8.0, Color32::WHITE);
    r.clicked()
}

fn pick(ui: &mut egui::Ui, id: &str, value: &mut String, options: &[(&str, &str)]) {
    let shown = options.iter().find(|o| o.0 == value).map(|o| o.1).unwrap_or("");
    ui.visuals_mut().widgets.inactive.weak_bg_fill = pal().hover;
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(200.0).show_ui(ui, |ui| {
        for (v, label) in options {
            ui.selectable_value(value, v.to_string(), *label);
        }
    });
}

fn text(ui: &mut egui::Ui, value: &mut String, hint: &str) {
    ui.add(egui::TextEdit::singleline(value).hint_text(hint).background_color(pal().panel).desired_width(240.0));
}

fn button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(egui::Button::new(label).fill(pal().hover)).clicked()
}

/// Switches for items that are shown unless they are in `hidden`.
fn show_list(ui: &mut egui::Ui, hidden: &mut Vec<String>, items: &[(&str, &str)]) {
    for (id, label) in items {
        row(ui, label, "", |ui| {
            let mut on = !hidden.iter().any(|h| h == id);
            if toggle(ui, &mut on, label) {
                hidden.retain(|h| h != id);
                if !on {
                    hidden.push(id.to_string());
                }
            }
        });
    }
}

impl App {
    pub fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(mut page) = self.settings else { return };
        let before = self.set.clone();
        let p = pal();
        let mut open = true;
        let mut vault = None;
        let screen = ctx.content_rect();
        let size = Vec2::new(980.0, 680.0).min(screen.size() - if self.narrow { Vec2::new(16.0, 60.0) } else { Vec2::new(60.0, 100.0) });
        let frame = egui::Frame::window(&ctx.global_style()).fill(p.bg).inner_margin(0.0);
        let window = egui::Window::new("Settings").id(egui::Id::unique("settings")).open(&mut open).frame(frame).title_frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 8))).collapsible(false);
        window.default_size(size).min_size(size.min(Vec2::new(560.0, 320.0))).default_pos(screen.center() - size / 2.0 - Vec2::new(0.0, 20.0)).show(ctx, |ui| {
            let side = egui::Frame::new().fill(p.panel).inner_margin(egui::Margin::symmetric(10, 4));
            let mut picked = false;
            egui::Panel::left("settings-nav").exact_size(if self.narrow { 120.0 } else { 210.0 }).resizable(false).frame(side).show(ui, |ui| {
                ui.add_space(6.0);
                chrome::search_box(ui, &mut self.settings_query, "Search settings...", p.bg);
                let searching = !self.settings_query.trim().is_empty();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let mut nav = |ui: &mut egui::Ui, to: Page, label: &str| {
                        let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), egui::Sense::click());
                        let on = page == to && !searching;
                        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, label));
                        if on || r.hovered() || r.has_focus() {
                            ui.painter().rect_filled(rect, 4.0, p.hover);
                        }
                        ui.painter().text(rect.left_center() + Vec2::new(10.0, 0.0), egui::Align2::LEFT_CENTER, label, FontId::proportional(13.5), if on { p.text } else { p.muted });
                        if r.clicked() {
                            page = to;
                            picked = true;
                        }
                    };
                    let group = |ui: &mut egui::Ui, t: &str| {
                        ui.add_space(10.0);
                        ui.label(RichText::new(t).font(bold(12.0)).color(p.faint));
                        ui.add_space(3.0);
                    };
                    group(ui, "Options");
                    for (to, label) in OPTIONS {
                        nav(ui, to, label);
                    }
                    group(ui, "Community plugins");
                    for (id, label) in PAGES.iter().filter(|x| self.on(x.0)) {
                        nav(ui, Page::Plugin(id), label);
                    }
                });
            });
            if picked {
                self.settings_query.clear();
            }
            let main = egui::Frame::new().fill(p.bg).inner_margin(egui::Margin { left: if self.narrow { 10 } else { 28 }, right: 4, top: 4, bottom: 8 });
            egui::CentralPanel::default().frame(main).show(ui, |ui| {
                let q = self.settings_query.trim().to_lowercase();
                egui::ScrollArea::vertical().id_salt(("settings", if q.is_empty() { format!("{page:?}") } else { "search".into() })).auto_shrink([false, false]).show(ui, |ui| {
                    egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 16, top: 8, bottom: 20 }).show(ui, |ui| {
                        if q.is_empty() {
                            self.settings_page(ui, &mut page, &mut vault);
                        } else {
                            self.settings_results(ui, &q, &mut page, &mut vault);
                        }
                    });
                });
            });
        });
        if self.set != before {
            self.hits_for = None; // excluded folders may have changed
            self.save_settings();
        }
        if let Some(v) = vault.take_if(|v| !v.is_dir()) {
            self.status = format!("There is no folder {}", v.display());
        }
        if let Some(v) = vault {
            self.open_vault(v.clone());
            // Only a vault that was picked is opened again next time.
            if let Some(f) = last_vault_file().filter(|_| self.screenshot.is_none() && self.vault.root == v) {
                let _ = std::fs::create_dir_all(f.parent().unwrap());
                let _ = std::fs::write(f, v.display().to_string());
            }
        }
        if !open {
            self.settings_query.clear();
            self.installed = None;
        }
        if !open || (page != Page::Hotkeys && self.settings_query.trim().is_empty()) {
            self.capture = None;
        }
        self.settings = open.then_some(page);
    }

    /// The rows of every page that have all words of `q` in their name, description or page name.
    fn settings_results(&mut self, ui: &mut egui::Ui, q: &str, page: &mut Page, vault: &mut Option<PathBuf>) {
        let words: Vec<String> = q.split_whitespace().map(String::from).collect();
        let pages: Vec<(Page, &'static str)> = OPTIONS.into_iter().chain(PAGES.iter().filter(|x| self.on(x.0)).map(|x| (Page::Plugin(x.0), x.1))).collect();
        self.settings_found = 0;
        for (from, label) in pages {
            ui.data_mut(|d| d.insert_temp(Filter::id(), Filter { words: words.clone(), page: label, found: 0 }));
            let mut to = from;
            ui.push_id(label, |ui| self.settings_page(ui, &mut to, vault));
            self.settings_found += Filter::get(ui).map_or(0, |f| f.found);
            if to != from {
                // A button in the results leads to a page.
                *page = to;
                self.settings_query.clear();
            }
        }
        ui.data_mut(|d| d.remove::<Filter>(Filter::id()));
        if self.settings_found == 0 {
            ui.label(RichText::new("No settings match.").color(pal().faint));
        }
    }

    fn settings_page(&mut self, ui: &mut egui::Ui, page: &mut Page, vault: &mut Option<PathBuf>) {
        let p = pal();
        let s = &mut self.set;
        match *page {
            Page::General => {
                row(ui, &format!("Version {}", env!("CARGO_PKG_VERSION")), "Celadon keeps your notes on this computer.", |_| {});
                row(ui, "Vault folder", "Any folder of Markdown files works, including a vault made with the original app. These settings stay in this app's own folder.", |ui| {
                    let go = button(ui, "Open");
                    let r = ui.add(egui::TextEdit::singleline(&mut self.vault_input).background_color(p.panel).desired_width(190.0));
                    if go || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                        *vault = Some(PathBuf::from(self.vault_input.trim()));
                    }
                });
            }
            Page::Editor => {
                s.flags(ui, &[F::FocusTabs]);
                let mut view = if s.open_editing { "editing" } else { "reading" }.to_string();
                let about = "Reading shows the formatted note and turns the line you click into text you can edit. Editing shows the Markdown of the whole note.";
                row(ui, "Default view for new tabs", about, |ui| pick(ui, "view", &mut view, &[("reading", "Reading view"), ("editing", "Editing view")]));
                s.open_editing = view == "editing";
                s.flags(ui, &[F::ModeStatus]);
                heading(ui, "Display");
                s.flags(ui, &[F::Title, F::Divider, F::Readable, F::Strict]);
                row(ui, "Properties in document", "How the properties at the top of a note are shown.", |ui| pick(ui, "properties", &mut s.properties, &[("visible", "Visible"), ("hidden", "Hidden"), ("source", "Source")]));
                s.flags(ui, &[F::Numbers, F::Bionic]);
                row(ui, "Fixation strength", "Bionic reading: how many letters per word are bold (1 = light, 5 = heavy).", |ui| {
                    ui.add(egui::Slider::new(&mut s.fixation, 1..=5));
                });
                heading(ui, "Behavior");
                s.flags(ui, &[F::Pair, F::PairMarkdown, F::SmartLists, F::Tabs, F::HidePointer]);
                row(ui, "Scrolling speed", "How far one step of the mouse wheel moves.", |ui| {
                    ui.add(egui::Slider::new(&mut s.scroll, 20.0..=400.0).step_by(10.0));
                });
            }
            Page::Files => {
                let places = [("explorer", "Folder open in the explorer"), ("vault", "Vault folder"), ("current", "Same folder as current file"), ("folder", "In the folder specified below")];
                row(ui, "Default location for new notes", "Where newly created notes are placed.", |ui| pick(ui, "new-in", &mut s.new_in, &places));
                if s.new_in == "folder" {
                    row(ui, "Folder to create new notes in", "Newly created notes will appear under this folder.", |ui| text(ui, &mut s.new_folder, "Example: folder 1/folder 2"));
                }
                heading(ui, "Links");
                s.flags(ui, &[F::Relink, F::AllFiles]);
                heading(ui, "Trash");
                s.flags(ui, &[F::Confirm]);
                let mut to = if s.delete_forever { "forever" } else { "trash" }.to_string();
                row(ui, "Deleted files", "What happens to a file after you delete it.", |ui| pick(ui, "deleted", &mut to, &[("trash", "Move to vault trash (.trash)"), ("forever", "Permanently delete")]));
                s.delete_forever = to == "forever";
                heading(ui, "Advanced");
                row(ui, "Excluded files", "Folders to leave out of search, separated by commas.", |ui| text(ui, &mut s.excluded, "Archive, Old/Drafts"));
            }
            Page::Appearance => {
                row(ui, "Base color scheme", "The app's theme: light, dark or the same as the system.", |ui| pick(ui, "scheme", &mut s.scheme, &[("system", "Adapt to system"), ("light", "Light"), ("dark", "Dark")]));
                row(ui, "Accent color", "Choose the accent color used throughout the app.", |ui| {
                    ui.color_edit_button_srgb(&mut s.accent);
                    if s.accent != DEFAULT_ACCENT && button(ui, "Reset") {
                        s.accent = DEFAULT_ACCENT;
                    }
                });
                heading(ui, "Font");
                row(ui, "Font size", "Font size in pixels that affects editing and reading views.", |ui| {
                    ui.add(egui::Slider::new(&mut s.font_size, 10.0..=30.0).step_by(1.0));
                });
                s.flags(ui, &[F::QuickFont]);
                heading(ui, "File explorer");
                row(ui, "Folder text color", "For folders without a color of their own (right-click one to give it that).", |ui| {
                    blocks::color_field(ui, &mut s.folder_color, p.text);
                });
                row(ui, "Note text color", "For notes and other files without a color of their own.", |ui| {
                    blocks::color_field(ui, &mut s.note_color, p.text);
                });
                heading(ui, "Interface");
                s.flags(ui, &[F::TabTitle]);
                heading(ui, "Advanced");
                // Ctrl+plus and Ctrl+minus change the zoom too, so `draw` is what saves it.
                row(ui, "Zoom level", "Controls the overall zoom level of the app.", |ui| {
                    let z = ui.ctx().zoom_factor();
                    for (label, to) in [("Reset", 1.0), ("+", z + 0.1), ("-", z - 0.1)] {
                        if button(ui, label) {
                            ui.ctx().set_zoom_factor(to.clamp(0.5, 2.5));
                        }
                    }
                    ui.label(format!("{:.0}%", z * 100.0));
                });
            }
            Page::Home => {
                row(ui, "Logo size", "How large the logo above the search box is.", |ui| {
                    ui.add(egui::Slider::new(&mut s.logo_size, 25.0..=400.0).suffix("%").step_by(5.0));
                });
                s.flags(ui, &[F::HomePath, F::HomeBookmarks]);
            }
            Page::Hotkeys => self.hotkeys_page(ui),
            Page::Core => s.flags(ui, &[F::Bookmarks, F::Palette, F::Slash, F::Words]),
            Page::Community => {
                row(ui, "Installed plugins", "These run natively in this app; it does not run the plugins' JavaScript.", |_| {});
                for pl in self.installed.get_or_insert_with(|| plugins::installed(&self.vault.root)).iter() {
                    let native = plugins::native(&pl.id);
                    let by = if pl.author.is_empty() { String::new() } else { format!(" by {}", pl.author) };
                    let about = format!("Version {}{by}\n{}", pl.version, native.unwrap_or(&pl.description));
                    row(ui, &pl.name, &about, |ui| {
                        if native.is_none() {
                            ui.label(RichText::new("No version for this app yet").size(12.0).color(p.faint));
                            return;
                        }
                        let mut on = !s.disabled.contains(&pl.id);
                        if toggle(ui, &mut on, &pl.name) {
                            s.disabled.retain(|d| d != &pl.id);
                            if !on {
                                s.disabled.push(pl.id.clone());
                            }
                        }
                        if let Some((id, _)) = PAGES.iter().find(|x| on && x.0 == pl.id) {
                            if icons::button(ui, "settings", "Options", 26.0, p.muted, p.hover, false).clicked() {
                                *page = Page::Plugin(id);
                            }
                        }
                    });
                }
            }
            Page::Plugin("custom-note-width") => {
                row(ui, "Default width", "Width of notes that have none of their own, in % of the editor. Needs readable line length.", |ui| {
                    ui.add(egui::Slider::new(&mut s.width, 10.0..=100.0).suffix("%").step_by(1.0));
                });
                s.flags(ui, &[F::WidthSlider]);
                row(ui, "Notes with their own width", &plural(s.widths.len(), "note"), |ui| {
                    if !s.widths.is_empty() && button(ui, "Reset all") {
                        s.widths.clear();
                    }
                });
            }
            Page::Plugin("media-backlog-tracker") => {
                let from = "Leave empty to use the key saved in the vault by the original plugin.";
                for (k, name, about) in [(0, "TMDB key", "For movie and TV covers. Free: themoviedb.org, Settings, API, \"API Key (v3 auth)\"."), (1, "SteamGridDB key", "For game covers. Free: steamgriddb.com, Preferences, API.")] {
                    row(ui, name, &format!("{about} {from}"), |ui| {
                        // Used once it is typed in full.
                        if ui.add(egui::TextEdit::singleline(&mut s.media_keys[k]).password(true).background_color(p.panel).desired_width(240.0)).lost_focus() {
                            crate::media::open_vault(&self.vault.root, &s.media_keys);
                        }
                    });
                }
                row(ui, "Covers", "Titles are sent to TMDB, SteamGridDB or Open Library (books, no key needed) to find covers, which are then kept on this computer.", |_| {});
            }
            Page::Plugin(_) => {
                s.flags(ui, &[F::Toolbar]);
                heading(ui, "Toolbar commands");
                show_list(ui, &mut s.toolbar_hidden, editor::TOOLBAR);
            }
            Page::Random => {
                s.flags(ui, &[F::RandomNewTab]);
                row(ui, "Select folders to exclude", "Folders the random note never comes from, separated by commas.", |ui| text(ui, &mut s.random_skip, "Archive, Daily"));
            }
        }
    }

    fn hotkeys_page(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        if let Some(cmd) = self.capture {
            let pressed = ui.input_mut(|i| {
                let k = i.events.iter().position(|e| matches!(e, egui::Event::Key { pressed: true, .. }))?;
                match i.events.remove(k) {
                    egui::Event::Key { key, modifiers, .. } => Some((key, modifiers)),
                    _ => None,
                }
            });
            match pressed {
                Some((Key::Escape, _)) => self.capture = None,
                // Plain letters would make typing impossible, so a hotkey needs Ctrl or Alt, or is a function key.
                Some((key, m)) if m.command || m.alt || (key.name().starts_with('F') && key.name().len() > 1) => {
                    let mods = [(m.command, Modifiers::COMMAND), (m.alt, Modifiers::ALT), (m.shift, Modifiers::SHIFT)];
                    let k = KeyboardShortcut::new(mods.iter().filter(|x| x.0).fold(Modifiers::NONE, |a, x| a | x.1), key);
                    self.set.hotkeys.retain(|h| h.1 != k);
                    self.set.hotkeys.push((cmd.to_string(), k));
                    self.capture = None;
                }
                _ => {}
            }
        }
        let searching = Filter::get(ui).is_some();
        if !searching {
            row(ui, "Search hotkeys", "A hotkey belongs to one command: giving it to another moves it.", |ui| text(ui, &mut self.hotkey_query, "Filter..."));
        }
        for c in find_commands(if searching { "" } else { &self.hotkey_query }) {
            row(ui, c.name, "", |ui| {
                let waiting = self.capture == Some(c.id);
                if icons::button(ui, "plus", &format!("Add a hotkey for {}", c.name), 24.0, p.muted, p.hover, waiting).clicked() {
                    self.capture = if waiting { None } else { Some(c.id) };
                }
                if waiting {
                    ui.label(RichText::new("Press hotkey...").color(accent()));
                }
                let mut remove = None;
                for (k, (_, keys)) in self.set.hotkeys.iter().enumerate().filter(|(_, h)| h.0 == c.id) {
                    if button(ui, &format!("{}  ×", show_keys(keys))) {
                        remove = Some(k);
                    }
                }
                if let Some(k) = remove {
                    self.set.hotkeys.remove(k);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_saving() {
        assert!(FLAGS.iter().enumerate().all(|(i, f)| f.0 as usize == i), "FLAGS is out of order");
        let mut s = Settings { folded: true, accent: [1, 2, 3], scheme: "system".into(), logo_size: 150.0, colors: vec![("C:\\v\\a~b".into(), "#00ff00".into())], note_color: "#0000ff".into(), media_keys: ["a1".into(), "b2".into()], names: vec![("C:\\v~1".into(), "My vault".into())], order: vec!["C:\\v\\b".into(), "C:\\v\\a.md".into()], excluded: "A, B/C".into(), widths: vec![("N".into(), 67.0)], bookmarks: vec!["C:\\v\\a=b.md".into()], icons: vec![("C:\\v\\a~b.md".into(), "star".into(), "#ff0000".into()), ("C:\\v\\c".into(), "".into(), "".into())], ..Default::default() };
        s.flags = s.flags.map(|x| !x);
        s.hotkeys.push(("h1".into(), parse_keys("Ctrl+Alt+Shift+F5").unwrap()));
        assert_eq!(Settings::parse(&s.to_text()), s);
        // A file from the previous version still counts.
        let old = Settings::parse("light=1\nreadable=0\nbionic=0\nwidth=67\nwidths=Some Note~67\nhide.tips=1\n");
        assert_eq!((old.scheme.as_str(), old.is(F::Readable), old.is(F::Bionic), old.is(F::Title), old.width), ("light", false, false, true, 67.0));
        assert_eq!(old.hotkeys, Settings::default().hotkeys);
        // No file means defaults. One that can't be read is an error, so defaults are never saved over it.
        let file = std::env::temp_dir().join(format!("celadon-settings-{}", std::process::id()));
        assert_eq!(Settings::read(&file).unwrap(), Settings::default());
        std::fs::create_dir(&file).unwrap();
        assert!(Settings::read(&file).is_err());
        std::fs::remove_dir(&file).unwrap();
        assert!(in_folders("Old/Drafts/x", "Archive, old/drafts/"));
        assert!(!in_folders("Older/x", "Old") && !in_folders("x", ""));
    }
}

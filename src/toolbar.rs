//! The editing toolbar above a note, in groups like a word processor's ribbon, and the windows for symbols and emoji.

use crate::*;
use egui::{PopupCloseBehavior, Response, Ui};

pub const HEIGHT: f32 = 82.0;
/// Its height when only the arrow shows.
pub const FOLDED: f32 = 22.0;
const BTN: f32 = 26.0;
const SIZES: [u32; 16] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 32, 36, 48, 60, 72];
const COLORS: [&str; 24] = [
    "#000000", "#595959", "#a6a6a6", "#ffffff", "#c0504d", "#ff0000", "#ff8c00", "#ffd000", //
    "#92d050", "#00b050", "#00b0f0", "#0070c0", "#1f3fbf", "#7030a0", "#d63af9", "#ff69b4", //
    "#7f6000", "#833c0b", "#375623", "#1f4e79", "#f4b183", "#ffe699", "#c5e0b3", "#bdd7ee",
];
/// The highlighter's own yellow, written as `==text==`; other colors need a tag.
const YELLOW: &str = "#ffd000";
/// (icon, name, command) of the graphs in the two menus.
const GRAPHS: [(&str, &str, &str); 6] = [
    ("chart-pie", "Pie chart", "ins:graph-pie"),
    ("chart-line", "Radar chart", "ins:graph-radar"),
    ("ruler", "Scale", "ins:graph-scale"),
    ("blend", "Venn diagram", "ins:graph-venn"),
    ("circle-dot", "Nested circles", "ins:graph-nested"),
    ("grid-3x3", "Grid", "ins:graph-grid"),
];
const SPECIAL: [(&str, &str, &str); 4] = [
    ("chart-network", "Sankey diagram", "ins:sankey"),
    ("swords", "Warframe build", "ins:warframe-build"),
    ("clapperboard", "Media backlog", "ins:media-tracker"),
    ("palette", "Color palette", "ins:palette"),
];

/// What a frame of the toolbar needs and what was clicked.
struct Bar<'a> {
    hidden: &'a [String],
    look: editor::Look,
    run: Option<String>,
}

fn label_of(id: &str) -> &'static str {
    editor::TOOLBAR.iter().find(|t| t.0 == id).map_or("", |t| t.1)
}

impl Bar<'_> {
    fn has(&self, id: &str) -> bool {
        !self.hidden.iter().any(|h| h == id)
    }

    /// An icon button that runs `cmd`. None when it is hidden in the settings.
    fn button(&mut self, ui: &mut Ui, id: &str, icon: &str, cmd: &str) -> Option<Rect> {
        if !self.has(id) {
            return None;
        }
        let p = pal();
        let on = self.look.on.contains(&id);
        let r = icons::button(ui, icon, label_of(id), BTN, if on { accent() } else { p.text }, p.hover, on);
        if r.clicked() {
            self.run = Some(cmd.into());
        }
        Some(r.rect)
    }

    /// The small arrow beside a button, with its menu.
    fn arrow(&mut self, ui: &mut Ui, id: &str, menu: impl FnOnce(&mut Self, &mut Ui)) {
        if !self.has(id) {
            return;
        }
        let r = small_arrow(ui, &format!("{}: more", label_of(id)));
        egui::Popup::menu(&r).show(|ui| menu(self, ui));
    }

    /// One line of a menu.
    fn item(&mut self, ui: &mut Ui, text: impl Into<egui::WidgetText>, cmd: &str) {
        if ui.add(egui::Button::new(text).min_size(Vec2::new(ui.available_width().min(74.0), 24.0))).clicked() {
            self.run = Some(cmd.into());
        }
    }

    /// A button with a menu of graphs.
    fn graphs(&mut self, ui: &mut Ui, id: &str, icon: &str, name: &str, tip: &str, list: &[(&str, &str, &str)]) {
        if !self.has(id) {
            return;
        }
        let r = wide(ui, icon, name, true, None, tip);
        egui::Popup::menu(&r).show(|ui| {
            for (icon, name, cmd) in list {
                let r = ui.add(egui::Button::new(format!("       {name}")).min_size(Vec2::new(170.0, 28.0)));
                icons::paint(ui.painter(), Rect::from_center_size(r.rect.left_center() + Vec2::new(16.0, 0.0), Vec2::splat(16.0)), icon, accent());
                if r.clicked() {
                    self.run = Some(cmd.to_string());
                }
            }
        });
    }

    /// Color squares; the picked one becomes `last` and runs as "`kind`:#rrggbb".
    fn colors(&mut self, ui: &mut Ui, kind: &str, last: &mut String) {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        egui::Grid::new(kind).min_col_width(20.0).spacing(Vec2::splat(4.0)).show(ui, |ui| {
            for (k, c) in COLORS.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
                let edge = if resp.hovered() || last == c { Stroke::new(2.0, accent()) } else { Stroke::new(1.0, pal().border) };
                ui.painter().rect(r, 3.0, graphs::color(c).unwrap(), edge, egui::StrokeKind::Inside);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *c));
                if resp.clicked() {
                    *last = c.to_string();
                    self.run = Some(color_command(kind, c));
                    ui.close();
                }
                if k % 8 == 7 {
                    ui.end_row();
                }
            }
        });
        self.item(ui, "No color", &format!("{kind}:"));
    }
}

fn color_command(kind: &str, color: &str) -> String {
    if kind == "mark" && color == YELLOW { "highlight".into() } else { format!("{kind}:{color}") }
}

fn small_arrow(ui: &mut Ui, label: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(13.0, BTN), egui::Sense::click());
    if r.hovered() {
        ui.painter().rect_filled(rect, 4.0, pal().hover);
    }
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(10.0)), "chevron-down", pal().muted);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    r.on_hover_text(label)
}

/// A box showing `value` that opens a list.
fn select(ui: &mut Ui, value: &str, width: f32, label: &str) -> Response {
    let p = pal();
    let (rect, r) = ui.allocate_exact_size(Vec2::new(width, BTN - 2.0), egui::Sense::click());
    ui.painter().rect(rect, 4.0, if r.hovered() { p.hover } else { p.panel }, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
    let text = ui.painter().with_clip_rect(rect.with_max_x(rect.right() - 18.0));
    text.text(rect.left_center() + Vec2::new(7.0, 0.0), egui::Align2::LEFT_CENTER, value, FontId::proportional(13.0), p.text);
    icons::paint(ui.painter(), Rect::from_center_size(rect.right_center() - Vec2::new(11.0, 0.0), Vec2::splat(11.0)), "chevron-down", p.muted);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("{label}: {value}")));
    r.on_hover_text(label)
}

/// An icon with its name beside it. `on`: for a switch, if it is on.
fn wide(ui: &mut Ui, icon: &str, label: &str, arrow: bool, on: Option<bool>, tip: &str) -> Response {
    let mut p = pal();
    let lit = on == Some(true);
    if lit {
        p.text = accent();
    }
    let text = ui.painter().layout_no_wrap(label.into(), FontId::proportional(13.0), p.text);
    let (rect, r) = ui.allocate_exact_size(Vec2::new(text.size().x + if arrow { 48.0 } else { 34.0 }, BTN), egui::Sense::click());
    if lit || r.hovered() {
        ui.painter().rect_filled(rect, 4.0, p.hover);
    }
    let at = Rect::from_center_size(rect.left_center() + Vec2::new(14.0, 0.0), Vec2::splat(16.0));
    if icon == "bars" {
        for (k, (h, c)) in [(8.0, Color32::from_rgb(91, 124, 230)), (14.0, Color32::from_rgb(232, 135, 30)), (11.0, Color32::from_rgb(56, 142, 90))].into_iter().enumerate() {
            let x = at.left() + 1.0 + 5.0 * k as f32;
            ui.painter().rect_filled(Rect::from_min_max(Pos2::new(x, at.bottom() - 1.0 - h), Pos2::new(x + 4.0, at.bottom() - 1.0)), 0.5, c);
        }
    } else {
        icons::paint(ui.painter(), at, icon, p.text);
    }
    ui.painter().galley(Pos2::new(rect.left() + 28.0, rect.center().y - text.size().y / 2.0), text, p.text);
    if arrow {
        icons::paint(ui.painter(), Rect::from_center_size(rect.right_center() - Vec2::new(10.0, 0.0), Vec2::splat(10.0)), "chevron-down", p.muted);
    }
    r.widget_info(|| match on {
        Some(on) => egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, label),
        None => egui::WidgetInfo::labeled(egui::Role::Button, true, label),
    });
    r.on_hover_text(tip)
}

/// A large icon over its name, as wide as the name needs.
fn large(ui: &mut Ui, icon: &str, color: Color32, label: &str, tip: &str) -> Response {
    let p = pal();
    let text = ui.painter().layout_no_wrap(label.into(), FontId::proportional(12.5), p.text);
    let (rect, r) = ui.allocate_exact_size(Vec2::new((text.size().x + 10.0).max(62.0), 2.0 * BTN), egui::Sense::click());
    if r.hovered() {
        ui.painter().rect_filled(rect, 4.0, p.hover);
    }
    icons::paint(ui.painter(), Rect::from_center_size(rect.center_top() + Vec2::new(0.0, 18.0), Vec2::splat(26.0)), icon, color);
    ui.painter().galley(rect.center_bottom() - Vec2::new(text.size().x / 2.0, 9.0 + text.size().y / 2.0), text, p.text);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    r.on_hover_text(tip)
}

/// Some buttons with their common name below and a line after them.
fn group(ui: &mut Ui, name: &str, show: bool, add: impl FnOnce(&mut Ui)) {
    if !show {
        return;
    }
    let p = pal();
    let r = ui.vertical(add).response.rect;
    let bottom = ui.max_rect().bottom();
    ui.painter().text(Pos2::new(r.center().x, bottom - 9.0), egui::Align2::CENTER_CENTER, name, FontId::proportional(11.0), p.muted);
    let (line, _) = ui.allocate_exact_size(Vec2::new(17.0, HEIGHT - 12.0), egui::Sense::hover());
    ui.painter().vline(line.center().x, line.y_range(), Stroke::new(1.0, p.border));
}

impl App {
    /// The ribbon, and the arrow in its lower right corner that folds and unfolds it.
    pub fn toolbar(&mut self, ui: &mut Ui) {
        let end = ui.max_rect().max;
        let (icon, tip) = if self.set.folded { ("chevron-down", "Show the toolbar") } else { ("chevron-up", "Hide the toolbar") };
        if !self.set.folded {
            let place = ui.max_rect().with_min_x(self.ribbon_left);
            ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| self.ribbon(ui));
        }
        let mut corner = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(end - Vec2::new(28.0, FOLDED), end)));
        if icons::button(&mut corner, icon, tip, FOLDED, pal().muted, pal().hover, false).clicked() {
            self.set.folded = !self.set.folded;
            self.save_settings();
            // Typing goes on where it was.
            self.type_on = self.editing || self.live.is_some();
            ui.ctx().request_repaint();
        }
    }

    fn ribbon(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let look = self.look(&ctx);
        let hidden = self.set.toolbar_hidden.clone();
        let mut b = Bar { hidden: &hidden, look, run: None };
        let any = |ids: &[&str]| ids.iter().any(|i| !hidden.iter().any(|h| h == i));
        let row = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                add(ui);
            });
        };
        // In a narrow window the mouse wheel moves the ribbon sideways.
        ui.style_mut().always_scroll_the_only_direction = true;
        ui.spacing_mut().scroll = egui::style::ScrollStyle { dormant_handle_opacity: 0.5, ..egui::style::ScrollStyle::floating() };
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.set_height(HEIGHT);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                ui.add_space(10.0);
                ui.vertical(|ui| ui.add_space(6.0));
                group(ui, "Font", any(&["font", "size", "case", "clear", "bold", "italic", "underline", "strike", "sub", "sup", "bg-color", "font-color"]), |ui| {
                    ui.add_space(6.0);
                    row(ui, &mut |ui| {
                        if b.has("font") {
                            self.font_box(ui, &mut b);
                        }
                        if b.has("size") {
                            let now = if b.look.size.is_empty() { self.set.font_size.to_string() } else { b.look.size.clone() };
                            let r = select(ui, &now, 58.0, "Font size");
                            egui::Popup::menu(&r).show(|ui| {
                                // No gaps between the lines: a click there would close the menu and do nothing.
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.set_width(74.0);
                                b.item(ui, "Default", "size:");
                                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                    for s in SIZES {
                                        b.item(ui, s.to_string(), &format!("size:{s}"));
                                    }
                                });
                            });
                        }
                        if b.has("case") {
                            let r = icons::button(ui, "case-sensitive", "Change case", BTN, pal().text, pal().hover, false);
                            let menu = |b: &mut Bar, ui: &mut Ui| {
                                for c in editor::COMMANDS.iter().filter(|c| c.id.starts_with("case:")) {
                                    b.item(ui, c.name.trim_start_matches("Change case: "), c.id);
                                }
                            };
                            egui::Popup::menu(&r).show(|ui| menu(&mut b, ui));
                            b.arrow(ui, "case", menu);
                        }
                        if let Some(r) = b.button(ui, "clear", "clear-format", "clear") {
                            let c = r.center() + Vec2::new(5.0, 5.0);
                            let pink = Color32::from_rgb(224, 108, 160);
                            ui.painter().add(egui::Shape::convex_polygon(vec![c + Vec2::new(-4.0, 1.0), c + Vec2::new(1.0, -4.0), c + Vec2::new(4.0, -1.0), c + Vec2::new(-1.0, 4.0)], pink, Stroke::NONE));
                        }
                    });
                    row(ui, &mut |ui| {
                        b.button(ui, "bold", "bold", "bold");
                        b.button(ui, "italic", "italic", "italic");
                        b.button(ui, "underline", "underline", "underline");
                        b.button(ui, "strike", "strikethrough", "strike");
                        b.button(ui, "sub", "subscript", "sub");
                        b.button(ui, "sup", "superscript", "sup");
                        for (id, icon, kind, last) in [("bg-color", "highlighter", "mark", &mut self.mark), ("font-color", "letter", "color", &mut self.ink)] {
                            if let Some(r) = b.button(ui, id, icon, &color_command(kind, last)) {
                                ui.painter().hline(r.center().x - 8.0..=r.center().x + 8.0, r.bottom() - 3.5, Stroke::new(3.0, graphs::color(last).unwrap_or(accent())));
                            }
                            b.arrow(ui, id, |b, ui| b.colors(ui, kind, last));
                        }
                    });
                });
                group(ui, "Paragraph", any(&["ul", "ol", "multilevel", "sort", "heading-n", "left", "center", "right", "justify", "ltr", "rtl"]), |ui| {
                    ui.add_space(6.0);
                    row(ui, &mut |ui| {
                        b.button(ui, "ul", "list", "ul");
                        b.arrow(ui, "ul", |b, ui| {
                            b.item(ui, "•   Bullet list", "ul");
                            b.item(ui, "☐   To-do list", "check");
                        });
                        b.button(ui, "ol", "list-ordered", "ol");
                        b.arrow(ui, "ol", |b, ui| {
                            b.item(ui, "1.  2.  3.", "ol");
                            b.item(ui, "1)  2)  3)", "ol-paren");
                        });
                        b.button(ui, "multilevel", "list-tree", "multilevel");
                        b.arrow(ui, "multilevel", |b, ui| {
                            b.item(ui, "Numbers on every level", "multilevel");
                            b.item(ui, "Numbers, then bullets", "multibullet");
                            ui.separator();
                            b.item(ui, "One level deeper", "indent");
                            b.item(ui, "One level up", "outdent");
                        });
                        b.button(ui, "sort", "arrow-down-a-z", "sort");
                        if b.has("heading-n") {
                            let r = icons::button(ui, "heading-n", "Headings", BTN, pal().text, pal().hover, false);
                            let menu = |b: &mut Bar, ui: &mut Ui| {
                                for (k, id) in ["h1", "h2", "h3", "h4", "h5", "h6"].into_iter().enumerate() {
                                    b.item(ui, RichText::new(format!("Heading {}", k + 1)).font(bold([20.0, 18.0, 16.0, 15.0, 14.0, 13.0][k])), id);
                                }
                            };
                            egui::Popup::menu(&r).show(|ui| menu(&mut b, ui));
                            b.arrow(ui, "heading-n", menu);
                        }
                    });
                    row(ui, &mut |ui| {
                        for (id, icon) in [("left", "align-left"), ("center", "align-center"), ("right", "align-right"), ("justify", "align-justify"), ("ltr", "text-ltr"), ("rtl", "text-rtl")] {
                            b.button(ui, id, icon, id);
                        }
                    });
                });
                group(ui, "Symbols", any(&["equation", "symbol"]), |ui| {
                    ui.add_space(6.0);
                    row(ui, &mut |ui| {
                        if b.has("equation") {
                            if large(ui, "pi", accent(), "Equation", "Draw an equation").clicked() {
                                b.run = Some("app:equation".into());
                            }
                            b.arrow(ui, "equation", |b, ui| {
                                b.item(ui, "Draw an equation…", "app:equation");
                                b.item(ui, "Type LaTeX in the text  $ $", "math");
                                b.item(ui, "Type LaTeX on its own line  $$ $$", "mathblock");
                            });
                        }
                        if b.has("symbol") && large(ui, "smile", pal().text, "Symbols & Emoji", "All emoji and Unicode characters").clicked() {
                            b.run = Some("app:emoji".into());
                        }
                    });
                });
                group(ui, "Insert", any(&["graphs", "special", "table", "attach"]), |ui| {
                    ui.add_space(6.0);
                    row(ui, &mut |ui| {
                        ui.vertical(|ui| {
                            b.graphs(ui, "graphs", "bars", "Graphs", "Charts and diagrams", &GRAPHS);
                            b.graphs(ui, "special", "sparkles", "Specialty", "Sankey diagrams, Warframe builds, media backlogs and color palettes", &SPECIAL);
                        });
                        ui.vertical(|ui| {
                            if b.has("attach") && wide(ui, "paperclip", "Link", false, None, "Link to a note").clicked() {
                                b.run = Some("attach".into());
                            }
                            if b.has("table") && wide(ui, "table", "Table", false, None, "Insert a table").clicked() {
                                b.run = Some("table".into());
                            }
                        });
                    });
                });
                group(ui, "View", any(&["app:sidebar", "app:palette", "app:bionic", "app:readable", "app:theme", "app:toggle-mode", "app:blur"]), |ui| {
                    ui.add_space(6.0);
                    row(ui, &mut |ui| {
                        if b.has("app:sidebar") && large(ui, "sidebar", if self.left_open { accent() } else { pal().text }, "Explorer", "Show or hide the file explorer").clicked() {
                            b.run = Some("app:sidebar".into());
                        }
                        ui.vertical(|ui| {
                            for (id, icon, name, flag, tip) in [("app:bionic", "book-type", "Bionic reading", F::Bionic, "Bold the start of each word"), ("app:readable", "ruler", "Line length", F::Readable, "Readable line length: keep lines short, or use the whole width")] {
                                if b.has(id) && wide(ui, icon, name, false, Some(self.set.is(flag)), tip).clicked() {
                                    b.run = Some(id.into());
                                }
                            }
                        });
                        ui.vertical(|ui| {
                            let (icon, name) = if LIGHT.load(Ordering::Relaxed) { ("moon", "Dark") } else { ("sun", "Light") };
                            for (id, icon, name, tip) in [("app:palette", "terminal", "Commands", "Command palette: find and run any command"), ("app:theme", icon, name, "Switch between light and dark")] {
                                if b.has(id) && wide(ui, icon, name, false, None, tip).clicked() {
                                    b.run = Some(id.into());
                                }
                            }
                        });
                        if b.has("app:toggle-mode") && large(ui, "scan-eye", pal().text, if self.editing { "Reading" } else { "Markdown" }, "Switch between the formatted note and its Markdown text").clicked() {
                            b.run = Some("app:toggle-mode".into());
                        }
                        if b.has("app:blur") && large(ui, "eye-closed", pal().text, "Blur", "Blur the screen until you move the mouse or press a key").clicked() {
                            b.run = Some("app:blur".into());
                        }
                    });
                });
                group(ui, "File", any(&["backup"]), |ui| {
                    ui.add_space(6.0);
                    row(ui, &mut |ui| {
                        let r = large(ui, "archive", pal().text, "Backup", if cfg!(target_os = "android") { "Copy this note or the whole vault to Documents/Celadon backups" } else { "Copy this note or the whole vault to a folder on the desktop" });
                        let menu = |b: &mut Bar, ui: &mut Ui| {
                            b.item(ui, "This note", "app:backup-note");
                            b.item(ui, "Whole vault", "app:backup-vault");
                        };
                        egui::Popup::menu(&r).show(|ui| menu(&mut b, ui));
                        b.arrow(ui, "backup", menu);
                    });
                });
            });
        });
        if let Some(id) = b.run {
            self.run(&ctx, &id);
        }
    }

    fn font_box(&mut self, ui: &mut Ui, b: &mut Bar) {
        let now = if b.look.font.is_empty() { "Default" } else { &b.look.font };
        let r = select(ui, now, 125.0, "Font");
        let fresh = r.clicked();
        let previews = self.previews.get_or_insert_with(|| typeface::Previews::new(ui.ctx()));
        egui::Popup::menu(&r).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(230.0);
            let q = ui.add(egui::TextEdit::singleline(&mut self.font_query).hint_text("Search fonts").desired_width(f32::INFINITY));
            if fresh {
                q.request_focus();
            }
            let query = self.font_query.to_lowercase();
            let names: Vec<String> = std::iter::once("Default".into()).chain(typeface::names()).filter(|n| n.to_lowercase().contains(&query)).collect();
            ui.spacing_mut().item_spacing.y = 0.0;
            let enter = q.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let mut pick = names.first().filter(|_| enter).cloned();
            egui::ScrollArea::vertical().max_height(340.0).auto_shrink([false, true]).show_rows(ui, 24.0, names.len(), |ui, rows| {
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                    for n in &names[rows] {
                        let pic = previews.get(ui.ctx(), n);
                        let on = *n == b.look.font;
                        let r = ui.add(egui::Button::new(if pic.is_some() { "" } else { n }).selected(on).truncate().min_size(Vec2::new(0.0, 24.0)));
                        if let Some((id, size)) = pic {
                            let at = Rect::from_min_size(Pos2::new(r.rect.left() + 6.0, r.rect.center().y - size.y / 2.0).round(), size);
                            ui.painter().with_clip_rect(r.rect.intersect(ui.clip_rect())).image(id, at, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), pal().text);
                        }
                        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, n));
                        if r.clicked() {
                            pick = Some(n.clone());
                        }
                        r.on_hover_text(n);
                    }
                });
            });
            if let Some(n) = pick {
                b.run = Some(if n == "Default" { "font:".into() } else { format!("font:{n}") });
                self.font_query.clear();
                ui.close();
            }
        });
    }
}

// ---------------------------------------------------------------- symbols and emoji

/// The window with all emoji and all symbols.
#[derive(Default)]
pub struct Picker {
    emoji: bool,
    query: String,
    /// What is shown, and the query that is for.
    shown: Vec<String>,
    shown_for: Option<String>,
    /// Scroll to this item.
    jump: Option<usize>,
    recent: Vec<String>,
}

/// Where parts of Unicode start, for the list in the symbol window. All characters in between are there too.
const PARTS: [(u32, &str); 52] = [
    (0x20, "Basic Latin"), (0xa1, "Latin with accents"), (0x250, "Phonetic"), (0x300, "Combining accents"), (0x370, "Greek"), (0x400, "Cyrillic"), (0x531, "Armenian"),
    (0x591, "Hebrew"), (0x600, "Arabic"), (0x900, "Devanagari"), (0x980, "Bengali"), (0xb82, "Tamil"), (0xe01, "Thai"), (0xf00, "Tibetan"), (0x10a0, "Georgian"),
    (0x1100, "Hangul letters"), (0x1200, "Ethiopic"), (0x13a0, "Cherokee"), (0x16a0, "Runes"), (0x1780, "Khmer"), (0x1800, "Mongolian"), (0x2010, "Punctuation"),
    (0x2070, "Superscripts and subscripts"), (0x20a0, "Currency"), (0x2100, "Letterlike"), (0x2150, "Fractions and Roman numerals"), (0x2190, "Arrows"),
    (0x2200, "Mathematical operators"), (0x2300, "Technical"), (0x2460, "Circled numbers and letters"), (0x2500, "Box drawing"), (0x25a0, "Geometric shapes"),
    (0x2600, "Miscellaneous symbols"), (0x2701, "Dingbats"), (0x27c0, "More mathematics"), (0x27f0, "More arrows"), (0x2800, "Braille"), (0x2a00, "Large and rare operators"),
    (0x2e80, "Chinese radicals"), (0x3001, "Chinese and Japanese punctuation"), (0x3041, "Hiragana"), (0x30a0, "Katakana"), (0x4e00, "Chinese characters"),
    (0xac00, "Hangul"), (0xff01, "Full width"), (0x10000, "Ancient scripts"), (0x12000, "Cuneiform"), (0x13000, "Egyptian hieroglyphs"), (0x1d100, "Music"),
    (0x1d400, "Mathematical letters"), (0x1f000, "Game tiles and cards"), (0x1f300, "Pictographs"),
];

/// Every character that has a name.
fn characters() -> &'static [char] {
    static ALL: std::sync::OnceLock<Vec<char>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| ('!'..=char::MAX).filter(|&c| unicode_names2::name(c).is_some()).collect())
}

fn name_of(s: &str) -> String {
    if let Some(e) = emojis::get(s) {
        return e.name().into();
    }
    let c = s.chars().next().unwrap_or(' ');
    let name = unicode_names2::name(c).map(|n| n.to_string().to_lowercase()).unwrap_or_default();
    format!("{name}\nU+{:04X}", c as u32)
}

/// The emoji font has no pictures for Unicode 18 yet.
fn drawn(e: &&emojis::Emoji) -> bool {
    e.unicode_version() < emojis::UnicodeVersion::new(18, 0)
}

fn search(emoji: bool, query: &str) -> Vec<String> {
    let q = query.trim().to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    if emoji {
        let hit = |e: &&emojis::Emoji| words.iter().all(|w| e.name().contains(w) || e.shortcodes().any(|s| s.contains(w))) || e.as_str() == q;
        return emojis::iter().filter(drawn).filter(hit).map(|e| e.as_str().into()).collect();
    }
    if words.is_empty() {
        return characters().iter().map(char::to_string).collect();
    }
    // One character: itself. A code such as 2200 or U+2200: that one first.
    let mut out: Vec<String> = Vec::new();
    let mut chars = query.trim().chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        out.push(c.into());
    }
    let code = u32::from_str_radix(q.trim_start_matches("u+"), 16).ok().and_then(char::from_u32).filter(|c| q.len() > 3 && unicode_names2::name(*c).is_some());
    out.extend(code.map(String::from));
    let upper: Vec<String> = words.iter().map(|w| w.to_uppercase()).collect();
    // The tens of thousands of Chinese and Korean characters are only named by number.
    let named = characters().iter().filter(|c| !matches!(**c as u32, 0x3400..=0x9fff | 0xac00..=0xd7a3 | 0x17000..=0x18d08 | 0x20000..=0x3ffff));
    // The shortest name first: "rightwards arrow" before the many kinds of it.
    let mut hits: Vec<(usize, char)> = named.filter_map(|&c| unicode_names2::name(c).map(|n| (n.to_string(), c))).filter(|(n, _)| upper.iter().all(|w| n.contains(w))).map(|(n, c)| (n.len(), c)).collect();
    hits.sort();
    out.extend(hits.into_iter().map(|h| h.1.to_string()));
    out
}

impl Picker {
    /// Go to the emoji or to the symbols.
    pub fn show(&mut self, emoji: bool) {
        if self.emoji != emoji {
            (self.emoji, self.shown_for) = (emoji, None);
        }
    }
}

/// One symbol to click.
fn cell(ui: &mut Ui, s: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::click());
    if r.hovered() {
        ui.painter().rect_filled(rect, 4.0, pal().hover);
    }
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, s, FontId::proportional(21.0), pal().text);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name_of(s)));
    let clicked = r.clicked();
    r.on_hover_ui(|ui| {
        ui.label(RichText::new(s).size(44.0));
        ui.label(name_of(s));
    });
    clicked
}

impl App {
    /// Stays open, so several can be put in one after the other.
    pub fn picker_window(&mut self, ctx: &egui::Context) {
        let Some(mut k) = self.picker.take() else { return };
        let mut open = true;
        let mut pick: Option<String> = None;
        egui::Window::new("Symbols & Emoji").id(egui::Id::unique("picker")).open(&mut open).collapsible(false).default_size([fit(ctx, 500.0), 440.0]).min_width(320.0).default_pos(ctx.content_rect().center() - Vec2::new(250.0, 200.0)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (emoji, name) in [(true, "Emoji"), (false, "Symbols")] {
                    if ui.selectable_label(k.emoji == emoji, name).clicked() {
                        k.show(emoji);
                    }
                }
                let parts: Vec<(usize, &str)> = if k.emoji {
                    let names = ["Smileys", "People", "Animals and nature", "Food and drink", "Travel and places", "Activities", "Objects", "Symbols", "Flags"];
                    let mut at = 0;
                    emojis::Group::iter().zip(names).map(|(g, n)| { let start = at; at += g.emojis().filter(drawn).count(); (start, n) }).collect()
                } else {
                    PARTS.iter().map(|&(c, n)| (characters().partition_point(|x| (*x as u32) < c), n)).collect()
                };
                ui.menu_button("Jump to…", |ui| {
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        for (at, n) in parts {
                            if ui.button(n).clicked() {
                                k.query.clear();
                                k.jump = Some(at);
                            }
                        }
                    });
                });
                let hint = if k.emoji { "Search, for example: heart" } else { "Search by name or code, for example: arrow or 2192" };
                let q = ui.add(egui::TextEdit::singleline(&mut k.query).hint_text(hint).desired_width(f32::INFINITY));
                if k.shown_for.is_none() {
                    q.request_focus();
                }
            });
            if k.shown_for.as_ref() != Some(&k.query) {
                k.shown = search(k.emoji, &k.query);
                k.shown_for = Some(k.query.clone());
                k.jump = k.jump.or(Some(0));
            }
            if !k.recent.is_empty() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(RichText::new("Recent ").size(11.0).color(pal().faint));
                    let room = (ui.available_width() / 36.0) as usize;
                    for s in k.recent.iter().take(room) {
                        if cell(ui, s) {
                            pick = Some(s.clone());
                        }
                    }
                });
            }
            line(ui, pal().border);
            if k.shown.is_empty() {
                ui.label(RichText::new("Nothing found").color(pal().faint));
            }
            let cols = (((ui.available_width() - 12.0) / 36.0) as usize).max(1);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
            if let Some(at) = k.jump.take() {
                area = area.vertical_scroll_offset((at / cols) as f32 * 36.0);
            }
            area.show_rows(ui, 36.0, k.shown.len().div_ceil(cols), |ui, rows| {
                for r in rows {
                    ui.horizontal(|ui| {
                        for s in k.shown.iter().skip(r * cols).take(cols) {
                            if cell(ui, s) {
                                pick = Some(s.clone());
                            }
                        }
                    });
                }
            });
        });
        if let Some(s) = pick {
            self.edit(ctx, &format!("text:{s}"));
            k.recent.retain(|r| *r != s);
            k.recent.insert(0, s);
            k.recent.truncate(30);
        }
        if open {
            self.picker = Some(k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Explorer button stays under the mouse: clicking one spot hides the explorer and brings it back.
    #[test]
    fn the_explorer_button_stays_put() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(std::path::PathBuf::from("unused.png")));
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 860.0)));
            ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| app.draw(ui)).textures_delta.clear();
        };
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        let pos = Pos2::new(1175.0, 110.0);
        for open in [false, true, false] {
            frame(&mut app, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(&mut app, vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }]);
            }
            frame(&mut app, vec![]);
            assert_eq!(app.left_open, open);
        }
    }

    #[test]
    fn symbols_and_emoji_are_found() {
        assert!(characters().len() > 140_000);
        assert_eq!(search(false, "rightwards arrow")[0], "→");
        assert_eq!(search(false, "u+2200")[0], "∀");
        assert_eq!(search(false, "Ω")[0], "Ω");
        assert!(search(true, "red heart").contains(&"❤️".to_string()));
        assert!(search(true, "").len() > 1800);
        // Each is one picture in color, also those made of several characters.
        let ctx = egui::Context::default();
        fonts(&ctx);
        ctx.run_ui(egui::RawInput::default(), |ui| {
            for e in search(true, "") {
                let g = ui.painter().layout_no_wrap(e.clone(), FontId::proportional(8.0), Color32::WHITE);
                let seen: Vec<_> = g.rows[0].glyphs.iter().filter(|g| !g.uv_rect.is_nothing()).collect();
                assert!(seen.len() == 1 && seen[0].is_color, "{e} {}", name_of(&e));
            }
        }).textures_delta.clear();
        assert!(search(true, "zzzz").is_empty());
        assert_eq!(name_of("→"), "rightwards arrow\nU+2192");
        assert!(PARTS.is_sorted() && COLORS.iter().all(|c| graphs::color(c).is_some()));
        let all: Vec<String> = GRAPHS.iter().chain(&SPECIAL).map(|g| editor::apply(g.2, "", 0, 0).unwrap().0).collect();
        // (These two are other names of the radar chart and the Sankey diagram.)
        for l in graphs::LANGS.iter().filter(|l| blocks::handles(l) && !["radar-chart", "sankeymatic"].contains(l)) {
            assert!(all.iter().any(|t| t.contains(&format!("```{l}\n"))), "{l} is in no menu");
        }
        assert!(GRAPHS.iter().chain(&SPECIAL).all(|g| editor::find(g.2).is_some() && icons::library().iter().any(|i| i.0 == g.0)), "a graph has no command or icon");
    }
}

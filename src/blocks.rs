//! The frame around every graph of the "Obsidian Graphs" plugin: title, subtitle, the Edit and Notes buttons, and an editor
//! per kind of graph. Changes are written back to the code block the way the plugin writes it.

use crate::graphs::{self, color, H, W};
use crate::markdown::{self, Md};
use crate::yaml::{self, kv, map, number, q, quoted, Y};
use crate::{bold, icons, media, pal, sankey, warframe, Pal};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, Stroke, Vec2};

pub fn handles(lang: &str) -> bool {
    graphs::LANGS.contains(&lang) && !matches!(lang, "palette" | "vid")
}

/// How a block is shown.
pub struct Look {
    /// The same for this block in every frame, also while its text changes.
    pub id: egui::Id,
    /// Readable line length is off: the plugin then draws blocks at 65 % of the width.
    pub wide: bool,
    /// Whether changes can be saved.
    pub edit: bool,
    pub md: Md,
}

/// What was done to a block.
#[derive(Clone)]
pub enum Edit {
    /// Its new text.
    Text(String),
    /// Show its text, to type in.
    Source,
    Delete,
}

/// What a block remembers between frames.
#[derive(Clone, Default)]
pub struct State {
    /// The block text `y` stands for.
    body: Option<String>,
    pub y: Y,
    /// False when part of the block could not be read, so it must not be written.
    ok: bool,
    pub editing: bool,
    pub notes: bool,
    /// The block as it was before Edit, for Escape.
    before: Option<String>,
    /// Radar: the shape being edited.
    shape: usize,
    /// Height of the graph, so the notes take the same room.
    pub height: f32,
    pub focus: bool,
    pub pick: Option<warframe::Pick>,
    /// The </> button or the trash can was pressed.
    pub ask: Option<Edit>,
}

/// Draw a code block of the plugin.
pub fn show(ui: &mut egui::Ui, lang: &str, body: &str, look: &Look, link: &mut Option<String>) -> Option<Edit> {
    let kind = match lang {
        "sankeymatic" => "sankey",
        "radar-chart" => "radar",
        l => l.trim_start_matches("graph-"),
    };
    if lang == "media-tracker" {
        return media::show(ui, body, look);
    }
    let mut st = ui.data_mut(|d| d.get_temp::<State>(look.id)).unwrap_or_default();
    if st.body.as_deref() != Some(body) {
        (st.y, st.ok) = read(kind, body);
        st.body = Some(body.to_string());
    }
    let can = look.edit && st.ok;
    st.editing &= can;
    let was_editing = st.editing;
    let p = pal();
    let avail = ui.available_width();
    // A tenth smaller than the plugin draws them, as the owner asked.
    let w = if look.wide { avail * 0.65 } else { avail } * 0.9;
    let build = kind == "warframe-build";
    let pad = (w * if build { 0.026 } else { 0.0375 }).clamp(8.0, 100.0).round();
    let inner = frame(ui, look.id, w, pad, |ui| {
        let changed = if build { warframe::show(ui, &p, &mut st, can, look, link) } else { graph(ui, &p, kind, &mut st, can, look, link) };
        if look.edit && !st.ok {
            ui.label(RichText::new("This block has text the editor can't read, so it can only be changed with the </> button.").size(12.0).color(p.faint));
        }
        changed && can
    });
    let mut new = inner.inner.then(|| write(kind, &st.y));
    if st.editing && !was_editing {
        st.before = Some(body.to_string());
    }
    // Escape takes back everything since Edit was pressed.
    if st.editing && inner.response.contains_pointer() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        st.editing = false;
        new = st.before.take();
        if let Some(b) = &new {
            (st.y, st.ok) = read(kind, b);
        }
    }
    let new = new.filter(|n| n != body);
    if let Some(n) = &new {
        st.body = Some(n.clone());
    }
    let ask = st.ask.take();
    if let Some(Edit::Delete) = ask {
        // The next graph gets this one's id.
        st = State::default();
    }
    ui.data_mut(|d| d.insert_temp(look.id, st));
    ask.or(new.map(Edit::Text))
}

/// The box around every block: `w` wide, in the middle of the note.
pub fn frame<R>(ui: &mut egui::Ui, id: egui::Id, w: f32, pad: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    let p = pal();
    ui.add_space(6.0);
    let at = Rect::from_min_size(ui.cursor().min + Vec2::new((ui.available_width() - w) / 2.0, 0.0), Vec2::new(w, f32::INFINITY));
    let r = ui.scope_builder(egui::UiBuilder::new().max_rect(at).id_salt(id), |ui| {
        egui::Frame::new().fill(p.bg).stroke(Stroke::new(1.0, p.border)).corner_radius(10.0).inner_margin(pad as i8).show(ui, |ui| {
            ui.set_width(w - 2.0 * pad - 2.0);
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
            add(ui)
        })
    });
    ui.add_space(6.0);
    egui::InnerResponse::new(r.inner.inner, r.response)
}

/// The buttons in the corner of every graph: the trash can, and the one that shows the block's text.
pub fn corner(ui: &mut egui::Ui, p: &Pal, size: f32, ask: &mut Option<Edit>) {
    for (icon, label, edit) in [("trash", "Delete this graph", Edit::Delete), ("code", "Edit this block's text", Edit::Source)] {
        if icons::button(ui, icon, label, size, p.muted, p.hover, false).clicked() {
            *ask = Some(edit);
        }
    }
}

fn closes(lines: &[&str]) -> bool {
    lines.len() > 1 && lines[lines.len() - 1].trim_start().starts_with("```")
}

/// The indent of a code block and the text between its fences.
pub fn split(src: &str) -> (&str, String) {
    let lines: Vec<&str> = src.lines().collect();
    let lead = &src[..src.len() - src.trim_start().len()];
    let end = lines.len() - closes(&lines) as usize;
    let body = lines[1.min(end)..end].iter().map(|l| l.strip_prefix(lead).unwrap_or(l)).collect::<Vec<_>>().join("\n");
    (lead, body)
}

/// `src` with the text between its fences replaced; fences, indent and line ends stay as they are.
pub fn replace(src: &str, body: &str) -> String {
    let lead = split(src).0;
    let lines: Vec<&str> = src.lines().collect();
    let mut out = vec![lines.first().copied().unwrap_or("").to_string()];
    out.extend(body.lines().map(|l| if l.is_empty() { String::new() } else { format!("{lead}{l}") }));
    if closes(&lines) {
        out.push(lines[lines.len() - 1].to_string());
    }
    out.join(if src.contains("\r\n") { "\r\n" } else { "\n" })
}

// ---------------------------------------------------------------- the frame of the graphs

fn graph(ui: &mut egui::Ui, p: &Pal, kind: &str, st: &mut State, can: bool, look: &Look, link: &mut Option<String>) -> bool {
    let w = ui.available_width();
    // The plugin sizes the header by the frame, not by the space inside it.
    let fw = w / 0.925;
    let small = (fw * 0.0131).max(11.0);
    let button = Vec2::new((fw * 0.121).max(64.0), (fw * 0.0312).max(26.0));
    let mut changed = titles(ui, p, &mut st.y, can, [(fw * 0.0394).max(16.0), small], ["Title", "Subtitle"], 2.0 * button.x + if look.edit { 2.0 * button.y + 40.0 } else { 28.0 }, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if look.edit {
            corner(ui, p, button.y, &mut st.ask);
        }
        if tool(ui, p, "Notes", st.notes, button, small, true) {
            st.notes = !st.notes;
            st.focus = st.editing && st.notes;
        }
        if can && tool(ui, p, "Edit", st.editing, button, small, true) {
            st.editing = !st.editing;
            st.focus = st.editing && st.notes;
        }
    });
    ui.add_space(fw * 0.015);
    crate::line(ui, p.border);
    if st.notes {
        let (gap, pad) = (fw * 0.02, (fw * 0.02).min(100.0).round());
        ui.add_space(gap);
        let height = if st.height > 0.0 { st.height } else { w * H / W } - gap - 2.0 * pad;
        egui::Frame::new().stroke(Stroke::new(1.0, p.border)).corner_radius(8.0).inner_margin(pad as i8).show(ui, |ui| {
            ui.set_width(ui.available_width());
            changed |= notes(ui, p, st, can, look, link, height);
        });
        return changed;
    }
    let top = ui.cursor().top();
    let k = w / W;
    let editing = st.editing;
    let y = &mut st.y;
    match kind {
        "pie" => graphs::pie(ui, p, y, k),
        "scale" => changed |= graphs::scale(ui, p, y, k, editing),
        "grid" => changed |= graphs::grid(ui, p, y, k, editing),
        "venn" => graphs::venn(ui, p, y, k),
        "nested" => graphs::nested(ui, p, y, k),
        "radar" => {
            st.shape = st.shape.min(y.items("shapes").len().saturating_sub(1));
            changed |= graphs::radar(ui, p, y, k, editing.then_some(st.shape));
        }
        _ => {
            ui.add_space(fw * 0.02);
            sankey::draw(ui, p, &sankey::write(y));
        }
    }
    st.height = ui.cursor().top() - top;
    if editing {
        ui.add_space(fw * 0.015);
        crate::line(ui, p.border);
        ui.add_space(fw * 0.01);
        changed |= match kind {
            "pie" => edit_pie(ui, y),
            "scale" => edit_scale(ui, p, y),
            "grid" => edit_grid(ui, y),
            "venn" => edit_venn(ui, p, y),
            "nested" => edit_nested(ui, p, y),
            "radar" => edit_radar(ui, p, y, &mut st.shape),
            _ => sankey::editor(ui, y),
        };
        let hint = match kind {
            "pie" => "Values can be any numbers. The chart shows each value as a percent of the total.",
            "scale" => "Click a circle in the graph to select it. Click it again to clear it.",
            "grid" => "Type in a box to change its text. The button in its corner sets an icon or colors.",
            "venn" => "With 4 sets the circles become ellipses, so that every overlap has its own area.",
            "nested" => "Each new circle goes inside the last one.",
            "radar" => "Select a shape, then click a dot on an axis to set its value. Click it again to set 0.",
            _ => "Amounts can be a number or * (what is left). Lines this panel doesn't show stay in the block.",
        };
        ui.add_space(8.0);
        ui.label(RichText::new(hint).size(12.0).color(p.faint));
    }
    changed
}

/// Title and subtitle, which can be typed in at any time, with `tools` (from right to left) beside them.
#[allow(clippy::too_many_arguments)]
pub fn titles(ui: &mut egui::Ui, p: &Pal, y: &mut Y, can: bool, size: [f32; 2], hint: [&str; 2], room: f32, tools: impl FnOnce(&mut egui::Ui)) -> bool {
    let mut changed = false;
    let at = ui.cursor().min;
    let w = ui.available_width();
    let r = ui.scope(|ui| {
        ui.set_width((w - room).max(80.0));
        ui.spacing_mut().item_spacing.y = 2.0;
        for (i, key) in ["title", "subtitle"].into_iter().enumerate() {
            let id = ui.scope_id().with(key);
            let c = if i == 0 { p.text } else { p.faint };
            let faded = RichText::new(hint[i]).font(bold(size[i])).color(graphs::mix(p.bg, p.text, 0.3));
            let field = egui::TextEdit::singleline(y.field(key)).id(id).font(bold(size[i])).text_color(c).frame(egui::Frame::NONE).margin(egui::Margin::ZERO);
            changed |= ui.add(field.hint_text(faded).interactive(can).desired_width(f32::INFINITY)).changed();
        }
    });
    let bar = Rect::from_min_size(Pos2::new(at.x + w - room, at.y), Vec2::new(room, r.response.rect.height().max(28.0)));
    // (A child, because a scope would move the place for what follows up to its own end.)
    tools(&mut ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::right_to_left(egui::Align::Min))));
    changed
}

/// The plugin's buttons; `line` draws their outline.
pub fn tool(ui: &mut egui::Ui, p: &Pal, label: &str, on: bool, size: Vec2, font: f32, line: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    let radius = size.y * 0.2;
    if on || r.hovered() {
        ui.painter().rect_filled(rect, radius, p.hover);
    }
    if line || r.has_focus() {
        ui.painter().rect_stroke(rect, radius, Stroke::new(1.0, if on || r.has_focus() { p.faint } else { p.border }), egui::StrokeKind::Inside);
    }
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, bold(font), if on || line { p.text } else { p.muted });
    r.clicked()
}

/// The notes: formatted, or their Markdown while editing. A click starts typing.
pub fn notes(ui: &mut egui::Ui, p: &Pal, st: &mut State, can: bool, look: &Look, link: &mut Option<String>, height: f32) -> bool {
    let top = ui.cursor().top();
    let size = look.md.size;
    if st.editing {
        let rows = (height / (size * 1.4)).max(3.0) as usize;
        let field = egui::TextEdit::multiline(st.y.field("notes")).id(look.id.with("notes")).font(FontId::proportional(size)).frame(egui::Frame::NONE).margin(egui::Margin::ZERO);
        let r = ui.add(field.hint_text("Notes (Markdown)").desired_width(f32::INFINITY).desired_rows(rows));
        if std::mem::take(&mut st.focus) {
            r.request_focus();
        }
        return r.changed();
    }
    let text = st.y.field("notes").clone();
    if text.trim().is_empty() {
        ui.label(RichText::new(if can { "No notes yet. Click here to add notes." } else { "No notes." }).size(size).color(p.faint));
    } else {
        markdown::render(ui, &text, &Md { plugins: false, ..look.md }, link, &mut None);
    }
    ui.add_space((height - (ui.cursor().top() - top)).max(0.0));
    let area = Rect::from_min_max(Pos2::new(ui.min_rect().left(), top), Pos2::new(ui.max_rect().right(), ui.cursor().top()));
    let ctx = ui.ctx().clone();
    let here = ctx.pointer_latest_pos().is_some_and(|q| area.contains(q) && ui.clip_rect().contains(q) && ctx.layer_id_at(q) == Some(ui.layer_id()));
    if can && here && link.is_none() && ctx.output(|o| o.cursor_icon) != egui::CursorIcon::PointingHand {
        ctx.set_cursor_icon(egui::CursorIcon::Text);
        if ctx.input(|i| i.pointer.primary_clicked()) {
            (st.editing, st.focus) = (true, true);
        }
    }
    false
}

// ---------------------------------------------------------------- parts of the editors

pub fn heading(ui: &mut egui::Ui, t: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(t.to_uppercase()).font(bold(11.0)).color(pal().faint));
}

pub fn text_field(ui: &mut egui::Ui, s: &mut String, hint: &str, w: f32) -> bool {
    ui.add(egui::TextEdit::singleline(s).hint_text(hint).background_color(pal().panel).desired_width(w - 8.0)).changed()
}

pub fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// A color button, with one back to the theme's color when it has its own.
pub fn color_field(ui: &mut egui::Ui, s: &mut String, def: Color32) -> bool {
    let mut c = color(s).unwrap_or(def);
    let mut changed = egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::Opaque).changed();
    if changed {
        *s = hex(c);
    }
    if !s.trim().is_empty() && small_button(ui, "rotate-ccw", "Use theme color") {
        s.clear();
        changed = true;
    }
    changed
}

pub fn small_button(ui: &mut egui::Ui, icon: &str, label: &str) -> bool {
    icons::button(ui, icon, label, 22.0, pal().muted, pal().hover, false).clicked()
}

pub fn add_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    ui.add_enabled(enabled, egui::Button::new(RichText::new(format!("+  {label}")).color(pal().muted)).stroke(Stroke::new(1.0, pal().border)).min_size(Vec2::new(0.0, 28.0))).clicked()
}

/// What the rows of a list did: changed something, or asked to lose an item or get one more.
struct Rows {
    changed: bool,
    delete: Option<usize>,
    add: bool,
}

impl Rows {
    fn any(&self) -> bool {
        self.changed || self.add || self.delete.is_some()
    }
}

/// One row per item with a delete button, and an Add button below. `limits`: fewest and most items.
fn rows(ui: &mut egui::Ui, title: &str, noun: &str, items: &mut [Y], limits: (usize, usize), mut row: impl FnMut(&mut egui::Ui, usize, &mut Y) -> bool) -> Rows {
    heading(ui, title);
    let mut out = Rows { changed: false, delete: None, add: false };
    let n = items.len();
    for (i, x) in items.iter_mut().enumerate() {
        ui.push_id((title, i), |ui| {
            ui.horizontal(|ui| {
                out.changed |= row(ui, i, x);
                if n > limits.0 && small_button(ui, "trash", &format!("Delete {noun}")) {
                    out.delete = Some(i);
                }
            });
        });
    }
    out.add = add_button(ui, &format!("Add {noun}"), n < limits.1);
    out
}

/// Width left for the text fields of a row, beside `other` and the delete button.
fn room(ui: &egui::Ui, other: f32) -> f32 {
    (ui.available_width() - other - 40.0).max(60.0)
}

/// Take item `i` out; the ones after it keep the color they show now.
fn remove_keeping_colors(items: &mut Vec<Y>, i: usize, shown: impl Fn(usize) -> Color32) {
    for (k, x) in items.iter_mut().enumerate().skip(i + 1) {
        if x.str("color").is_none() {
            *x.field("color") = hex(shown(k));
        }
    }
    items.remove(i);
}

fn letter(k: usize) -> char {
    (b'A' + (k % 26) as u8) as char
}

/// The number of steps; Some when it was changed.
fn steps(ui: &mut egui::Ui, y: &mut Y, max: i32, text: &str) -> Option<f32> {
    heading(ui, "Steps");
    let mut n = y.num("steps").unwrap_or(5.0);
    let changed = ui.horizontal(|ui| {
        let r = ui.add(egui::DragValue::new(&mut n).range(2.0..=max as f32).speed(0.1).max_decimals(0));
        ui.label(RichText::new(format!("{text} (2 to {max}).")).color(pal().muted));
        r.changed()
    });
    changed.inner.then(|| {
        n = n.round();
        *y.field("steps") = n.to_string();
        n
    })
}

// ---------------------------------------------------------------- the editors

fn edit_pie(ui: &mut egui::Ui, y: &mut Y) -> bool {
    let vals: Vec<f32> = y.list("segments").iter().map(|s| s.num("value").unwrap_or(0.0).max(0.0)).collect();
    let pct = graphs::round_percents(&vals);
    let theme = |i: usize| color(graphs::PIE_COLORS[i % 12]).unwrap();
    let items = y.items("segments");
    let r = rows(ui, "Segments", "segment", items, (0, 12), |ui, i, s| {
        let mut c = color_field(ui, s.field("color"), theme(i));
        let w = room(ui, 140.0);
        c |= text_field(ui, s.field("name"), "Name", w);
        c |= text_field(ui, s.field("value"), "Value", 80.0);
        ui.label(RichText::new(format!("{}%", pct[i])).color(pal().muted));
        c
    });
    if let Some(i) = r.delete {
        remove_keeping_colors(items, i, theme);
    }
    if r.add {
        let avg = if vals.is_empty() { 0.0 } else { (vals.iter().sum::<f32>() / vals.len() as f32).round() };
        items.push(map(&[("name", &format!("Value {}", items.len() + 1)), ("value", &(if avg > 0.0 { avg } else { 25.0 }).to_string()), ("color", "")]));
    }
    r.any()
}

fn edit_scale(ui: &mut egui::Ui, p: &Pal, y: &mut Y) -> bool {
    let cut = steps(ui, y, 15, "Number of circles on each line");
    let items = y.items("lines");
    if let Some(n) = cut {
        for l in items.iter_mut().filter(|l| l.num("value").is_some_and(|v| v > n)) {
            *l.field("value") = n.to_string();
        }
    }
    let r = rows(ui, "Lines", "line", items, (0, 12), |ui, _, l| {
        let mut c = color_field(ui, l.field("color"), p.text);
        let w = room(ui, 8.0) / 2.0;
        c |= text_field(ui, l.field("left"), "Left value", w);
        c |= text_field(ui, l.field("right"), "Right value", w);
        c
    });
    if let Some(i) = r.delete {
        items.remove(i);
    }
    if r.add {
        items.push(map(&[("left", "Value A"), ("right", "Value B"), ("value", ""), ("color", "")]));
    }
    r.any() || cut.is_some()
}

fn edit_grid(ui: &mut egui::Ui, y: &mut Y) -> bool {
    let mut changed = false;
    let mut names = |ui: &mut egui::Ui, y: &mut Y, key: &str, noun: &str, n: u8| {
        let items = y.items(key);
        let r = rows(ui, key, noun, items, (1, 10), |ui, i, s| {
            let w = room(ui, 0.0);
            text_field(ui, s.own(), &format!("{noun} {}", i + 1), w)
        });
        if r.add {
            items.push(Y::S(format!("Value {}{n}", letter(items.len()))));
        }
        if let Some(i) = r.delete {
            items.remove(i);
        }
        changed |= r.any();
        r
    };
    let r = names(ui, y, "columns", "column", 1);
    for c in y.items("cells") {
        if let Y::L(c) = c {
            if r.add {
                c.push(cell(&Y::default()));
            }
            if let Some(i) = r.delete {
                c.remove(i);
            }
        }
    }
    let r = names(ui, y, "rows", "row", 2);
    let columns = y.items("columns").len();
    if r.add {
        y.items("cells").push(Y::L(vec![cell(&Y::default()); columns]));
    }
    if let Some(i) = r.delete {
        y.items("cells").remove(i);
    }
    changed
}

/// Rows for circles. Returns whether something changed and which circle was deleted. `taken`: names a new one can't have.
fn circles(ui: &mut egui::Ui, title: &str, items: &mut Vec<Y>, max: usize, theme: impl Fn(usize) -> Color32, taken: &[String]) -> (bool, Option<usize>) {
    let r = rows(ui, title, "circle", items, (0, max), |ui, i, c| {
        let ch = color_field(ui, c.field("color"), theme(i));
        let w = room(ui, 0.0);
        text_field(ui, c.field("label"), "Label", w) | ch
    });
    if let Some(i) = r.delete {
        items.remove(i);
    }
    if r.add {
        let name = (0..26).map(|k| format!("Value {}", letter(k))).find(|n| !taken.contains(n) && !items.iter().any(|x| x.str("label") == Some(n))).unwrap_or_default();
        items.push(map(&[("label", &name), ("color", "")]));
    }
    (r.any(), r.delete)
}

fn edit_nested(ui: &mut egui::Ui, p: &Pal, y: &mut Y) -> bool {
    circles(ui, "Circles (outer to inner)", y.items("circles"), 6, |i| if i % 2 == 0 { graphs::og_fill(p) } else { graphs::og_fill2(p) }, &[]).0
}

/// The circles an overlap is made of, counted from 1.
fn sets(o: &Y) -> Vec<usize> {
    let mut s: Vec<usize> = o.list("sets").iter().filter_map(|v| v.text().and_then(number)).map(|v| v.round() as usize).collect();
    s.sort_unstable();
    s.dedup();
    s
}

fn overlap(sets: &[usize], label: &str, color: &str) -> Y {
    let mut o = map(&[("label", label), ("color", color)]);
    o.set("sets", Y::L(sets.iter().map(|s| Y::S(s.to_string())).collect()));
    o
}

fn edit_venn(ui: &mut egui::Ui, p: &Pal, y: &mut Y) -> bool {
    let old = y.list("overlaps");
    let taken: Vec<String> = old.iter().filter_map(|o| o.str("label").map(String::from)).collect();
    let (mut changed, deleted) = circles(ui, "Circles", y.items("circles"), 4, |_| graphs::og_fill(p), &taken);
    if let Some(gone) = deleted.map(|i| i + 1) {
        let keep = old.iter().map(|o| (sets(o), o)).filter(|(s, _)| !s.contains(&gone));
        let moved = keep.map(|(s, o)| overlap(&s.iter().map(|&k| k - (k > gone) as usize).collect::<Vec<_>>(), o.str("label").unwrap_or(""), o.str("color").unwrap_or(""))).collect();
        y.set("overlaps", Y::L(moved));
    }
    let names: Vec<String> = y.list("circles").iter().enumerate().map(|(i, c)| c.str("label").map(String::from).unwrap_or(format!("Circle {}", letter(i)))).collect();
    if names.len() < 2 {
        return changed;
    }
    heading(ui, "Overlaps");
    let mut all: Vec<Vec<usize>> = (1u32..1 << names.len()).filter(|m| m.count_ones() > 1).map(|m| (1..=names.len()).filter(|i| m & 1 << (i - 1) != 0).collect()).collect();
    all.sort_by_key(Vec::len);
    let list = y.items("overlaps");
    for s in all {
        let at = list.iter().position(|o| sets(o) == s);
        let mut o = at.map(|i| list[i].clone()).unwrap_or_else(|| overlap(&s, "", ""));
        let mut now = false;
        ui.push_id(&s, |ui| {
            ui.horizontal(|ui| {
                now |= color_field(ui, o.field("color"), p.bg);
                let w = room(ui, 0.0) * 0.55;
                now |= text_field(ui, o.field("label"), "Label (optional)", w);
                let of = s.iter().map(|&i| names[i - 1].as_str()).collect::<Vec<_>>().join(" + ");
                ui.add(egui::Label::new(RichText::new(of).color(pal().muted)).truncate());
            });
        });
        if now {
            changed = true;
            match at {
                Some(i) => list[i] = o,
                None => list.push(o),
            }
        }
    }
    changed
}

fn edit_radar(ui: &mut egui::Ui, p: &Pal, y: &mut Y, act: &mut usize) -> bool {
    let cut = steps(ui, y, 10, "Rings on the chart");
    let max = y.num("steps").unwrap_or(5.0);
    let axes = y.items("axes").len();
    let shapes = y.items("shapes");
    if let Some(n) = cut {
        for v in shapes.iter_mut().flat_map(|s| s.items("values")).filter(|v| v.text().and_then(number).is_some_and(|v| v > n)) {
            *v = Y::S(n.to_string());
        }
    }
    let r = rows(ui, "Shapes", "shape", shapes, (1, 8), |ui, i, s| {
        ui.radio_value(act, i, "");
        let c = color_field(ui, s.field("color"), graphs::radar_color(p, i));
        let w = room(ui, 0.0);
        text_field(ui, s.field("name"), &format!("Shape {}", i + 1), w) | c
    });
    if let Some(i) = r.delete {
        remove_keeping_colors(shapes, i, |k| graphs::radar_color(p, k));
        if *act >= shapes.len() || *act > i {
            *act = act.saturating_sub(1);
        }
    }
    if r.add {
        *act = shapes.len();
        let mut s = map(&[("name", &format!("Shape {}", shapes.len() + 1)), ("color", "")]);
        s.set("values", Y::L(vec![Y::S("0".into()); axes]));
        shapes.push(s);
    }
    let mut vals = shapes[*act].list("values");
    let items = y.items("axes");
    let v = rows(ui, "Variables", "variable", items, (3, 12), |ui, i, a| {
        let w = room(ui, 70.0);
        let mut c = text_field(ui, a.own(), &format!("Variable {}", i + 1), w);
        let mut n = vals[i].text().and_then(number).unwrap_or(0.0);
        if ui.add(egui::DragValue::new(&mut n).range(0.0..=max).speed(0.05).max_decimals(0)).changed() {
            vals[i] = Y::S(n.round().to_string());
            c = true;
        }
        c
    });
    if let Some(i) = v.delete {
        items.remove(i);
    }
    if v.add {
        items.push(Y::S(format!("Var {}", items.len() + 1)));
    }
    let shapes = y.items("shapes");
    shapes[*act].set("values", Y::L(vals));
    for l in shapes.iter_mut().map(|s| s.items("values")) {
        if let Some(i) = v.delete {
            l.remove(i);
        }
        if v.add {
            l.push(Y::S("0".into()));
        }
    }
    r.any() || v.any() || cut.is_some()
}

// ---------------------------------------------------------------- reading and writing blocks

/// One box of a grid as a map.
fn cell(c: &Y) -> Y {
    let icon = c.str("icon").and_then(graphs::icon_alias).unwrap_or("");
    let text = if icon.is_empty() { c.text().or_else(|| c.str("text")).unwrap_or("") } else { "" };
    map(&[("text", text), ("icon", icon), ("color", c.str("color").unwrap_or("")), ("fill", c.str("fill").unwrap_or(""))])
}

/// The block's values, and whether all of it was understood and would still be there after writing it back.
fn read(kind: &str, body: &str) -> (Y, bool) {
    if kind == "sankey" {
        return (sankey::read(body), true);
    }
    let (o, ok) = yaml::parse(body);
    let y = normalize(kind, &o);
    let mut kept = Vec::new();
    values(&yaml::parse(&write(kind, &y)).0, &mut kept);
    let mut had = Vec::new();
    values(&o, &mut had);
    let ok = ok && had.iter().all(|v| kept.iter().position(|k| k == v).map(|i| kept.swap_remove(i)).is_some());
    (y, ok)
}

/// Every text and number in `y`; ones that mean the same ("1,5" and "1.5", "tick" and "check") come out the same.
fn values(y: &Y, out: &mut Vec<String>) {
    match y {
        Y::S(s) => out.extend(y.text().map(|_| match (number(s), graphs::icon_alias(s)) {
            (Some(n), _) => n.to_string(),
            (_, Some(icon)) => icon.into(),
            _ => s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase(),
        })),
        Y::L(l) => l.iter().for_each(|v| values(v, out)),
        Y::M(m) => m.iter().for_each(|(_, v)| values(v, out)),
    }
}

/// The one shape the drawings and editors use (the plugin's `normalize`).
fn normalize(kind: &str, o: &Y) -> Y {
    let raw_notes = match o.get("notes") {
        Some(Y::S(s)) => s.as_str(),
        _ => "",
    };
    let mut y = map(&[("title", o.str("title").unwrap_or("")), ("subtitle", o.str("subtitle").unwrap_or("")), ("notes", raw_notes)]);
    if kind == "warframe-build" {
        warframe::read(o, &mut y);
        return y;
    }
    let take = |key: &str, max: usize| o.list(key).into_iter().take(max);
    let text = |v: Option<&str>| Y::S(v.unwrap_or("").into());
    let step = |def: f32, max: f32| o.num("steps").unwrap_or(def).round().clamp(2.0, max);
    match kind {
        "pie" => {
            let seg = |x: Y| map(&[("name", x.name().unwrap_or("")), ("value", x.str("value").unwrap_or("")), ("color", x.str("color").unwrap_or(""))]);
            y.set("segments", Y::L(take("segments", 12).map(seg).collect()));
        }
        "scale" => {
            *y.field("steps") = step(8.0, 15.0).to_string();
            y.set("lines", Y::L(take("lines", 12).map(|x| map(&["left", "right", "value", "color"].map(|k| (k, x.str(k).unwrap_or(""))))).collect()));
        }
        "grid" => {
            let row = |r: Y| if let Y::L(l) = r { l } else { vec![r] };
            let mut cells: Vec<Vec<Y>> = take("cells", 10).map(|r| row(r).iter().take(10).map(cell).collect()).collect();
            let mut cols: Vec<Y> = take("columns", 10).map(|x| text(x.name())).collect();
            let mut rows: Vec<Y> = take("rows", 10).map(|x| text(x.name())).collect();
            let n = cells.iter().map(Vec::len).max().unwrap_or(0).max(cols.len()).max(1);
            let m = cells.len().max(rows.len()).max(1);
            cols.resize(n, text(None));
            rows.resize(m, text(None));
            cells.resize(m, Vec::new());
            cells.iter_mut().for_each(|r| r.resize(n, cell(&Y::default())));
            y.set("columns", Y::L(cols));
            y.set("rows", Y::L(rows));
            y.set("cells", Y::L(cells.into_iter().map(Y::L).collect()));
        }
        "radar" => {
            let steps = step(5.0, 10.0);
            let raw: Vec<Y> = take("axes", 12).collect();
            let mut axes: Vec<Y> = raw.iter().map(|a| text(a.label())).collect();
            while axes.len() < 3 {
                axes.push(Y::S(format!("Var {}", axes.len() + 1)));
            }
            let n = axes.len();
            let shape = |name: &str, color: &str, vals: Vec<Option<f32>>| {
                let mut out = map(&[("name", name), ("color", color)]);
                out.set("values", Y::L((0..n).map(|i| Y::S(vals.get(i).copied().flatten().unwrap_or(0.0).round().clamp(0.0, steps).to_string())).collect()));
                out
            };
            let mut shapes: Vec<Y> = take("shapes", 8).map(|x| shape(x.name().unwrap_or(""), x.str("color").unwrap_or(""), x.list("values").iter().map(|v| v.text().and_then(number)).collect())).collect();
            if shapes.is_empty() {
                // Older blocks keep the values in the axes.
                shapes.push(shape("", o.str("color").unwrap_or(""), raw.iter().map(|a| a.num("value")).collect()));
            }
            *y.field("steps") = steps.to_string();
            y.set("axes", Y::L(axes));
            y.set("shapes", Y::L(shapes));
        }
        _ => {
            let circle = |x: Y| map(&[("label", x.label().unwrap_or("")), ("color", x.str("color").unwrap_or(""))]);
            y.set("circles", Y::L(take("circles", if kind == "venn" { 4 } else { 6 }).map(circle).collect()));
            y.set("overlaps", Y::L(o.list("overlaps").iter().map(|x| overlap(&sets(x), x.label().unwrap_or(""), x.str("color").unwrap_or(""))).collect()));
        }
    }
    y
}

/// "key:" and its items; an empty item is only a dash.
pub fn write_list(out: &mut Vec<String>, key: &str, items: &[Y]) {
    out.push(format!("{key}:"));
    out.extend(items.iter().map(|v| format!("  - {}", q(v.text().unwrap_or(""))).trim_end().to_string()));
}

/// Name of a field, how it is written, and whether it is left out when empty.
type Field = (&'static str, fn(&Y) -> String, bool);

fn write_maps(out: &mut Vec<String>, key: &str, items: &[Y], fields: &[Field]) {
    if items.is_empty() {
        return out.push(format!("{key}: []"));
    }
    out.push(format!("{key}:"));
    for x in items {
        for (k, (f, how, optional)) in fields.iter().enumerate() {
            let v = x.get(f).map(how).unwrap_or_default();
            if !optional || !v.is_empty() {
                kv(out, if k == 0 { "  - " } else { "    " }, f, &v);
            }
        }
    }
}

fn write_cell(c: &Y) -> String {
    if ["icon", "color", "fill"].iter().all(|k| c.str(k).is_none()) {
        return quoted(c.str("text").unwrap_or(""));
    }
    let set: Vec<String> = ["icon", "text", "color", "fill"].iter().filter(|k| **k != "text" || c.str("icon").is_none()).filter_map(|k| Some(format!("\"{k}\": {}", quoted(c.str(k)?)))).collect();
    format!("{{{}}}", set.join(", "))
}

fn write(kind: &str, y: &Y) -> String {
    if kind == "sankey" {
        return sankey::write(y);
    }
    let mut out = Vec::new();
    for key in ["title", "subtitle"] {
        kv(&mut out, "", key, &q(y.str(key).unwrap_or("")));
    }
    let text: fn(&Y) -> String = |v| q(v.text().unwrap_or(""));
    let num: fn(&Y) -> String = |v| v.text().and_then(number).map(|n| n.to_string()).unwrap_or_default();
    let nums: fn(&Y) -> String = |v| match v {
        Y::L(l) => format!("[{}]", l.iter().map(|x| x.text().and_then(number).unwrap_or(0.0).to_string()).collect::<Vec<_>>().join(", ")),
        _ => "[]".into(),
    };
    match kind {
        "pie" => write_maps(&mut out, "segments", &y.list("segments"), &[("name", text, false), ("value", num, false), ("color", text, true)]),
        "scale" => {
            kv(&mut out, "", "steps", y.str("steps").unwrap_or("8"));
            write_maps(&mut out, "lines", &y.list("lines"), &[("left", text, false), ("right", text, false), ("value", num, false), ("color", text, true)]);
        }
        "grid" => {
            write_list(&mut out, "columns", &y.list("columns"));
            write_list(&mut out, "rows", &y.list("rows"));
            out.push("cells:".into());
            for r in y.list("cells") {
                if let Y::L(r) = r {
                    out.push(format!("  - [{}]", r.iter().map(write_cell).collect::<Vec<_>>().join(", ")));
                }
            }
        }
        "radar" => {
            kv(&mut out, "", "steps", y.str("steps").unwrap_or("5"));
            write_list(&mut out, "axes", &y.list("axes"));
            write_maps(&mut out, "shapes", &y.list("shapes"), &[("name", text, false), ("color", text, true), ("values", nums, false)]);
        }
        "warframe-build" => warframe::write(&mut out, y),
        _ => {
            write_maps(&mut out, "circles", &y.list("circles"), &[("label", text, false), ("color", text, true)]);
            let named: Vec<Y> = y.list("overlaps").into_iter().filter(|o| sets(o).len() > 1 && (o.str("label").is_some() || o.str("color").is_some())).collect();
            if !named.is_empty() {
                write_maps(&mut out, "overlaps", &named, &[("sets", nums, false), ("label", text, true), ("color", text, true)]);
            }
        }
    }
    yaml::notes(&mut out, y);
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reading and writing gives back what the plugin wrote, and unusual text survives.
    #[test]
    fn blocks_survive_writing() {
        for (kind, src) in [
            ("pie", "title: A\nsubtitle:\nsegments:\n  - name: One\n    value: 25.5\n    color: \"#ff0000\"\n  - name: \"50% & #1\"\n    value:\nnotes: |-\n  # Head\n\n  - a: b\n    - c"),
            ("scale", "title:\nsubtitle:\nsteps: 8\nlines:\n  - left: Calm\n    right: \"yes\"\n    value: 6"),
            ("grid", "title:\nsubtitle:\ncolumns:\n  - A\n  -\nrows:\n  - \"1\"\ncells:\n  - [\"a, \\\"b\\\"\", {\"icon\": \"check\", \"color\": \"#ff0000\"}]"),
            ("venn", "title:\nsubtitle:\ncircles:\n  - label: A\n  - label: B's\noverlaps:\n  - sets: [1, 2]\n    label: C"),
            ("nested", "title:\nsubtitle:\ncircles: []"),
            ("radar", "title:\nsubtitle:\nsteps: 5\naxes:\n  - Var 1\n  - Var 2\n  - Var 3\nshapes:\n  - name: S\n    values: [1, 0, 5]\nnotes: |2-\n    in\n  out"),
            ("warframe-build", "title: Ash\nsubtitle:\nwarframe:\naura: Corrosive Projection\nexilus:\narcanes:\n  - Arcane Energize\n  -\nmods:\n  - Bite\n  -\n  -\n  -\n  -\n  -\n  -\n  -\nabilities:\n  - Rest & Rage\n  -\n  -\n  -\nshards:\n  - \"Tauforged Crimson: +37.5% Melee Critical Damage\"\n  -\n  -\n  -\n  -\nhidden:\n  - shards\nstats:\n  health: \"370\"\nnotes: |-\n  See [[Other]]"),
        ] {
            let (y, ok) = read(kind, src);
            assert!(ok, "{kind}");
            assert_eq!(write(kind, &y), src, "{kind}");
        }
        // Text that isn't understood stops writing.
        for bad in ["title: a\nwhat is this\nsteps: 3", "title: a # comment", "cells:\n  - [a,\n     b]", "- a"] {
            assert!(!read("grid", bad).1, "{bad}");
        }
        // So does text that would be gone after writing: comments, unknown fields, too many items, values that aren't numbers.
        let many = |n: usize| format!("segments:{}", "\n  - name: A\n    value: 1".repeat(n));
        assert!(read("pie", &many(12)).1 && !read("pie", &many(13)).1);
        for (kind, bad) in [("pie", "# mine\ntitle: a"), ("pie", "title: a\nowner: me"), ("pie", "segments:\n  - value: 12%"), ("scale", "steps: 40"), ("warframe-build", "focus: Zenurik")] {
            assert!(!read(kind, bad).1, "{bad}");
        }
        // Other ways to write the same thing are fine.
        for (kind, good) in [("pie", "segments:\n  - {label: A, value: \"1,50\"}"), ("grid", "cells:\n  - [{icon: Yes}, x y]"), ("radar", "color: red\naxes:\n  - name: A\n    value: 2"), ("warframe-build", "hidden: [Mods]\nnotes: |\n  a\n   \n  b")] {
            assert!(read(kind, good).1, "{good}");
        }
    }

    #[test]
    fn only_the_text_of_a_block_is_replaced() {
        let src = "  ```graph-pie extra\r\n  title: A\r\n  ```";
        assert_eq!(split(src), ("  ", "title: A".to_string()));
        assert_eq!(replace(src, "title: B\n\nx"), "  ```graph-pie extra\r\n  title: B\r\n\r\n  x\r\n  ```");
        assert_eq!(replace("```sankey\n```", "a"), "```sankey\na\n```");
        assert_eq!(replace("```sankey", "a"), "```sankey\na");
    }
}

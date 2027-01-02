//! The "Media Backlog Tracker" plugin: a checklist of movies, shows, books and games as a wall of covers. The block is
//! read and written line by line, so text this app doesn't know stays in it.

use crate::blocks::{self, Edit, Look};
use crate::pictures::{self, Pic, Source};
use crate::yaml::map;
use crate::{bold, icons, pal, plugins, Pal};
use eframe::egui::{self, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use std::collections::HashMap;
use std::path::Path;
use std::sync::RwLock;

const KINDS: [(&str, &str); 4] = [("movie", "Movie"), ("tv", "TV"), ("book", "Book"), ("game", "Game")];
/// A cover, a tenth smaller than the plugin's like the other blocks, with its title and year below.
const COVER: Vec2 = Vec2::new(126.0, 189.0);
const TILE: f32 = 231.0;
const GAP: f32 = 18.0;
/// How much further than the page a wheel step moves the covers: about three columns. The plugin moved two.
const WHEEL: f32 = 4.0;

#[derive(Clone, Default, PartialEq, Debug)]
struct Item {
    done: bool,
    title: String,
    year: String,
    kind: String,
}

/// "- [ ] Dune (2021) #movie"
fn parse(line: &str) -> Option<Item> {
    let rest = line.trim().strip_prefix("- [")?;
    let done = match rest.get(..2)? {
        " ]" => false,
        "x]" | "X]" => true,
        _ => return None,
    };
    let mut text = rest[2..].to_string();
    let low = text.to_ascii_lowercase();
    let tag = |k: &str| low.match_indices(&format!("#{k}")).map(|m| m.0).find(|at| !low[at + k.len() + 1..].starts_with(|c: char| c.is_alphanumeric() || c == '_'));
    let (at, kind) = KINDS.iter().filter_map(|k| Some((tag(k.0)?, k.0))).min()?;
    text.replace_range(at..at + kind.len() + 1, "");
    let mut year = String::new();
    let is_year = |at: usize| text.get(at + 1..at + 6).is_some_and(|y| y.ends_with(')') && y[..4].bytes().all(|b| b.is_ascii_digit()));
    if let Some(at) = text.match_indices('(').map(|m| m.0).find(|&at| is_year(at)) {
        year = text[at + 1..at + 5].into();
        text.replace_range(at..at + 6, "");
    }
    let title = text.trim().to_string();
    let item = Item { done, title, year, kind: kind.into() };
    (!item.shown().is_empty()).then_some(item)
}

impl Item {
    fn line(&self) -> String {
        let year = if self.year.is_empty() { String::new() } else { format!(" ({})", self.year) };
        format!("- [{}] {}{year} #{}", if self.done { "x" } else { " " }, self.title.trim(), self.kind)
    }

    /// The title without bold marks and other tags.
    fn shown(&self) -> String {
        self.title.replace("**", "").split_whitespace().filter(|w| !w.starts_with('#')).collect::<Vec<_>>().join(" ")
    }

    /// The name the plugin keeps a cover under.
    fn key(&self) -> String {
        format!("{}:{}:{}", self.kind, self.shown().to_lowercase(), self.year)
    }
}

/// The window that adds an item or changes one.
#[derive(Clone)]
struct Form {
    /// The line being changed, as it is in the block; none for a new item.
    old: Option<String>,
    item: Item,
    fresh: bool,
}

/// `body` with the line `old` replaced or, without a new one, removed; with no `old` the new line comes last.
fn change(body: &str, old: Option<&str>, new: Option<String>) -> String {
    let mut lines: Vec<String> = body.lines().map(String::from).collect();
    match old {
        None => lines.extend(new),
        Some(old) => {
            if let Some(k) = lines.iter().position(|l| l == old) {
                lines.splice(k..k + 1, new);
            }
        }
    }
    lines.join("\n")
}

/// The text after "title:" or "subtitle:" on a line of its own.
fn field(body: &str, key: &str) -> Option<(String, String)> {
    let line = body.lines().find(|l| l.strip_prefix(key).is_some_and(|r| r.starts_with(':')))?;
    let value = &line[key.len() + 1..];
    Some((line.into(), value.strip_prefix(' ').unwrap_or(value).into()))
}

fn set_field(body: &str, key: &str, value: &str, first: bool) -> String {
    let new = (!value.is_empty()).then(|| format!("{key}: {value}"));
    match (field(body, key), new) {
        (Some((old, _)), new) => change(body, Some(&old), new),
        (None, None) => body.into(),
        (None, Some(new)) => {
            let mut lines: Vec<&str> = body.lines().collect();
            lines.insert(if first { 0 } else { lines.iter().take_while(|l| l.starts_with("title:")).count() }, &new);
            lines.join("\n")
        }
    }
}

pub fn show(ui: &mut egui::Ui, body: &str, look: &Look) -> Option<Edit> {
    let p = pal();
    let items: Vec<(&str, Item)> = body.lines().filter_map(|l| Some((l, parse(l)?))).collect();
    let id = look.id.with("media-form");
    let mut form = ui.data_mut(|d| d.get_temp::<Option<Form>>(id)).flatten();
    let mut out = None;
    let w = ui.available_width();
    let pad = 18.0;
    blocks::frame(ui, look.id, w, pad, |ui| {
        let mut y = map(&[("title", &field(body, "title").unwrap_or_default().1), ("subtitle", &field(body, "subtitle").unwrap_or_default().1)]);
        let count = format!("{} of {} done", items.iter().filter(|i| i.1.done).count(), items.len());
        let button = Vec2::new(70.0, 26.0);
        let changed = blocks::titles(ui, &p, &mut y, look.edit, [20.0, 12.0], ["Media backlog", &count], button.x + 2.0 * button.y + 32.0, |ui| {
            if look.edit {
                ui.spacing_mut().item_spacing.x = 8.0;
                blocks::corner(ui, &p, button.y, &mut out);
                if blocks::tool(ui, &p, "Add", false, button, 12.0, true) {
                    form = Some(Form { old: None, item: Item { kind: items.last().map_or("movie".into(), |i| i.1.kind.clone()), ..Default::default() }, fresh: true });
                }
            }
        });
        if changed {
            let new = set_field(body, "title", y.str("title").unwrap_or(""), true);
            out = Some(Edit::Text(set_field(&new, "subtitle", y.str("subtitle").unwrap_or(""), false)));
        }
        ui.add_space(8.0);
        crate::line(ui, p.border);
        ui.add_space(12.0);
        wall(ui, &p, body, &items, look, &mut form, &mut out);
        for (kinds, name, key) in [(&["movie", "tv"][..], "Movie and TV", 0), (&["game"], "Game", 1)] {
            if DATA.read().unwrap().keys[key].is_empty() && items.iter().any(|i| kinds.contains(&i.1.kind.as_str())) {
                ui.label(RichText::new(format!("{name} covers need a free key: Settings, Media Backlog Tracker.")).size(12.0).color(p.faint));
            }
        }
    });
    if let Some(mut f) = form.take() {
        let mut close = false;
        let modal = egui::Modal::new(id).show(ui.ctx(), |ui| {
            ui.set_width(crate::fit(ui.ctx(), 360.0));
            if let Some(new) = f.show(ui, &p, &mut close) {
                out = Some(Edit::Text(change(body, f.old.as_deref(), new)));
                close = true;
            }
        });
        form = (!close && !modal.should_close()).then_some(f);
    }
    ui.data_mut(|d| d.insert_temp(id, form));
    out
}

/// The covers: up to three rows, filled column by column, moved sideways with the wheel.
fn wall(ui: &mut egui::Ui, p: &Pal, body: &str, items: &[(&str, Item)], look: &Look, form: &mut Option<Form>, out: &mut Option<Edit>) {
    let n = items.len() + look.edit as usize;
    let step = Vec2::new(COVER.x + GAP, TILE + GAP);
    let fit = ((ui.available_width() + GAP) / step.x).floor().max(1.0) as usize;
    let rows = n.div_ceil(fit).clamp(1, 3);
    ui.style_mut().always_scroll_the_only_direction = true;
    egui::ScrollArea::horizontal().id_salt("covers").wheel_scroll_multiplier(Vec2::splat(WHEEL)).show_viewport(ui, |ui, view| {
        ui.set_width((n.div_ceil(rows) as f32 * step.x - GAP).max(0.0));
        ui.set_height(rows as f32 * step.y);
        let origin = ui.max_rect().min;
        // Only the columns in sight, so covers load as they are reached.
        let from = (view.left() / step.x).max(0.0) as usize * rows;
        let to = ((view.right() / step.x).ceil().max(0.0) as usize * rows).min(n);
        for k in from..to {
            let at = Rect::from_min_size(origin + Vec2::new((k / rows) as f32 * step.x, (k % rows) as f32 * step.y), Vec2::new(COVER.x, TILE));
            let cover = Rect::from_min_size(at.min, COVER);
            let sense = if look.edit { egui::Sense::click() } else { egui::Sense::hover() };
            let Some((line, item)) = items.get(k) else {
                let r = ui.interact(cover, look.id.with("add"), sense).on_hover_cursor(egui::CursorIcon::PointingHand);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add an item"));
                let c = if r.hovered() || r.has_focus() { crate::accent() } else { p.muted };
                ui.painter().rect_stroke(cover, 4.0, Stroke::new(1.5, if c == p.muted { p.border } else { c }), egui::StrokeKind::Inside);
                icons::paint(ui.painter(), Rect::from_center_size(cover.center() - Vec2::new(0.0, 10.0), Vec2::splat(26.0)), "plus", c);
                ui.painter().text(cover.center() + Vec2::new(0.0, 16.0), egui::Align2::CENTER_CENTER, "Add", FontId::proportional(13.0), c);
                if r.clicked() {
                    *form = Some(Form { old: None, item: Item { kind: items.last().map_or("movie".into(), |i| i.1.kind.clone()), ..Default::default() }, fresh: true });
                }
                continue;
            };
            let title = item.shown();
            let r = ui.interact(at, look.id.with(("item", k)), sense);
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, item.done, format!("{title} {}", item.year)));
            let faded = if item.done { 0.4 } else { 1.0 };
            ui.painter().rect_filled(cover, 4.0, p.hover.gamma_multiply(faded));
            match pictures::get(ui.ctx(), Source::Cover(item.key()), 400, false) {
                Pic::Ready(t) => {
                    // Fills the frame; what sticks out is cut off evenly.
                    let s = t.resolution_vec2();
                    let part = COVER / (COVER / s).max_elem() / s;
                    let uv = Rect::from_center_size(Pos2::new(0.5, 0.5), part);
                    egui::Image::new(&t).uv(uv).corner_radius(4.0).tint(egui::Color32::WHITE.gamma_multiply(faded)).paint_at(ui, cover);
                }
                pic => {
                    let icon = match item.kind.as_str() {
                        "game" => "gamepad-2",
                        "book" => "book",
                        "tv" => "tv",
                        _ => "clapperboard",
                    };
                    let c = if matches!(pic, Pic::Loading) { p.border } else { p.faint };
                    icons::paint(ui.painter(), Rect::from_center_size(cover.center(), Vec2::splat(30.0)), icon, c);
                }
            }
            if item.done {
                let c = cover.right_top() + Vec2::new(-15.0, 15.0);
                ui.painter().circle_filled(c, 10.0, crate::accent());
                icons::paint(ui.painter(), Rect::from_center_size(c, Vec2::splat(13.0)), "check", egui::Color32::WHITE);
            }
            if look.edit && (r.hovered() || r.has_focus()) {
                ui.painter().rect_stroke(cover, 4.0, Stroke::new(2.0, crate::accent()), egui::StrokeKind::Inside);
            }
            let below = Rect::from_min_max(cover.left_bottom() + Vec2::new(0.0, 6.0), at.max);
            let mut text = ui.new_child(egui::UiBuilder::new().max_rect(below));
            text.spacing_mut().item_spacing.y = 1.0;
            let c = if item.done { p.muted } else { p.text };
            text.add(egui::Label::new(RichText::new(&title).font(bold(12.5)).color(c)).truncate().selectable(false).sense(egui::Sense::hover()));
            text.add(egui::Label::new(RichText::new(&item.year).size(12.0).color(p.muted)).selectable(false));
            if look.edit {
                let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
                if r.clicked() {
                    *form = Some(Form { old: Some(line.to_string()), item: item.clone(), fresh: true });
                }
                r.context_menu(|ui| {
                    if ui.button(if item.done { "Mark as not done" } else { "Mark as done" }).clicked() {
                        let at = line.find('[').unwrap() + 1;
                        let mut new = line.to_string();
                        new.replace_range(at..at + 1, if item.done { " " } else { "x" });
                        *out = Some(Edit::Text(change(body, Some(line), Some(new))));
                    }
                    if ui.button("Edit").clicked() {
                        *form = Some(Form { old: Some(line.to_string()), item: item.clone(), fresh: true });
                    }
                    if ui.button("Delete").clicked() {
                        *out = Some(Edit::Text(change(body, Some(line), None)));
                    }
                });
                r.on_hover_text(title);
            }
        }
    });
}

impl Form {
    /// The new line when it is saved, or an empty one when the item is deleted.
    fn show(&mut self, ui: &mut egui::Ui, p: &Pal, close: &mut bool) -> Option<Option<String>> {
        ui.label(RichText::new(if self.old.is_some() { "Edit item" } else { "Add to backlog" }).font(bold(18.0)));
        ui.add_space(8.0);
        let edit = |text| egui::TextEdit::singleline(text).font(FontId::proportional(16.0));
        let title = ui.add(edit(&mut self.item.title).hint_text("Title").desired_width(f32::INFINITY));
        if std::mem::take(&mut self.fresh) {
            title.request_focus();
        }
        ui.add_space(4.0);
        let year = ui.add(edit(&mut self.item.year).hint_text("Year").char_limit(4).desired_width(80.0));
        ui.label(RichText::new("The year is optional. It helps to find the right cover.").size(12.0).color(p.muted));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (kind, name) in KINDS {
                ui.radio_value(&mut self.item.kind, kind.into(), name);
            }
        });
        ui.checkbox(&mut self.item.done, "Done");
        ui.add_space(8.0);
        let ok = !self.item.shown().is_empty() && matches!(self.item.year.len(), 0 | 4) && self.item.year.bytes().all(|b| b.is_ascii_digit());
        let enter = (title.lost_focus() || year.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut out = None;
        ui.horizontal(|ui| {
            if self.old.is_some() && ui.button("Delete").clicked() {
                out = Some(None);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                *close |= ui.button("Cancel").clicked();
                let label = RichText::new(if self.old.is_some() { "Save" } else { "Add" }).color(egui::Color32::WHITE);
                if ui.add_enabled(ok, egui::Button::new(label).fill(crate::accent())).clicked() || (ok && enter) {
                    out = Some(Some(self.item.line()));
                }
            });
        });
        out
    }
}

// ---------------------------------------------------------------- finding covers

/// The keys for TMDB and SteamGridDB, and the covers the plugin found in this vault.
#[derive(Default)]
pub struct Data {
    pub keys: [String; 2],
    pub covers: HashMap<String, String>,
}

static DATA: std::sync::LazyLock<RwLock<Data>> = std::sync::LazyLock::new(RwLock::default);

/// Keys typed in Settings come before the vault's own.
pub fn open_vault(root: &Path, keys: &[String; 2]) {
    let mut data = plugins::media_tracker(root);
    for (k, own) in data.keys.iter_mut().zip(keys) {
        if !own.is_empty() {
            *k = own.clone();
        }
        // They go into addresses and headers.
        k.retain(|c| c.is_ascii_alphanumeric());
    }
    *DATA.write().unwrap() = data;
    pictures::retry_covers();
}

/// The picture for an item's key, from the web. Waits, so only for the threads that load pictures.
pub fn cover(key: &str) -> Option<Vec<u8>> {
    let (known, keys) = {
        let d = DATA.read().unwrap();
        (d.covers.get(key).cloned(), d.keys.clone())
    };
    if let Some(img) = known.and_then(|url| pictures::web(&url, None)) {
        return Some(img);
    }
    let (kind, rest) = key.split_once(':')?;
    let (title, year) = rest.rsplit_once(':')?;
    let url = search(kind, title, year, &keys).or_else(|| {
        // "Ip Man (Series)" is only found as "Ip Man", and a year can be off by one.
        let plain = title.split('(').next().unwrap().trim();
        (!plain.is_empty() && (plain != title || !year.is_empty())).then(|| search(kind, plain, "", &keys))?
    })?;
    pictures::web(&url, None)
}

fn search(kind: &str, title: &str, year: &str, [tmdb, games]: &[String; 2]) -> Option<String> {
    let json = |url: &str, key: Option<&str>| serde_json::from_slice::<serde_json::Value>(&pictures::web(url, key)?).ok();
    let q = pictures::percent(title);
    match kind {
        "book" => {
            let d = json(&format!("https://openlibrary.org/search.json?title={q}&limit=1&fields=cover_i"), None)?;
            Some(format!("https://covers.openlibrary.org/b/id/{}-L.jpg", d["docs"][0]["cover_i"].as_u64()?))
        }
        "game" if !games.is_empty() => {
            let d = json(&format!("https://www.steamgriddb.com/api/v2/search/autocomplete/{q}"), Some(games))?;
            let d = json(&format!("https://www.steamgriddb.com/api/v2/grids/game/{}?dimensions=600x900", d["data"][0]["id"].as_u64()?), Some(games))?;
            Some(d["data"][0]["url"].as_str()?.into())
        }
        "movie" | "tv" if !tmdb.is_empty() => {
            let year = if year.is_empty() { String::new() } else { format!("&year={year}") };
            let d = json(&format!("https://api.themoviedb.org/3/search/{kind}?api_key={tmdb}&query={q}{year}"), None)?;
            Some(format!("https://image.tmdb.org/t/p/w342{}", d["results"][0]["poster_path"].as_str()?))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_lines_of_a_checklist() {
        let item = |l: &str| parse(l).map(|i| (i.done, i.shown(), i.year, i.kind));
        let is = |done, title: &str, year: &str, kind: &str| Some((done, title.to_string(), year.to_string(), kind.to_string()));
        assert_eq!(item("- [ ] Crysis (Series) (2007) #game"), is(false, "Crysis (Series)", "2007", "game"));
        assert_eq!(item("- [x] **The Bear** #tv #mine  "), is(true, "The Bear", "", "tv"));
        assert_eq!(item("- [ ] Amélie (été) #Movie"), is(false, "Amélie (été)", "", "movie"));
        for no in ["", "- [ ] Dune", "- [ ] #movie", "- [ ] A #movies", "- [-] A #tv", "Dune #movie", "- [é"] {
            assert_eq!(item(no), None, "{no}");
        }
        assert_eq!(parse("- [ ] Metaphor: ReFantazio (2024) #game").unwrap().key(), "game:metaphor: refantazio:2024");
        let line = "- [x] Dune #sand (2021) #movie";
        assert_eq!(parse(line).unwrap().line(), line);
    }

    #[test]
    fn changes_leave_the_rest_alone() {
        let body = "\n- [ ] A #game  \nmy words\n- [ ] B #tv";
        assert_eq!(change(body, None, Some("- [ ] C #tv".into())), "\n- [ ] A #game  \nmy words\n- [ ] B #tv\n- [ ] C #tv");
        assert_eq!(change(body, Some("- [ ] A #game  "), None), "\nmy words\n- [ ] B #tv");
        assert_eq!(change(body, Some("gone"), None), body);
        let two = set_field(&set_field("- [ ] A #tv", "subtitle", "s ", false), "title", "T: 1", true);
        assert_eq!(two, "title: T: 1\nsubtitle: s \n- [ ] A #tv");
        assert_eq!((field(&two, "title").unwrap().1, field(&two, "subtitle").unwrap().1), ("T: 1".into(), "s ".into()));
        assert_eq!(set_field(&set_field(&two, "title", "", true), "subtitle", "", false), "- [ ] A #tv");
    }

    /// A wheel step over the covers moves them far, not the page, and only covers in sight are drawn.
    #[test]
    fn the_wall_scrolls_and_adds() {
        let ctx = egui::Context::default();
        crate::fonts(&ctx);
        let mut body = (0..100).map(|k| format!("- [ ] N{k} #game")).collect::<Vec<_>>().join("\n");
        let look = Look { id: egui::Id::unique("m"), wide: false, edit: true, md: crate::markdown::Md { size: 16.0, bionic: None, icons: false, plugins: true } };
        let mut time = 0.0;
        let mut frame = |body: &mut String, events: Vec<egui::Event>| {
            time += 0.05;
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 900.0)));
            let mut seen = Vec::new();
            let mut out = ctx.run_ui(egui::RawInput { screen_rect, events, time: Some(time), ..Default::default() }, |ui| {
                if let Some(Edit::Text(new)) = show(ui, body, &look) {
                    *body = new;
                }
            });
            out.textures_delta.clear();
            for s in &out.shapes {
                if let egui::Shape::Text(t) = &s.shape {
                    seen.push((t.galley.text().to_string(), t.pos));
                }
            }
            seen
        };
        let find = |seen: &[(String, Pos2)], t: &str| seen.iter().find(|s| s.0 == t).map(|s| s.1);
        frame(&mut body, vec![]);
        let seen = frame(&mut body, vec![egui::Event::PointerMoved(Pos2::new(400.0, 300.0))]);
        let x = find(&seen, "N12").unwrap().x;
        assert!(find(&seen, "N0").is_some() && find(&seen, "N60").is_none());
        let wheel = |y| egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, y), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Default::default() };
        frame(&mut body, vec![wheel(-120.0)]);
        let mut seen = Vec::new();
        for _ in 0..30 {
            seen = frame(&mut body, vec![]);
        }
        let moved = x - find(&seen, "N12").map_or(f32::NAN, |p| p.x);
        assert!((moved - 480.0).abs() < 2.0, "a step moved {moved}");
        // The button in the corner opens the window; Enter adds the item as the last line.
        let add = find(&seen, "Add").unwrap() + Vec2::splat(4.0);
        frame(&mut body, vec![egui::Event::PointerMoved(add)]);
        for pressed in [true, false] {
            frame(&mut body, vec![egui::Event::PointerButton { pos: add, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
        frame(&mut body, vec![]);
        frame(&mut body, vec![egui::Event::Text("New one".into())]);
        frame(&mut body, vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
        assert!(body.ends_with("- [ ] N99 #game\n- [ ] New one #game"), "{}", &body[body.len() - 60..]);
    }
}

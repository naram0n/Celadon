//! How an image board is shown and worked on: moving around, arranging pictures and marking them up.
//! The mouse wheel zooms; dragging with the right or middle button, or with Space held, moves the view.

use crate::boards::{random_id, rows, Item, Kind, Sheet, Source};
use crate::*;
use std::collections::HashSet;

/// Tool, icon, name, key.
const TOOLS: [(Option<Kind>, &str, &str, egui::Key); 7] = [
    (None, "mouse-pointer-2", "Select and move (V)", egui::Key::V),
    (Some(Kind::Pen), "pencil", "Pen (P)", egui::Key::P),
    (Some(Kind::Highlighter), "highlighter", "Highlighter (H)", egui::Key::H),
    (Some(Kind::Arrow), "arrow-up-right", "Arrow (A)", egui::Key::A),
    (Some(Kind::Box), "square", "Box (B)", egui::Key::B),
    (Some(Kind::Circle), "circle", "Circle (C)", egui::Key::C),
    (Some(Kind::Text), "type", "Text (T)", egui::Key::T),
];
const COLORS: [(&str, Color32); 7] = [
    ("Red", Color32::from_rgb(240, 62, 62)),
    ("Orange", Color32::from_rgb(255, 146, 43)),
    ("Yellow", Color32::from_rgb(255, 212, 59)),
    ("Green", Color32::from_rgb(64, 192, 87)),
    ("Blue", Color32::from_rgb(51, 154, 240)),
    ("White", Color32::WHITE),
    ("Black", Color32::BLACK),
];
/// Line widths on the screen when drawn.
const WIDTHS: [(&str, f32); 3] = [("Thin", 2.5), ("Medium", 5.0), ("Thick", 10.0)];
/// Pictures are loaded as large as they are shown, in steps of two, so big ones cost no more than small ones.
const SMALL: u32 = 256;
const LARGE: u32 = 4096;
/// How much of them stays loaded.
const KEEP: usize = 512 << 20;
/// How often to look for changes from other computers.
const LOOK: Duration = Duration::from_secs(2);

/// From one set of coordinates to another.
#[derive(Clone, Copy)]
struct Map {
    o: Vec2,
    s: f32,
}

impl Map {
    fn to(self, p: Pos2) -> Pos2 {
        (p.to_vec2() * self.s + self.o).to_pos2()
    }
    fn back(self, p: Pos2) -> Pos2 {
        ((p.to_vec2() - self.o) / self.s).to_pos2()
    }
    fn rect(self, r: Rect) -> Rect {
        Rect::from_min_max(self.to(r.min), self.to(r.max))
    }
    fn then(self, next: Map) -> Map {
        Map { o: next.o + self.o * next.s, s: self.s * next.s }
    }
}

enum Drag {
    Move { from: Pos2, before: Vec<(String, Item)> },
    /// `fixed`: the corner that stays; `corner`: where the dragged one was.
    Resize { fixed: Pos2, corner: Pos2, before: Vec<(String, Item)> },
    Marquee { from: Pos2, before: HashSet<String> },
    /// A mark being drawn, in the board's coordinates.
    Draw(Item),
}

struct Typing {
    /// None: new.
    id: Option<String>,
    /// In the board's coordinates.
    item: Item,
    fresh: bool,
}

pub struct View {
    /// The board's point in the middle of the screen.
    mid: Pos2,
    zoom: f32,
    /// Show everything at the next frame.
    fit: bool,
    tool: Option<Kind>,
    color: Color32,
    width: f32,
    selected: HashSet<String>,
    drag: Option<Drag>,
    typing: Option<Typing>,
    looked: Instant,
    zoomed: Instant,
    /// Larger pictures that are loaded: when last shown, and their bytes.
    used: HashMap<(PathBuf, u32), (Instant, usize)>,
}

impl Default for View {
    fn default() -> Self {
        let now = Instant::now();
        Self { mid: Pos2::ZERO, zoom: 1.0, fit: true, tool: None, color: COLORS[0].1, width: WIDTHS[1].1, selected: HashSet::new(), drag: None, typing: None, looked: now, zoomed: now, used: HashMap::new() }
    }
}

impl View {
    /// New pictures: select them, and on an empty board show all of them.
    pub fn placed(&mut self, ids: Vec<String>, first: bool) {
        self.selected = ids.into_iter().collect();
        self.tool = None;
        self.fit |= first;
    }

    fn map(&self, area: Rect) -> Map {
        Map { o: area.center().to_vec2() - self.mid.to_vec2() * self.zoom, s: self.zoom }
    }

    fn zoom_at(&mut self, area: Rect, at: Pos2, by: f32) {
        let world = self.map(area).back(at);
        self.zoom = (self.zoom * by).clamp(0.01, 40.0);
        self.mid += world - self.map(area).back(at);
        self.zoomed = Instant::now();
    }
}

/// Its letters, laid out at `size` and drawn elsewhere at any scale: a new size for every zoom step would fill the font's memory.
fn letters(p: &egui::Painter, i: &Item, size: f32) -> Arc<egui::Galley> {
    p.layout_no_wrap(i.text.clone(), FontId::proportional(size), i.color)
}

/// What it covers, without the thickness of its line.
fn bounds(p: &egui::Painter, i: &Item) -> Rect {
    if i.kind == Kind::Text {
        return Rect::from_min_size(i.pts[0], letters(p, i, 32.0).size() * (i.width / 32.0));
    }
    Rect::from_points(&i.pts)
}

fn moved(i: &Item, f: impl Fn(Pos2) -> Pos2, scale: f32) -> Item {
    Item { pts: i.pts.iter().map(|p| f(*p)).collect(), width: i.width * scale, ..i.clone() }
}

fn segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let (ab, ap) = (b - a, p - a);
    let t = if ab.length_sq() > 0.0 { (ap.dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
    (ap - ab * t).length()
}

/// Whether `at` is on it, give or take `slack`. Boxes and circles are only their line, so what is inside can be reached.
fn touches(p: &egui::Painter, i: &Item, at: Pos2, slack: f32) -> bool {
    let slack = slack + i.width / 2.0;
    let r = Rect::from_points(&i.pts);
    match i.kind {
        Kind::Image => r.contains(at),
        Kind::Text => bounds(p, i).contains(at),
        Kind::Box => r.expand(slack).contains(at) && !r.shrink(slack).contains(at),
        Kind::Circle => {
            let inside = |r: Rect| r.is_positive() && ((at - r.center()) / (r.size() / 2.0)).length() <= 1.0;
            inside(r.expand(slack)) && !inside(r.shrink(slack))
        }
        _ => i.pts.len() == 1 && i.pts[0].distance(at) <= slack || i.pts.windows(2).any(|w| segment_distance(at, w[0], w[1]) <= slack),
    }
}

/// `m`: from the item's coordinates to the screen.
fn paint(p: &egui::Painter, i: &Item, m: Map) {
    let w = i.width * m.s;
    let pts: Vec<Pos2> = i.pts.iter().map(|q| m.to(*q)).collect();
    let line = Stroke::new(w, i.color);
    match i.kind {
        Kind::Image => {}
        Kind::Pen if pts.len() == 1 => _ = p.circle_filled(pts[0], w / 2.0, i.color),
        Kind::Pen => {
            for end in [pts[0], pts[pts.len() - 1]] {
                p.circle_filled(end, w / 2.0, i.color);
            }
            p.add(egui::Shape::line(pts, line));
        }
        Kind::Highlighter => _ = p.add(egui::Shape::line(pts, Stroke::new(w, i.color.gamma_multiply(0.4)))),
        Kind::Arrow => {
            let (a, b) = (pts[0], pts[1]);
            let head = (w * 4.0).min(a.distance(b));
            let dir = (b - a).normalized();
            let base = b - dir * head;
            p.line_segment([a, base + dir * head * 0.2], line);
            p.add(egui::Shape::convex_polygon(vec![b, base + dir.rot90() * head * 0.5, base - dir.rot90() * head * 0.5], i.color, Stroke::NONE));
        }
        Kind::Box => _ = p.rect_stroke(Rect::from_points(&pts), w, line, egui::StrokeKind::Middle),
        Kind::Circle => {
            let r = Rect::from_points(&pts);
            p.add(egui::Shape::ellipse_stroke(r.center(), r.size() / 2.0, line));
        }
        Kind::Text if w < 2.0 => {} // too small to read
        Kind::Text => {
            let size = 2f32.powf(w.log2().ceil()).clamp(8.0, 128.0);
            let mut s = egui::Shape::galley(Pos2::ZERO, letters(p, i, size), i.color);
            s.transform(egui::emath::TSTransform::new(pts[0].to_vec2(), w / size));
            p.add(s);
        }
    }
}

impl Sheet {
    /// From the item's own coordinates to the board's.
    fn frame(&self, i: &Item) -> Map {
        match self.items.get(&i.on) {
            Some(pic) => Map { o: pic.pts[0].to_vec2(), s: pic.pts[1].x - pic.pts[0].x },
            None => Map { o: Vec2::ZERO, s: 1.0 },
        }
    }

    fn on_board(&self, i: &Item) -> Item {
        let f = self.frame(i);
        Item { on: String::new(), ..moved(i, |p| f.to(p), f.s) }
    }

    /// A mark in the board's coordinates, put on the picture it is drawn over, if any.
    fn attach(&self, i: Item) -> Item {
        if i.kind == Kind::Image {
            return i;
        }
        let r = if i.kind == Kind::Text { Rect::from_min_size(i.pts[0], Vec2::ZERO) } else { Rect::from_points(&i.pts) };
        let holds = |pic: &Item| {
            let on = Rect::from_min_max(pic.pts[0], pic.pts[1]);
            match i.kind {
                // An arrow from one picture to another belongs to neither.
                Kind::Arrow => i.pts.iter().all(|p| on.contains(*p)),
                _ => on.contains(r.center()) && r.width() < on.width() * 1.3 && r.height() < on.height() * 1.3,
            }
        };
        let on = self.order.iter().rev().find(|id| self.items[*id].kind == Kind::Image && holds(&self.items[*id]));
        let Some(on) = on else { return i };
        let f = self.frame(&Item { on: on.clone(), ..i.clone() });
        Item { on: on.clone(), ..moved(&i, |p| f.back(p), 1.0 / f.s) }
    }

    fn hit(&self, p: &egui::Painter, at: Pos2, slack: f32) -> Option<String> {
        self.order.iter().rev().find(|id| touches(p, &self.on_board(&self.items[*id]), at, slack)).cloned()
    }

    fn around(&self, p: &egui::Painter, ids: impl Iterator<Item = impl AsRef<str>>) -> Rect {
        ids.filter_map(|id| self.items.get(id.as_ref())).fold(Rect::NOTHING, |r, i| r | self.frame(i).rect(bounds(p, i)))
    }

    /// The selected items, without marks that move along with their picture anyway.
    fn movers(&self) -> Vec<(String, Item)> {
        self.order.iter().filter(|id| self.view.selected.contains(*id)).map(|id| (id.clone(), self.items[id].clone())).filter(|(_, i)| !self.view.selected.contains(&i.on)).collect()
    }

    /// Show the dragged items where `f` puts them, a point of the board to another.
    fn drag_to(&mut self, before: &[(String, Item)], f: impl Fn(Pos2) -> Pos2, scale: f32) {
        for (id, i) in before {
            let m = self.frame(i);
            let new = moved(i, |p| m.back(f(m.to(p))), scale);
            self.items.insert(id.clone(), new);
        }
    }

    /// Keep what a drag did. A mark dropped on another picture goes with that one from then on.
    fn drop_items(&mut self, before: Vec<(String, Item)>) {
        let edits = before.into_iter().filter_map(|(id, old)| {
            let new = self.items.get(&id)?.clone();
            (new != old).then(|| (id, Some(self.attach(self.on_board(&new)))))
        }).collect();
        self.change(edits);
    }

    fn remove_selected(&mut self) {
        let gone = std::mem::take(&mut self.view.selected);
        self.change(gone.into_iter().map(|id| (id, None)).collect());
    }

    fn copy_selected(&mut self) {
        let z = self.next_z(true);
        let mut out: Vec<(String, Option<Item>)> = Vec::new();
        let mut picked = HashSet::new();
        for (k, (id, i)) in self.movers().into_iter().enumerate() {
            let step = 24.0 / self.view.zoom / self.frame(&i).s;
            let new = random_id();
            picked.insert(new.clone());
            let marks = self.items.values().filter(|m| i.kind == Kind::Image && m.on == id);
            out.extend(marks.map(|m| (random_id(), Some(Item { on: new.clone(), ..m.clone() }))));
            out.push((new, Some(Item { z: z + k as f64, ..moved(&i, |p| p + Vec2::splat(step), 1.0) })));
        }
        self.change(out);
        self.view.selected = picked;
    }

    fn restack(&mut self, top: bool) {
        let z = self.next_z(top);
        let all = self.movers();
        let n = all.len();
        let edits = all.into_iter().enumerate().map(|(k, (id, i))| (id, Some(Item { z: if top { z + k as f64 } else { z - (n - 1 - k) as f64 }, ..i }))).collect();
        self.change(edits);
    }

    /// Put the selected pictures, or all of them, in rows of one height. They keep about their place, order and size.
    fn tidy(&mut self) {
        let pics = |s: &Sheet, all: bool| -> Vec<(String, Item)> { s.order.iter().filter(|id| all || s.view.selected.contains(*id)).map(|id| (id.clone(), s.items[id].clone())).filter(|(_, i)| i.kind == Kind::Image).collect() };
        let mut list = pics(self, false);
        if list.len() < 2 {
            list = pics(self, true);
        }
        if list.is_empty() {
            return;
        }
        let height = list.iter().map(|(_, i)| i.pts[1].y - i.pts[0].y).sum::<f32>() / list.len() as f32;
        let mid = |i: &Item| i.pts[0].lerp(i.pts[1], 0.5);
        list.sort_by_key(|(_, i)| ((mid(i).y / height).round() as i64, mid(i).x as i64));
        let corner = list.iter().fold(Pos2::new(f32::MAX, f32::MAX), |c, (_, i)| c.min(i.pts[0]));
        let sizes: Vec<Vec2> = list.iter().map(|(_, i)| i.pts[1] - i.pts[0]).collect();
        let edits = list.into_iter().zip(rows(&sizes, height)).map(|((id, i), r)| {
            let r = r.translate(corner.to_vec2());
            (id, Some(Item { pts: vec![r.min, r.max], ..i }))
        }).collect();
        self.change(edits);
    }

    fn type_at(&mut self, id: Option<String>, item: Item) {
        self.view.typing = Some(Typing { id, item, fresh: true });
        self.view.selected.clear();
    }

    pub fn finish_typing(&mut self) {
        let Some(t) = self.view.typing.take() else { return };
        self.view.tool = None;
        let old = t.id.as_ref().and_then(|id| self.items.get(id)).map(|i| self.on_board(i));
        let new = Some(t.item).filter(|i| !i.text.trim().is_empty());
        if old.as_ref().map(|i| &i.text) != new.as_ref().map(|i| &i.text) {
            let new = new.map(|i| self.attach(i));
            self.change(vec![(t.id.unwrap_or_else(random_id), new)]);
        }
    }

    fn finish_drag(&mut self) {
        match self.view.drag.take() {
            Some(Drag::Move { before, .. } | Drag::Resize { before, .. }) => self.drop_items(before),
            Some(Drag::Draw(i)) => {
                if i.pts.len() > 1 && Rect::from_points(&i.pts).size().max_elem() * self.view.zoom > 3.0 {
                    let new = self.attach(i);
                    self.change(vec![(random_id(), Some(new))]);
                }
            }
            _ => {}
        }
    }

    fn new_mark(&self, kind: Kind, pts: Vec<Pos2>) -> Item {
        let w = self.view.width / self.view.zoom;
        let width = match kind {
            Kind::Highlighter => w * 5.0,
            Kind::Text => w * 5.0 + 8.0 / self.view.zoom,
            _ => w,
        };
        Item { kind, on: String::new(), z: self.next_z(true), color: self.view.color, width, pts, text: String::new() }
    }

    // ------------------------------------------------------------ the screen

    fn pointer(&mut self, ui: &egui::Ui, r: &egui::Response) {
        let (area, p) = (r.rect, ui.painter());
        let left = egui::PointerButton::Primary;
        let (space, shift, scroll, pinch, press, now) = ui.input(|i| (i.key_down(egui::Key::Space), i.modifiers.shift, i.smooth_scroll_delta().y, i.zoom_delta(), i.pointer.press_origin(), i.pointer.interact_pos()));
        let hand = space && self.view.typing.is_none();
        // Two fingers move the view and zoom it. What the first one began before the second came down doesn't count.
        if let Some(t) = ui.input(|i| i.multi_touch()).filter(|t| area.contains(t.center_pos)) {
            if matches!(self.view.drag, Some(Drag::Draw(_) | Drag::Marquee { .. })) {
                self.view.drag = None;
            }
            self.finish_drag();
            self.view.zoom_at(area, t.center_pos, t.zoom_delta);
            self.view.mid -= t.translation_delta / self.view.zoom;
            return;
        }
        if let Some(at) = r.hover_pos() {
            let by = pinch * if pinch == 1.0 { (scroll * 0.002).exp() } else { 1.0 };
            if by != 1.0 {
                self.view.zoom_at(area, at, by);
            }
        }
        if r.dragged_by(egui::PointerButton::Secondary) || r.dragged_by(egui::PointerButton::Middle) || (hand && self.view.drag.is_none() && r.dragged_by(left)) {
            self.view.mid -= r.drag_delta() / self.view.zoom;
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            return;
        }
        let m = self.view.map(area);
        let slack = 6.0 / m.s;
        let Some(now) = now.map(|p| m.back(p)) else { return };
        if r.drag_started_by(left) && !hand {
            self.finish_typing();
            let from = press.map_or(now, |p| m.back(p));
            let grip = self.grips(p).and_then(|b| corners(b).into_iter().find(|(c, _)| m.to(*c).distance(m.to(from)) < 11.0));
            self.view.drag = Some(match (self.view.tool, grip) {
                (Some(Kind::Text), _) => return,
                (Some(k), _) => Drag::Draw(self.new_mark(k, if matches!(k, Kind::Pen | Kind::Highlighter) { vec![from] } else { vec![from, from] })),
                (None, Some((corner, fixed))) => Drag::Resize { fixed, corner, before: self.movers() },
                _ => match self.hit(p, from, slack) {
                    Some(id) => {
                        if !self.view.selected.contains(&id) {
                            if !shift {
                                self.view.selected.clear();
                            }
                            self.view.selected.insert(id);
                        }
                        Drag::Move { from, before: self.movers() }
                    }
                    None => Drag::Marquee { from, before: if shift { self.view.selected.clone() } else { HashSet::new() } },
                },
            });
        }
        if r.dragged_by(left) {
            match self.view.drag.take() {
                Some(Drag::Move { from, before }) => {
                    self.drag_to(&before, |p| p + (now - from), 1.0);
                    self.view.drag = Some(Drag::Move { from, before });
                }
                Some(Drag::Resize { fixed, corner, before }) => {
                    // As far along the diagonal as the mouse is, so nothing is ever squashed.
                    let d = corner - fixed;
                    let k = ((now - fixed).dot(d) / d.length_sq()).max(0.02);
                    self.drag_to(&before, |p| fixed + (p - fixed) * k, k);
                    self.view.drag = Some(Drag::Resize { fixed, corner, before });
                }
                Some(Drag::Marquee { from, before }) => {
                    let box_ = Rect::from_two_pos(from, now);
                    self.view.selected = before.clone();
                    for id in &self.order {
                        if box_.intersects(self.around(p, [id].into_iter())) {
                            self.view.selected.insert(id.clone());
                        }
                    }
                    self.view.drag = Some(Drag::Marquee { from, before });
                }
                Some(Drag::Draw(mut i)) => {
                    if matches!(i.kind, Kind::Pen | Kind::Highlighter) {
                        // Every place the mouse was, also between two frames.
                        let path: Vec<Pos2> = ui.input(|x| x.events.iter().filter_map(|e| if let egui::Event::PointerMoved(p) = e { Some(m.back(*p)) } else { None }).collect());
                        for q in path {
                            if q.distance(i.pts[i.pts.len() - 1]) * m.s > 1.5 {
                                i.pts.push(q);
                            }
                        }
                    } else {
                        let d = now - i.pts[0];
                        let even = shift && i.kind != Kind::Arrow;
                        i.pts[1] = if even { i.pts[0] + Vec2::new(d.x.signum(), d.y.signum()) * d.abs().max_elem() } else { now };
                    }
                    self.view.drag = Some(Drag::Draw(i));
                }
                None => {}
            }
        }
        if r.drag_stopped() {
            self.finish_drag();
        }
        if r.clicked_by(left) && !hand {
            let hit = self.hit(p, now, slack);
            if self.view.typing.is_some() {
                self.finish_typing();
            } else if let Some(id) = hit.clone().filter(|id| self.items[id].kind == Kind::Text && (self.view.tool == Some(Kind::Text) || r.double_clicked())) {
                let item = self.on_board(&self.items[&id]);
                self.type_at(Some(id), item);
            } else {
                match self.view.tool {
                    Some(Kind::Text) => {
                        let mut i = self.new_mark(Kind::Text, vec![now]);
                        i.pts[0].y -= i.width * 0.6; // the first line's middle is where the click was
                        self.type_at(None, i);
                    }
                    Some(Kind::Pen) => {
                        let dot = self.attach(self.new_mark(Kind::Pen, vec![now]));
                        self.change(vec![(random_id(), Some(dot))]);
                    }
                    Some(_) => {}
                    None => {
                        if !shift {
                            self.view.selected.clear();
                        }
                        if let Some(id) = hit {
                            if !self.view.selected.remove(&id) {
                                self.view.selected.insert(id);
                            }
                        }
                    }
                }
            }
        }
        if r.hovered() {
            let grip = self.grips(p).and_then(|b| corners(b).into_iter().find(|(c, _)| m.to(*c).distance(m.to(now)) < 11.0));
            ui.ctx().set_cursor_icon(match (self.view.tool, grip) {
                _ if hand => egui::CursorIcon::Grab,
                (Some(Kind::Text), _) => egui::CursorIcon::Text,
                (Some(_), _) => egui::CursorIcon::Crosshair,
                (None, Some((c, f))) if (c.x < f.x) == (c.y < f.y) => egui::CursorIcon::ResizeNwSe,
                (None, Some(_)) => egui::CursorIcon::ResizeNeSw,
                _ => egui::CursorIcon::Default,
            });
        }
    }

    /// Around what is selected, where its corners can be dragged.
    fn grips(&self, p: &egui::Painter) -> Option<Rect> {
        Some(self.around(p, self.view.selected.iter())).filter(|r| self.view.tool.is_none() && r.is_finite() && r.size().max_elem() > 0.0)
    }

    fn keys(&mut self, ui: &egui::Ui) {
        use egui::{Key, Modifiers};
        let hit = |m: Modifiers, k: Key| ui.input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
            self.step(false);
        } else if hit(Modifiers::COMMAND, Key::Z) {
            self.step(true);
        }
        if hit(Modifiers::COMMAND, Key::A) {
            self.view.tool = None;
            self.view.selected = self.order.iter().cloned().collect();
        }
        if hit(Modifiers::COMMAND, Key::D) {
            self.copy_selected();
        }
        if hit(Modifiers::NONE, Key::Delete) || hit(Modifiers::NONE, Key::Backspace) {
            self.remove_selected();
        }
        if hit(Modifiers::NONE, Key::Escape) {
            self.view.tool = None;
            self.view.selected.clear();
        }
        if hit(Modifiers::NONE, Key::F) {
            self.view.fit = true;
        }
        for (tool, _, _, key) in TOOLS {
            if hit(Modifiers::NONE, key) {
                self.view.tool = tool;
            }
        }
    }

    fn picture(&mut self, ui: &egui::Ui, file: &str, at: Rect) {
        let p = ui.painter();
        let small = |text: &str| {
            p.rect(at, 0.0, pal().panel, Stroke::new(1.0, pal().border), egui::StrokeKind::Inside);
            if at.width() > 120.0 {
                let g = p.layout(text.into(), FontId::proportional(13.0), pal().muted, at.width() - 16.0);
                p.galley(at.center() - g.size() / 2.0, g, pal().muted);
            }
        };
        if !self.has(file) {
            return small("This picture hasn't arrived from your other device yet. It shows here as soon as it does.");
        }
        let path = self.dir.join(file);
        let want = ((at.size().max_elem() * ui.ctx().pixels_per_point()) as u32).clamp(SMALL, LARGE).next_power_of_two();
        let get = |max: u32| pictures::get(ui.ctx(), pictures::Source::Board(path.clone()), max, false);
        let ready = |max: u32| pictures::ready(&pictures::Source::Board(path.clone()), max);
        let first = get(SMALL);
        // While the zoom changes, what is there will do.
        let still = self.view.zoomed.elapsed() > Duration::from_millis(150);
        if !still {
            ui.ctx().request_repaint_after(Duration::from_millis(160));
        }
        let steps = || (SMALL.ilog2()..=LARGE.ilog2()).map(|k| 1 << k);
        // One that came out smaller than asked for is already as sharp as it gets.
        let full = steps().any(|s| ready(s).is_some_and(|t| t.resolution().into_iter().max() < Some(s as usize)));
        if want > SMALL && still && !full {
            get(want);
        }
        let best = steps().filter(|s| *s >= want).chain(steps().rev().filter(|s| *s < want)).find_map(|s| Some((s, ready(s)?)));
        match (best, first) {
            (Some((step, t)), _) => {
                p.image(t.id(), at, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                if step > SMALL {
                    self.view.used.insert((path, step), (Instant::now(), t.resolution().iter().product::<usize>() * 4));
                }
            }
            (None, pictures::Pic::Failed) => small("This picture can't be read."),
            _ => _ = p.rect_filled(at, 0.0, pal().panel),
        }
    }

    /// Let go of the large pictures that were on show the longest time ago.
    fn tidy_memory(&mut self) {
        let mut all: Vec<_> = self.view.used.iter().map(|(k, v)| (v.0, v.1, k.clone())).collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.0));
        let mut sum = 0;
        for (shown, bytes, key) in all {
            sum += bytes;
            if sum > KEEP && shown.elapsed() > Duration::from_secs(1) {
                pictures::forget_board(|p, max| p == key.0 && max == key.1);
                self.view.used.remove(&key);
            }
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui, area: Rect) {
        if std::mem::take(&mut self.view.fit) {
            let all = self.around(ui.painter(), self.order.iter());
            (self.view.mid, self.view.zoom) = (Pos2::ZERO, 1.0);
            if all.is_finite() {
                let fit = (area.size() * 0.92 / all.size().max(Vec2::splat(1.0))).min_elem();
                (self.view.mid, self.view.zoom) = (all.center(), fit.clamp(0.01, 2.0));
            }
        }
        let m = self.view.map(area);
        let writing = self.view.typing.as_ref().and_then(|t| t.id.clone());
        for id in self.order.clone() {
            let Some(i) = self.items.get(&id).cloned() else { continue };
            let to = self.frame(&i).then(m);
            let at = to.rect(bounds(ui.painter(), &i)).expand(i.width * to.s * 2.0);
            if !at.intersects(area) || writing.as_ref() == Some(&id) {
                continue;
            }
            if i.kind == Kind::Image {
                self.picture(ui, &i.text, at);
            } else {
                paint(ui.painter(), &i, to);
            }
        }
        let p = ui.painter();
        match &self.view.drag {
            Some(Drag::Draw(i)) => paint(p, i, m),
            Some(Drag::Marquee { from, .. }) => {
                if let Some(now) = ui.input(|i| i.pointer.latest_pos()) {
                    p.rect(Rect::from_two_pos(m.to(*from), now), 0.0, accent().gamma_multiply(0.12), Stroke::new(1.0, accent()), egui::StrokeKind::Inside);
                }
            }
            _ => {}
        }
        if self.view.selected.len() > 1 {
            for id in &self.view.selected {
                p.rect_stroke(m.rect(self.around(p, [id].into_iter())), 0.0, Stroke::new(1.0, accent().gamma_multiply(0.6)), egui::StrokeKind::Outside);
            }
        }
        if let Some(b) = self.grips(p) {
            p.rect_stroke(m.rect(b), 0.0, Stroke::new(1.5, accent()), egui::StrokeKind::Outside);
            for (c, _) in corners(b) {
                p.rect(Rect::from_center_size(m.to(c), Vec2::splat(9.0)), 2.0, Color32::WHITE, Stroke::new(1.5, accent()), egui::StrokeKind::Middle);
            }
        }
        if self.order.is_empty() && self.view.typing.is_none() && self.view.drag.is_none() {
            let text = if self.importing() { "Adding pictures…" } else if cfg!(target_os = "android") { "Add pictures with the first button above" } else { "Drop pictures here, or paste one with Ctrl+V" };
            p.text(area.center(), egui::Align2::CENTER_CENTER, text, FontId::proportional(16.0), pal().faint);
        }
        self.text_box(ui, m);
    }

    fn text_box(&mut self, ui: &mut egui::Ui, m: Map) {
        let Some(t) = &mut self.view.typing else { return };
        let size = (t.item.width * m.s).clamp(8.0, 200.0);
        let need = letters(ui.painter(), &t.item, size).size() + Vec2::new(size, 0.0);
        let edit = egui::TextEdit::multiline(&mut t.item.text).id(egui::Id::unique("board-text")).font(FontId::proportional(size)).text_color(t.item.color).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_rows(1).desired_width(f32::INFINITY);
        let at = Rect::from_min_size(m.to(t.item.pts[0]), need.max(Vec2::new(size * 4.0, size * 1.3)));
        ui.painter().rect_stroke(at.expand(4.0), 3.0, Stroke::new(1.0, accent()), egui::StrokeKind::Outside);
        let r = ui.put(at, edit);
        if std::mem::take(&mut t.fresh) {
            r.request_focus();
        } else if r.lost_focus() {
            self.finish_typing();
        }
    }

    /// The row of buttons. Returns true when pictures are to be picked.
    fn buttons(&mut self, ui: &mut egui::Ui) -> bool {
        let p = pal();
        let mut add = false;
        let line = |ui: &mut egui::Ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(11.0, 22.0), egui::Sense::hover());
            ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, p.border));
        };
        let button = |ui: &mut egui::Ui, icon: &str, label: &str, on: bool| icons::button(ui, icon, label, 28.0, if on { accent() } else { p.text }, p.hover, on).clicked();
        ui.spacing_mut().item_spacing.x = 2.0;
        if cfg!(any(windows, target_os = "android")) {
            add = button(ui, "image-plus", "Add pictures (or drop them on the board, or paste one)", false);
            line(ui);
        }
        for (tool, icon, label, _) in TOOLS {
            if button(ui, icon, label, self.view.tool == tool) {
                self.finish_typing();
                self.view.tool = tool;
            }
        }
        line(ui);
        let mut look: Option<(Option<Color32>, Option<f32>)> = None;
        for (name, c) in COLORS {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::click());
            let edge = if self.view.color == c { Stroke::new(2.0, accent()) } else { Stroke::new(1.0, p.border) };
            ui.painter().circle(r.center(), 8.0, c, edge);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            if resp.on_hover_text(name).clicked() {
                self.view.color = c;
                look = Some((Some(c), None));
            }
        }
        line(ui);
        for (name, w) in WIDTHS {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(24.0, 28.0), egui::Sense::click());
            if self.view.width == w || resp.hovered() {
                ui.painter().rect_filled(r, 4.0, p.hover);
            }
            ui.painter().hline(r.shrink(5.0).x_range(), r.center().y, Stroke::new(w.min(8.0), if self.view.width == w { accent() } else { p.text }));
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            if resp.on_hover_text(name).clicked() {
                self.view.width = w;
                look = Some((None, Some(w)));
            }
        }
        // They also change the marks that are selected, and the text being written.
        if let Some((color, width)) = look {
            if let Some(t) = &mut self.view.typing {
                t.item.color = color.unwrap_or(t.item.color);
                ui.memory_mut(|m| m.request_focus(egui::Id::unique("board-text")));
            }
            let marks: Vec<String> = self.view.selected.iter().filter(|id| self.items.get(*id).is_some_and(|i| i.kind != Kind::Image)).cloned().collect();
            let edits = marks.into_iter().map(|id| {
                let i = self.items[&id].clone();
                let width = width.map_or(i.width, |_| self.new_mark(i.kind, Vec::new()).width / self.frame(&i).s);
                (id, Some(Item { color: color.unwrap_or(i.color), width, ..i }))
            }).collect();
            self.change(edits);
        }
        line(ui);
        for (back, icon, label) in [(true, "undo-2", "Undo (Ctrl+Z)"), (false, "redo-2", "Redo (Ctrl+Y)")] {
            if ui.add_enabled_ui(self.can_step(back), |ui| button(ui, icon, label, false)).inner {
                self.step(back);
            }
        }
        line(ui);
        if button(ui, "layout-grid", "Tidy up: put the selected pictures, or all, in even rows", false) {
            self.tidy();
        }
        if button(ui, "maximize", "Show everything (F)", false) {
            self.view.fit = true;
        }
        if !self.view.selected.is_empty() {
            line(ui);
            if button(ui, "bring-to-front", "Bring to front", false) {
                self.restack(true);
            }
            if button(ui, "send-to-back", "Send to back", false) {
                self.restack(false);
            }
            if button(ui, "copy", "Duplicate (Ctrl+D)", false) {
                self.copy_selected();
            }
            if button(ui, "trash-2", "Delete (Del)", false) {
                self.remove_selected();
            }
        }
        add
    }
}

/// Each corner and the one across from it.
fn corners(r: Rect) -> [(Pos2, Pos2); 4] {
    let c = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    [(c[0], c[2]), (c[1], c[3]), (c[2], c[0]), (c[3], c[1])]
}

impl App {
    pub fn board_body(&mut self, ui: &mut egui::Ui, name: String) {
        let mut s = self.board(&name);
        let ctx = ui.ctx().clone();
        // What syncs in while the board is open shows by itself.
        if s.view.looked.elapsed() > LOOK && s.view.drag.is_none() {
            s.view.looked = Instant::now();
            if let Some(said) = s.merge() {
                self.status = said;
            }
            s.look_again(&self.other_boards(&name));
            s.tidy_memory();
        }
        ctx.request_repaint_after(LOOK);
        s.view.selected.retain(|id| s.items.contains_key(id));
        let mut add = false;
        egui::Panel::top("board-tools").exact_size(40.0).frame(egui::Frame::new().fill(pal().panel).inner_margin(egui::Margin::symmetric(10, 0))).show(ui, |ui| {
            egui::ScrollArea::horizontal().show(ui, |ui| ui.horizontal_centered(|ui| add = s.buttons(ui)));
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal().bg)).show(ui, |ui| {
            let r = ui.allocate_response(ui.available_size(), egui::Sense::click_and_drag());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Board"));
            ui.set_clip_rect(r.rect);
            let free = self.ask.is_none() && self.confirm_delete.is_none() && self.settings.is_none() && self.palette.is_none() && self.board.is_none() && self.picker.is_none();
            if free && s.view.typing.is_none() && s.view.drag.is_none() && ui.memory(|m| m.focused().is_none()) {
                s.keys(ui);
                let pasted: Vec<Source> = ui.input(|i| i.events.iter().filter_map(|e| if let egui::Event::PasteImage(p) = e { Some(Source::Pixels(p.clone())) } else { None }).collect());
                if !pasted.is_empty() {
                    let at = r.hover_pos().map_or(s.view.mid, |p| s.view.map(r.rect).back(p));
                    s.import(&ctx, at, move || pasted);
                }
            }
            if free {
                let dropped: Vec<Source> = ui.input(|i| i.raw.dropped_files.iter().map(|f| Source::File(f.path().to_path_buf())).collect());
                if !dropped.is_empty() {
                    s.import(&ctx, s.view.mid, move || dropped);
                }
            }
            s.pointer(ui, &r);
            s.draw(ui, r.rect);
            if ui.input(|i| !i.raw.hovered_files.is_empty()) {
                ui.painter().rect_stroke(r.rect.shrink(3.0), 4.0, Stroke::new(3.0, accent()), egui::StrokeKind::Inside);
            }
        });
        #[cfg(windows)]
        if add {
            let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }.0 as isize;
            s.import(&ctx, s.view.mid, move || boards::pick(owner).into_iter().map(Source::File).collect());
        }
        #[cfg(target_os = "android")]
        if add {
            s.import(&ctx, s.view.mid, || android::pick().into_iter().map(Source::File).collect());
        }
        let _ = add;
        self.boards.insert(name, s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A backup has the text still being typed on a board, and the delete command works on boards.
    #[test]
    fn backup_and_delete_know_boards() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        app.new_board();
        let name = app.board_name().unwrap();
        let mut s = app.board(&name);
        let i = Item { text: "just typed".into(), ..s.new_mark(Kind::Text, vec![Pos2::ZERO]) };
        s.type_at(None, i);
        app.boards.insert(name.clone(), s);
        app.backup_vault(&ctx);
        let said = app.backup.take().unwrap().recv().unwrap();
        let copy = PathBuf::from(said.strip_prefix("Backed up to ").unwrap()).join(&name);
        let has = std::fs::read_dir(copy).unwrap().flatten().any(|f| std::fs::read_to_string(f.path()).is_ok_and(|t| t.contains("just typed")));
        assert!(has, "{said}");
        app.set.delete_forever = false;
        app.run(&ctx, "app:delete");
        if app.set.is(F::Confirm) {
            assert_eq!(app.confirm_delete.take().as_ref(), Some(&name));
            app.trash_note(&name);
        }
        assert!(!app.vault.root.join(&name).exists() && app.status == "Moved to .trash", "{}", app.status);
    }

    /// The whole way through the window: the explorer's button, pictures, marks that belong to them, and what the menu does.
    #[test]
    fn a_board_from_start_to_end() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 900.0));
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| app.draw(ui));
            out.textures_delta.clear();
        };
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let drag = |app: &mut App, path: &[Pos2]| {
            frame(app, vec![egui::Event::PointerMoved(path[0])]);
            frame(app, vec![button(path[0], true)]);
            for p in &path[1..] {
                frame(app, vec![egui::Event::PointerMoved(*p)]);
            }
            frame(app, vec![button(path[path.len() - 1], false)]);
            frame(app, vec![]);
        };
        let key = |app: &mut App, key, modifiers| {
            frame(app, vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
            frame(app, vec![]);
        };
        frame(&mut app, vec![]);
        app.set_loc(Loc::Folder("Projects".into()));
        app.run(&ctx, "app:new-board");
        let name = app.board_name().unwrap();
        assert_eq!(name, "Projects/Untitled.board");
        frame(&mut app, vec![]);
        // Two pictures pasted at once lie side by side, selected.
        let pic = |c| Source::Pixels(Arc::new(egui::ColorImage::filled([300, 200], c)));
        let list = vec![pic(Color32::RED), pic(Color32::BLUE)];
        app.boards.get_mut(&name).unwrap().import(&ctx, Pos2::ZERO, move || list);
        app.tend_boards(true);
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        let area = Rect::from_min_max(Pos2::new(app.ribbon_left, 78.0 + 40.0), screen.max);
        let s = |app: &App| -> (Map, Vec<(String, Item)>) {
            let s = &app.boards[&name];
            (s.view.map(area), s.order.iter().map(|id| (id.clone(), s.items[id].clone())).collect())
        };
        let (m, items) = s(&app);
        assert_eq!(items.len(), 2);
        assert!(items[0].1.pts[1].x < items[1].1.pts[0].x);
        // A circle drawn on the first belongs to it.
        let on = m.rect(Rect::from_points(&items[0].1.pts)).center();
        key(&mut app, egui::Key::C, egui::Modifiers::NONE);
        drag(&mut app, &[on, on + Vec2::splat(20.0), on + Vec2::splat(60.0)]);
        let (_, now) = s(&app);
        assert_eq!((now.len(), now[1].1.kind, &now[1].1.on), (3, Kind::Circle, &items[0].0));
        let at = |app: &App| {
            let b = &app.boards[&name];
            let i = b.items.values().find(|i| i.kind == Kind::Circle).unwrap();
            b.on_board(i).pts[0]
        };
        let before = at(&app);
        // Moving the picture takes the circle along, and only the picture is written.
        key(&mut app, egui::Key::Escape, egui::Modifiers::NONE);
        let grab = on - Vec2::new(40.0, 40.0);
        drag(&mut app, &[grab, grab + Vec2::new(0.0, 30.0), grab + Vec2::new(0.0, 100.0)]);
        let (_, moved) = s(&app);
        assert!((at(&app).y - before.y - 100.0 / m.s).abs() < 1.0, "{before:?} {:?}", at(&app));
        assert_eq!(moved.iter().find(|i| i.1.kind == Kind::Circle).unwrap().1, now[1].1);
        // Dragging a corner keeps the shape.
        let b = Rect::from_points(&moved[0].1.pts);
        drag(&mut app, &[m.to(b.max), m.to(b.max) + Vec2::splat(30.0), m.to(b.max) + Vec2::splat(80.0)]);
        let r = Rect::from_points(&s(&app).1[0].1.pts);
        assert!(r.width() > b.width() * 1.1 && (r.aspect_ratio() - b.aspect_ratio()).abs() < 0.01 && r.min.distance(b.min) < 0.01);
        // A click selects; Delete takes the picture and its marks away; undo brings both back.
        key(&mut app, egui::Key::Delete, egui::Modifiers::NONE);
        assert_eq!(s(&app).1.len(), 1);
        key(&mut app, egui::Key::Z, egui::Modifiers::COMMAND);
        assert_eq!(s(&app).1.len(), 3);
        // Text: click, type, click elsewhere. The letters aren't taken for the tools' keys.
        key(&mut app, egui::Key::T, egui::Modifiers::NONE);
        let free = area.left_bottom() + Vec2::new(15.0, -60.0);
        drag(&mut app, &[free]);
        frame(&mut app, vec![egui::Event::Text("pat".into())]);
        key(&mut app, egui::Key::P, egui::Modifiers::NONE);
        drag(&mut app, &[free + Vec2::new(0.0, -150.0)]);
        let b = &app.boards[&name];
        let text = b.items.values().find(|i| i.kind == Kind::Text);
        assert!(text.is_some_and(|i| i.text == "pat" && i.on.is_empty()) && b.view.tool.is_none(), "{text:?} {:?} {:?}", b.view.tool, b.view.typing.as_ref().map(|t| &t.item));
        // The wheel zooms where the mouse is.
        let z = b.view.zoom;
        frame(&mut app, vec![egui::Event::PointerMoved(on)]);
        for _ in 0..30 {
            frame(&mut app, vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: Vec2::new(0.0, 1.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: egui::Modifiers::NONE }]);
        }
        assert!(app.boards[&name].view.zoom > z * 1.5);
        // A picture pasted with Ctrl+V.
        let count = s(&app).1.len();
        frame(&mut app, vec![egui::Event::PasteImage(Arc::new(egui::ColorImage::filled([9, 9], Color32::GREEN)))]);
        app.tend_boards(true);
        assert_eq!(s(&app).1.len(), count + 1);
        // Everything is on disk, and a board can be renamed, moved and deleted like a note.
        app.flush();
        assert!(!app.boards[&name].dirty);
        let count = app.boards[&name].items.len();
        app.relocate(&name, "Projects/Trip.board", true);
        assert_eq!(app.board_name().as_deref(), Some("Projects/Trip.board"));
        app.relocate("Projects/Trip.board", "Trip.board", true);
        app.boards.clear();
        app.rescan();
        frame(&mut app, vec![]);
        assert_eq!(app.boards["Trip.board"].items.len(), count);
        assert!(app.vault.files.iter().all(|f| !f.contains(".board")) && app.entries("").iter().any(|e| e.title == "Trip" && e.board.is_some()));
        app.relocate("Projects", "Projects.board", true);
        assert!(app.vault.folders.iter().any(|f| f == "Projects"), "a folder can't turn into a board");
        app.trash_note("Trip.board");
        assert!(app.board_name().is_none() && app.vault.root.join(".trash/Trip.board").is_dir() && !app.vault.root.join("Trip.board").exists());
        let _ = std::fs::remove_dir_all(shot_dir());
    }

    #[test]
    fn rows_are_even_and_dont_overlap() {
        let sizes: Vec<Vec2> = (0..23).map(|k| Vec2::new(100.0 + 37.0 * (k % 5) as f32, 80.0 + 50.0 * (k % 3) as f32)).collect();
        let all = rows(&sizes, 100.0);
        for (k, a) in all.iter().enumerate() {
            assert!((a.height() - 100.0).abs() < 0.01 && (a.aspect_ratio() - sizes[k].x / sizes[k].y).abs() < 0.01);
            assert!(all[..k].iter().all(|b| !a.shrink(0.1).intersects(*b)));
        }
    }
}

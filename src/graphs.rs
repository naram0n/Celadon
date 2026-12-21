//! Code-block plugins drawn in notes: the person's "Obsidian Graphs" plugin (graph-pie, graph-scale, graph-grid,
//! graph-venn, graph-nested, graph-radar, radar-chart, sankey, sankeymatic, warframe-build), Color Palette
//! (`palette`) and Thumbnails (`vid`). Layout numbers come from the plugin's own code; see MECHANICS.md.

use crate::{icons, pal, Pal, ACCENT};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, Vec2};

/// Graph area in the plugin's mockup units.
const W: f32 = 1702.8;
const H: f32 = 1290.0;
const PIE_COLORS: [&str; 12] = ["#9fc5d5", "#d39399", "#ccd88a", "#9eda86", "#b8a6d9", "#e8b88e", "#8fd3c4", "#e3a6c9", "#a8b6e0", "#d9c68f", "#c4c4c4", "#f0a3a3"];
const RADAR_COLORS: [&str; 7] = ["#4e79a7", "#e15759", "#59a14f", "#f28e2b", "#b07aa1", "#edc948", "#76b7b2"];

pub const LANGS: [&str; 12] = ["graph-pie", "graph-scale", "graph-grid", "graph-venn", "graph-nested", "graph-radar", "radar-chart", "sankey", "sankeymatic", "warframe-build", "palette", "vid"];

/// Draw a plugin code block; false when `lang` isn't one of ours.
pub fn block(ui: &mut egui::Ui, lang: &str, src: &str) -> bool {
    if !LANGS.contains(&lang) {
        return false;
    }
    let p = pal();
    match lang {
        "sankey" | "sankeymatic" => frame(ui, &p, |ui| crate::sankey::draw(ui, &p, src)),
        "warframe-build" => frame(ui, &p, |ui| warframe(ui, &p, &parse_yaml(src))),
        "palette" => palette(ui, &p, src),
        "vid" => video(ui, &p, src),
        _ => {
            let kind = lang.trim_start_matches("graph-").replace("-chart", "");
            let y = parse_yaml(src);
            frame(ui, &p, |ui| {
                titles(ui, &p, &y);
                let w = ui.available_width();
                let k = w / W;
                match kind.as_str() {
                    "pie" => pie(ui, &p, &y, k),
                    "scale" => scale(ui, &p, &y, k),
                    "grid" => grid(ui, &p, &y, k),
                    "venn" => venn(ui, &p, &y, k),
                    "nested" => nested(ui, &p, &y, k),
                    _ => radar(ui, &p, &y, k),
                }
            });
        }
    }
    true
}

fn frame(ui: &mut egui::Ui, p: &Pal, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    let pad = (ui.available_width() * 0.0375) as i8;
    egui::Frame::new().fill(p.bg).stroke(Stroke::new(1.0, p.border)).inner_margin(pad.max(8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
    ui.add_space(6.0);
}

fn titles(ui: &mut egui::Ui, p: &Pal, y: &Y) {
    let w = ui.available_width();
    if let Some(t) = y.str("title") {
        ui.label(egui::RichText::new(t).font(crate::bold((w * 0.0394).max(16.0))).color(p.text));
    }
    if let Some(t) = y.str("subtitle") {
        ui.label(egui::RichText::new(t).font(crate::bold((w * 0.0131).max(11.0))).color(p.faint));
    }
}

// ---------------------------------------------------------------- YAML (the small subset the blocks use)

#[derive(Debug, Clone, PartialEq)]
pub enum Y {
    S(String),
    L(Vec<Y>),
    M(Vec<(String, Y)>),
}

impl Y {
    pub fn get(&self, key: &str) -> Option<&Y> {
        match self {
            Y::M(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Y::S(s)) if !s.trim().is_empty() => Some(s.trim()),
            _ => None,
        }
    }
    pub fn text(&self) -> Option<&str> {
        match self {
            Y::S(s) if !s.trim().is_empty() => Some(s.trim()),
            _ => None,
        }
    }
    pub fn num(&self, key: &str) -> Option<f32> {
        self.str(key).and_then(|s| s.replace(',', ".").parse().ok())
    }
    pub fn list(&self, key: &str) -> Vec<Y> {
        match self.get(key) {
            Some(Y::L(l)) => l.clone(),
            Some(Y::S(s)) if !s.trim().is_empty() => vec![Y::S(s.clone())],
            _ => Vec::new(),
        }
    }
    /// Name of a list item: a plain string, or its `name` / `label`.
    pub fn name(&self) -> Option<&str> {
        self.text().or_else(|| self.str("name")).or_else(|| self.str("label"))
    }
    pub fn label(&self) -> Option<&str> {
        self.text().or_else(|| self.str("label")).or_else(|| self.str("name"))
    }
}

pub fn parse_yaml(src: &str) -> Y {
    let mut lines: Vec<(usize, String)> = src
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| (l.len() - l.trim_start().len(), l.trim().to_string()))
        .collect();
    let mut i = 0;
    let ind = lines.first().map(|l| l.0).unwrap_or(0);
    block_at(&mut lines, &mut i, ind)
}

fn block_at(lines: &mut Vec<(usize, String)>, i: &mut usize, ind: usize) -> Y {
    if *i < lines.len() && lines[*i].1.starts_with('-') {
        let mut out = Vec::new();
        while *i < lines.len() && lines[*i].0 == ind && lines[*i].1.starts_with('-') {
            let rest = lines[*i].1[1..].trim().to_string();
            if rest.is_empty() {
                *i += 1;
                if *i < lines.len() && lines[*i].0 > ind {
                    let child = lines[*i].0;
                    out.push(block_at(lines, i, child));
                } else {
                    out.push(Y::S(String::new()));
                }
            } else if key_value(&rest).is_some() {
                // "- key: v" starts a map whose keys sit two columns further in.
                lines[*i] = (ind + 2, rest);
                out.push(block_at(lines, i, ind + 2));
            } else {
                out.push(scalar(&rest));
                *i += 1;
            }
        }
        return Y::L(out);
    }
    let mut map = Vec::new();
    while *i < lines.len() && lines[*i].0 == ind && !lines[*i].1.starts_with('-') {
        let line = lines[*i].1.clone();
        *i += 1;
        let Some((k, v)) = key_value(&line) else { continue };
        let val = if v == "|" || v == ">" {
            let mut text = Vec::new();
            while *i < lines.len() && lines[*i].0 > ind {
                text.push(lines[*i].1.clone());
                *i += 1;
            }
            Y::S(text.join(if v == "|" { "\n" } else { " " }))
        } else if !v.is_empty() {
            scalar(v)
        } else if *i < lines.len() && (lines[*i].0 > ind || (lines[*i].0 == ind && lines[*i].1.starts_with('-'))) {
            let child = lines[*i].0;
            block_at(lines, i, child)
        } else {
            Y::S(String::new())
        };
        map.push((k.to_string(), val));
    }
    Y::M(map)
}

fn key_value(line: &str) -> Option<(&str, &str)> {
    if line.starts_with('"') || line.starts_with('[') {
        return None;
    }
    // Keys in these blocks are single words; "Amber: +50%" in a list stays text.
    let (k, v) = match line.strip_suffix(':') {
        Some(k) => (k, ""),
        None => line.split_once(": ")?,
    };
    (!k.trim().contains(' ')).then_some((k.trim(), v.trim()))
}

fn scalar(v: &str) -> Y {
    let v = v.trim();
    if let Some(inner) = v.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        return Y::L(inner.split(',').filter(|s| !s.trim().is_empty()).map(scalar).collect());
    }
    if let Some(inner) = v.strip_prefix('{').and_then(|r| r.strip_suffix('}')) {
        return Y::M(inner.split(',').filter_map(|kv| kv.split_once(':')).map(|(k, v)| (unquote(k), scalar(v))).collect());
    }
    Y::S(unquote(v))
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return v[1..v.len() - 1].replace("\\\"", "\"");
        }
    }
    v.to_string()
}

// ---------------------------------------------------------------- colors and drawing helpers

pub fn color(s: &str) -> Option<Color32> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        let h: String = if h.len() == 3 || h.len() == 4 { h.chars().take(3).flat_map(|c| [c, c]).collect() } else { h.chars().take(6).collect() };
        let v = u32::from_str_radix(&h, 16).ok()?;
        return (h.len() == 6).then(|| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
    }
    Some(match s.to_lowercase().as_str() {
        "red" => Color32::from_rgb(225, 87, 89),
        "blue" => Color32::from_rgb(78, 121, 167),
        "green" => Color32::from_rgb(89, 161, 79),
        "orange" => Color32::from_rgb(242, 142, 43),
        "purple" => Color32::from_rgb(176, 122, 161),
        "yellow" => Color32::from_rgb(237, 201, 72),
        "cyan" => Color32::from_rgb(118, 183, 178),
        "pink" => Color32::from_rgb(255, 157, 167),
        "gray" | "grey" => Color32::GRAY,
        "black" => Color32::BLACK,
        "white" => Color32::WHITE,
        _ => return None,
    })
}

fn item_color(y: &Y) -> Option<Color32> {
    y.str("color").and_then(color)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Text that reads on top of `c` (the plugin's contrast rule: luminance above 0.36 gets dark text).
fn contrast(c: Color32) -> Color32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let lum = 0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b());
    if lum > 0.36 { Color32::from_rgb(0x1b, 0x1b, 0x1b) } else { Color32::from_rgb(0xf4, 0xf4, 0xf4) }
}

/// Fill colors from the plugin's stylesheet: text color mixed into the background.
fn og_line(p: &Pal) -> Color32 {
    mix(p.bg, p.text, 0.25)
}
fn og_fill(p: &Pal) -> Color32 {
    mix(p.bg, p.text, 0.10)
}
fn og_fill2(p: &Pal) -> Color32 {
    mix(p.bg, p.text, 0.025)
}

fn fan(center: Pos2, pts: &[Pos2], c: Color32) -> Shape {
    let mut m = egui::Mesh::default();
    m.colored_vertex(center, c);
    for q in pts {
        m.colored_vertex(*q, c);
    }
    for k in 1..pts.len() as u32 {
        m.add_triangle(0, k, k + 1);
    }
    Shape::mesh(m)
}

/// Text anchored at `at`; `ax`/`ay` 0 = left/top, 0.5 = centre, 1 = right/bottom of the text.
pub fn text(p: &egui::Painter, at: Pos2, s: &str, size: f32, c: Color32, ax: f32, ay: f32, max_w: f32) -> Rect {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), FontId::proportional(size), c, max_w.max(20.0));
    job.halign = if ax < 0.25 { egui::Align::LEFT } else if ax > 0.75 { egui::Align::RIGHT } else { egui::Align::Center };
    let g = p.layout_job(job);
    let pos = Pos2::new(at.x, at.y - g.size().y * ay);
    let r = g.rect.translate(pos.to_vec2());
    p.galley(pos, g, c);
    r
}

fn canvas(ui: &mut egui::Ui, k: f32, top: f32, bottom: f32) -> (egui::Painter, impl Fn(f32, f32) -> Pos2) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(W * k, (bottom - top) * k), egui::Sense::hover());
    let o = rect.min;
    (ui.painter_at(rect.expand(2.0)), move |x: f32, y: f32| Pos2::new(o.x + x * k, o.y + (y - top) * k))
}

fn label_size(k: f32) -> f32 {
    (48.0 * k).max(10.0)
}

pub fn empty(ui: &mut egui::Ui, p: &Pal, msg: &str) {
    ui.add_space(12.0);
    ui.vertical_centered(|ui| ui.label(egui::RichText::new(msg).color(p.faint)));
    ui.add_space(12.0);
}

// ---------------------------------------------------------------- pie (3D)

fn round_percents(vals: &[f32]) -> Vec<u32> {
    let total: f32 = vals.iter().sum();
    if total <= 0.0 {
        return vec![0; vals.len()];
    }
    let raw: Vec<f32> = vals.iter().map(|v| v / total * 100.0).collect();
    let mut out: Vec<u32> = raw.iter().map(|r| r.floor() as u32).collect();
    let mut rest = 100 - out.iter().sum::<u32>() as i32;
    let mut order: Vec<usize> = (0..vals.len()).filter(|&i| vals[i] > 0.0).collect();
    order.sort_by(|&a, &b| (raw[b] - raw[b].floor()).partial_cmp(&(raw[a] - raw[a].floor())).unwrap());
    for i in order {
        if rest <= 0 {
            break;
        }
        out[i] += 1;
        rest -= 1;
    }
    out
}

fn pie(ui: &mut egui::Ui, p: &Pal, y: &Y, k: f32) {
    let segs: Vec<Y> = y.list("segments").into_iter().take(12).collect();
    if segs.is_empty() {
        return empty(ui, p, "No segments.");
    }
    let vals: Vec<f32> = segs.iter().map(|s| s.num("value").unwrap_or(0.0).max(0.0)).collect();
    let total: f32 = vals.iter().sum();
    let pcts = round_percents(&vals);
    let col = |i: usize| item_color(&segs[i]).unwrap_or_else(|| color(PIE_COLORS[i % 12]).unwrap());
    let (cx, cy, rx, ry, depth) = (W / 2.0, 620.0, 399.0, 121.0, 158.8);
    let at = |a: f32, s: f32, dy: f32| {
        let r = a.to_radians();
        (cx + rx * s * r.cos(), cy + ry * s * r.sin() + dy)
    };
    // Slices start at 9 o'clock and run clockwise.
    let mut slices = Vec::new();
    let mut a = 180.0;
    for (i, v) in vals.iter().enumerate() {
        if *v > 0.0 && total > 0.0 {
            let a2 = a + v / total * 360.0;
            slices.push((i, a, a2));
            a = a2;
        }
    }
    struct Lab {
        i: usize,
        side: f32,
        upper: bool,
        a: (f32, f32),
        y: f32,
    }
    let mut labs: Vec<Lab> = slices
        .iter()
        .map(|&(i, a1, a2)| {
            let m = ((a1 + a2) / 2.0).to_radians();
            let upper = m.sin() < -1e-6;
            let side = if m.cos() < -1e-6 { -1.0 } else { 1.0 };
            let pa = if upper { at(m.to_degrees(), 1.0, 0.0) } else { at(m.to_degrees(), 0.7, 0.0) };
            let yy = if upper { pa.1 - 1.5 * ry * m.sin().abs() } else { pa.1 };
            Lab { i, side, upper, a: pa, y: yy }
        })
        .collect();
    for side in [-1.0, 1.0] {
        let mut idx: Vec<usize> = (0..labs.len()).filter(|&j| labs[j].side == side).collect();
        idx.sort_by(|&a, &b| labs[a].y.partial_cmp(&labs[b].y).unwrap());
        for w in 1..idx.len() {
            labs[idx[w]].y = labs[idx[w]].y.max(labs[idx[w - 1]].y + 104.0);
        }
    }
    let top = labs.iter().map(|l| l.y - 70.0).fold(0.0_f32, f32::min);
    let bottom = labs.iter().map(|l| l.y + 90.0).fold(H.max(cy + ry + depth + 40.0), f32::max);
    let (pa, pt) = canvas(ui, k, top, bottom);
    let ptv = |v: (f32, f32)| pt(v.0, v.1);
    let arc = |a1: f32, a2: f32, dy: f32| -> Vec<Pos2> {
        let n = (((a2 - a1) / 3.0).ceil() as usize).max(1);
        (0..=n).map(|s| ptv(at(a1 + (a2 - a1) * s as f32 / n as f32, 1.0, dy))).collect()
    };
    // Side walls (front half only), darker toward the edges like the plugin's shading band.
    for &(i, a1, a2) in &slices {
        let (s1, s2) = (a1.max(360.0), a2.min(540.0));
        if s2 <= s1 {
            continue;
        }
        let top_e = arc(s1, s2, 0.0);
        let bot_e = arc(s1, s2, depth);
        let mut m = egui::Mesh::default();
        for (j, (t, b)) in top_e.iter().zip(&bot_e).enumerate() {
            let ang = s1 + (s2 - s1) * j as f32 / (top_e.len() - 1).max(1) as f32;
            let edge = ((ang - 450.0) / 90.0).abs(); // 0 at the front, 1 at the sides
            let shade = mix(col(i), Color32::BLACK, 0.17 + 0.21 * edge);
            m.colored_vertex(*t, shade);
            m.colored_vertex(*b, shade);
            if j > 0 {
                let v = (j * 2) as u32;
                m.add_triangle(v - 2, v - 1, v);
                m.add_triangle(v - 1, v, v + 1);
            }
        }
        pa.add(Shape::mesh(m));
    }
    for &(i, a1, a2) in &slices {
        pa.add(fan(ptv((cx, cy)), &arc(a1, a2, 0.0), col(i)));
    }
    let fs = label_size(k);
    for l in &labs {
        let ex = l.a.0 + l.side * (l.a.1 - l.y).abs();
        let end_x = cx + l.side * (if l.upper { rx } else { rx + 50.0 }).max((ex - cx).abs() + 30.0);
        pa.add(Shape::line(vec![ptv(l.a), pt(ex, l.y), pt(end_x, l.y)], Stroke::new((3.0 * k).max(1.0), p.text)));
        let x = end_x + l.side * 12.0;
        let ax = if l.side < 0.0 { 1.0 } else { 0.0 };
        let mw = (if l.side < 0.0 { x - 10.0 } else { W - x - 10.0 }) * k;
        let anchor = pt(x, l.y);
        let mut yy = anchor.y - fs * 0.667;
        if let Some(n) = segs[l.i].name() {
            yy = text(&pa, Pos2::new(anchor.x, yy), n, fs, p.text, ax, 0.0, mw).bottom();
        }
        text(&pa, Pos2::new(anchor.x, yy), &format!("{}%", pcts[l.i]), fs * 0.833, p.text, ax, 0.0, mw);
    }
    if total <= 0.0 {
        text(&pa, pt(cx, cy), "All values are 0", fs, p.faint, 0.5, 0.5, 400.0);
    }
}

// ---------------------------------------------------------------- scale

fn scale(ui: &mut egui::Ui, p: &Pal, y: &Y, k: f32) {
    let lines: Vec<Y> = y.list("lines").into_iter().take(12).collect();
    if lines.is_empty() {
        return empty(ui, p, "No lines.");
    }
    let s = (y.num("steps").unwrap_or(8.0).round() as i32).clamp(2, 15);
    let sp = if s <= 8 { 111.0 } else { 777.0 / (s - 1) as f32 };
    let r = 27.55_f32.min(sp * 0.31);
    let span = (s - 1) as f32 * sp;
    let x0 = W / 2.0 - span / 2.0;
    let gap = 180.0;
    let blk = (lines.len() - 1) as f32 * gap;
    // Shorter than the plugin's full frame: only the band the lines use.
    let (top, bottom) = (577.0 - blk / 2.0 - 120.0, 577.0 + blk / 2.0 + 120.0);
    let (pa, pt) = canvas(ui, k, top, bottom);
    let y0 = 577.0 - blk / 2.0;
    let fs = label_size(k);
    for (li, ln) in lines.iter().enumerate() {
        let yy = y0 + li as f32 * gap;
        let c = item_color(ln).unwrap_or(p.text);
        let v = ln.num("value").map(|v| v.round() as i32).filter(|v| *v >= 1).map(|v| v.min(s));
        let st = Stroke::new((2.5 * k).max(1.0), c);
        for j in 0..s - 1 {
            pa.line_segment([pt(x0 + j as f32 * sp + r, yy), pt(x0 + (j + 1) as f32 * sp - r, yy)], st);
        }
        for j in 0..s {
            let ctr = pt(x0 + j as f32 * sp, yy);
            if v == Some(j + 1) {
                pa.circle_filled(ctr, r * k, c);
            } else {
                pa.circle_stroke(ctr, r * k, st);
            }
        }
        let lx = x0 - r - 66.0;
        let rx2 = x0 + span + r + 66.0;
        if let Some(t) = ln.str("left") {
            text(&pa, pt(lx, yy), t, fs, p.text, 1.0, 0.5, (lx - 10.0) * k);
        }
        if let Some(t) = ln.str("right") {
            text(&pa, pt(rx2, yy), t, fs, p.text, 0.0, 0.5, (W - rx2 - 10.0) * k);
        }
    }
}

// ---------------------------------------------------------------- grid

fn cell_icon(pa: &egui::Painter, r: Rect, name: &str, c: Color32) {
    let u = r.width() / 100.0;
    let q = |x: f32, y: f32| Pos2::new(r.min.x + x * u, r.min.y + y * u);
    let st = Stroke::new(13.0 * u, c);
    match name {
        "check" => {
            pa.add(Shape::line(vec![q(27.0, 47.8), q(42.8, 63.8), q(74.6, 31.6)], st));
        }
        "cross" => {
            pa.line_segment([q(30.8, 30.8), q(69.2, 69.2)], st);
            pa.line_segment([q(69.2, 30.8), q(30.8, 69.2)], st);
        }
        "dot" => {
            pa.circle_filled(q(50.0, 50.0), 13.0 * u, c);
        }
        _ => {
            pa.rect_filled(Rect::from_min_max(q(26.0, 43.5), q(74.0, 56.5)), 0.0, c);
        }
    }
}

fn icon_alias(s: &str) -> Option<&'static str> {
    Some(match s.trim().to_lowercase().as_str() {
        "check" | "tick" | "yes" | "✓" | "✔" => "check",
        "cross" | "x" | "no" | "✗" | "✕" => "cross",
        "dot" | "circle" => "dot",
        "dash" | "minus" | "-" => "dash",
        _ => return None,
    })
}

fn grid(ui: &mut egui::Ui, p: &Pal, y: &Y, k: f32) {
    let mut cols: Vec<String> = y.list("columns").iter().take(10).map(|c| c.name().unwrap_or("").to_string()).collect();
    let mut rows: Vec<String> = y.list("rows").iter().take(10).map(|c| c.name().unwrap_or("").to_string()).collect();
    let cells: Vec<Vec<Y>> = y.list("cells").into_iter().take(10).map(|r| if let Y::L(l) = r { l.into_iter().take(10).collect() } else { vec![r] }).collect();
    let n = cols.len().max(cells.iter().map(|r| r.len()).max().unwrap_or(0)).max(1);
    let m = rows.len().max(cells.len()).max(1);
    cols.resize(n, String::new());
    rows.resize(m, String::new());
    let s = 417.0_f32.min(1150.0 / n as f32).min(1050.0 / m as f32);
    let fs = label_size(k);
    let head = 64.0 + fs / k * 1.3;
    let (pa, pt) = canvas(ui, k, -head - 20.0, m as f32 * s + 40.0);
    let gx = (W - n as f32 * s) / 2.0;
    let line = og_line(p);
    for (j, c) in cols.iter().enumerate() {
        text(&pa, pt(gx + (j as f32 + 0.5) * s, -64.0), c, fs, p.text, 0.5, 1.0, s * k);
    }
    for (i, rname) in rows.iter().enumerate() {
        text(&pa, pt(gx - 86.0, (i as f32 + 0.5) * s), rname, fs, p.text, 1.0, 0.5, (gx - 96.0) * k);
        for j in 0..n {
            let r = Rect::from_min_max(pt(gx + j as f32 * s, i as f32 * s), pt(gx + (j + 1) as f32 * s, (i + 1) as f32 * s));
            let cell = cells.get(i).and_then(|r| r.get(j));
            let fill = cell.and_then(|c| c.str("fill")).and_then(color);
            if let Some(f) = fill {
                pa.rect_filled(r, 0.0, f);
            }
            let fg = cell.and_then(item_color).or(fill.map(contrast)).unwrap_or(p.text);
            let icon = cell.and_then(|c| c.str("icon")).and_then(icon_alias);
            if let Some(ic) = icon {
                cell_icon(&pa, r, ic, fg);
            } else if let Some(t) = cell.and_then(|c| c.text().or_else(|| c.str("text"))) {
                text(&pa, r.center(), t, (48.0_f32.min(s * 0.115) * k).max(9.0), fg, 0.5, 0.5, r.width() - 8.0);
            }
            pa.rect_stroke(r, 0.0, Stroke::new((2.0 * k).max(1.0), line), egui::StrokeKind::Middle);
        }
    }
    let outer = Rect::from_min_max(pt(gx, 0.0), pt(gx + n as f32 * s, m as f32 * s));
    pa.rect_stroke(outer, 12.0 * k, Stroke::new((4.0 * k).max(1.0), line), egui::StrokeKind::Middle);
}

// ---------------------------------------------------------------- Venn and nested circles

#[derive(Clone, Copy)]
struct Ell {
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    rot: f32,
}

impl Ell {
    fn circle(cx: f32, cy: f32, r: f32) -> Self {
        Self { cx, cy, rx: r, ry: r, rot: 0.0 }
    }
    fn local(&self, x: f32, y: f32) -> (f32, f32) {
        let (s, c) = self.rot.to_radians().sin_cos();
        let (dx, dy) = (x - self.cx, y - self.cy);
        (dx * c + dy * s, -dx * s + dy * c)
    }
    fn inside(&self, x: f32, y: f32) -> bool {
        let (lx, ly) = self.local(x, y);
        (lx / self.rx).powi(2) + (ly / self.ry).powi(2) < 1.0
    }
    /// Signed distance to the edge (negative inside); exact for circles, close for ellipses.
    fn dist(&self, x: f32, y: f32) -> f32 {
        let (lx, ly) = self.local(x, y);
        if self.rx == self.ry {
            return lx.hypot(ly) - self.rx;
        }
        let rho = (lx / self.rx).hypot(ly / self.ry);
        if rho < 1e-6 {
            return -self.rx.min(self.ry);
        }
        let grad = (lx / (self.rx * self.rx)).hypot(ly / (self.ry * self.ry)) / rho;
        (rho - 1.0) / grad
    }
    /// Where the horizontal line at `y` crosses the edge.
    fn span(&self, y: f32) -> Option<(f32, f32)> {
        let (s, c) = self.rot.to_radians().sin_cos();
        let dy = y - self.cy;
        let (a2, b2) = (self.rx * self.rx, self.ry * self.ry);
        let qa = c * c / a2 + s * s / b2;
        let qb = 2.0 * dy * c * s * (1.0 / a2 - 1.0 / b2);
        let qc = dy * dy * (s * s / a2 + c * c / b2) - 1.0;
        let d = qb * qb - 4.0 * qa * qc;
        (d > 0.0).then(|| {
            let r = d.sqrt();
            (self.cx + (-qb - r) / (2.0 * qa), self.cx + (-qb + r) / (2.0 * qa))
        })
    }
    fn outline(&self, pt: &impl Fn(f32, f32) -> Pos2) -> Vec<Pos2> {
        let (s, c) = self.rot.to_radians().sin_cos();
        (0..=96)
            .map(|i| {
                let t = i as f32 / 96.0 * std::f32::consts::TAU;
                let (lx, ly) = (self.rx * t.cos(), self.ry * t.sin());
                pt(self.cx + lx * c - ly * s, self.cy + lx * s + ly * c)
            })
            .collect()
    }
}

fn venn_shapes(n: usize) -> Vec<Ell> {
    let (cx, cy) = (W / 2.0, H / 2.0);
    match n {
        1 => vec![Ell::circle(cx, cy, 363.0)],
        2 => vec![Ell::circle(cx - 231.0, cy, 363.0), Ell::circle(cx + 231.0, cy, 363.0)],
        3 => {
            let (r, d) = (300.0, 360.0);
            let ht = d * 3f32.sqrt() / 2.0;
            let off = -ht / 6.0;
            vec![Ell::circle(cx - d / 2.0, cy - ht / 3.0 + off, r), Ell::circle(cx + d / 2.0, cy - ht / 3.0 + off, r), Ell::circle(cx, cy + 2.0 * ht / 3.0 + off, r)]
        }
        _ => {
            let raw = [(0.35, 0.6, 40.0), (0.45, 0.5, 40.0), (0.544, 0.5, -40.0), (0.644, 0.6, -40.0)].map(|(x, y, rot)| Ell { cx: x, cy: y, rx: 0.36, ry: 0.225, rot });
            let (x0, y0, x1, y1) = bbox(&raw);
            let s = (1180.0 / (x1 - x0)).min(1090.0 / (y1 - y0));
            let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            raw.iter().map(|e| Ell { cx: cx + (e.cx - mx) * s, cy: cy + (e.cy - my) * s, rx: e.rx * s, ry: e.ry * s, rot: e.rot }).collect()
        }
    }
}

fn bbox(sh: &[Ell]) -> (f32, f32, f32, f32) {
    let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for s in sh {
        let (sn, cs) = s.rot.to_radians().sin_cos();
        let hw = (s.rx * cs).hypot(s.ry * sn);
        let hh = (s.rx * sn).hypot(s.ry * cs);
        b = (b.0.min(s.cx - hw), b.1.min(s.cy - hh), b.2.max(s.cx + hw), b.3.max(s.cy + hh));
    }
    b
}

/// Fill every region of overlapping shapes with its own color, row by row (egui has no clip paths).
fn fill_regions(pa: &egui::Painter, pt: &impl Fn(f32, f32) -> Pos2, sh: &[Ell], region: impl Fn(u32) -> Option<Color32>) {
    let (_, y0, _, y1) = bbox(sh);
    let step = 2.0;
    let mut m = egui::Mesh::default();
    let mut y = y0;
    while y < y1 {
        let ym = y + step / 2.0;
        let mut xs: Vec<f32> = sh.iter().filter_map(|s| s.span(ym)).flat_map(|(a, b)| [a, b]).collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for w in xs.windows(2) {
            let xm = (w[0] + w[1]) / 2.0;
            let mask = sh.iter().enumerate().fold(0u32, |m, (i, s)| if s.inside(xm, ym) { m | 1 << i } else { m });
            if mask == 0 {
                continue;
            }
            if let Some(c) = region(mask) {
                m.add_colored_rect(Rect::from_min_max(pt(w[0], y), pt(w[1], y + step + 0.6)), c);
            }
        }
        y += step;
    }
    pa.add(Shape::mesh(m));
}

/// A label spot per region: the sampled point farthest from all edges, nearest the region's middle.
fn label_spots(sh: &[Ell]) -> Vec<(u32, f32, f32, f32)> {
    let (x0, y0, x1, y1) = bbox(sh);
    let step = ((x1 - x0).min(y1 - y0) / 140.0).max(3.0);
    let mut regions: std::collections::BTreeMap<u32, (Vec<(f32, f32, f32)>, f32, f32, f32)> = Default::default();
    let mut y = y0 + step / 2.0;
    while y < y1 {
        let mut x = x0 + step / 2.0;
        while x < x1 {
            let mut clr = f32::MAX;
            let mut mask = 0;
            for (i, s) in sh.iter().enumerate() {
                let d = s.dist(x, y);
                clr = clr.min(d.abs());
                if d < 0.0 {
                    mask |= 1 << i;
                }
            }
            if mask != 0 {
                let r = regions.entry(mask).or_default();
                r.0.push((x, y, clr));
                r.1 += x;
                r.2 += y;
                r.3 = r.3.max(clr);
            }
            x += step;
        }
        y += step;
    }
    regions
        .into_iter()
        .filter_map(|(mask, (pts, sx, sy, max))| {
            let (mx, my) = (sx / pts.len() as f32, sy / pts.len() as f32);
            pts.iter()
                .filter(|q| q.2 >= max * 0.985)
                .min_by(|a, b| ((a.0 - mx).powi(2) + 0.3 * (a.1 - my).powi(2)).partial_cmp(&((b.0 - mx).powi(2) + 0.3 * (b.1 - my).powi(2))).unwrap())
                .map(|q| (mask, q.0, q.1, q.2))
        })
        .collect()
}

fn venn(ui: &mut egui::Ui, p: &Pal, y: &Y, k: f32) {
    let circles: Vec<Y> = y.list("circles").into_iter().take(4).collect();
    let n = circles.len();
    if n == 0 {
        return empty(ui, p, "No circles.");
    }
    let overlaps: Vec<(u32, Option<String>, Option<Color32>)> = y
        .list("overlaps")
        .iter()
        .filter_map(|o| {
            let sets: Vec<u32> = match o.get("sets") {
                Some(Y::L(l)) => l.iter().filter_map(|v| v.text()?.parse::<u32>().ok()).filter(|v| (1..=n as u32).contains(v)).collect(),
                _ => return None,
            };
            let mask = sets.iter().fold(0u32, |m, s| m | 1 << (s - 1));
            (mask.count_ones() >= 2).then(|| (mask, o.label().map(String::from), item_color(o)))
        })
        .collect();
    let sh = venn_shapes(n);
    let (pa, pt) = canvas(ui, k, 0.0, H);
    let fill = og_fill(p);
    let region = |mask: u32| -> Color32 {
        let idx: Vec<usize> = (0..n).filter(|i| mask & 1 << i != 0).collect();
        if idx.len() == 1 {
            return item_color(&circles[idx[0]]).unwrap_or(fill);
        }
        if let Some(c) = overlaps.iter().find(|o| o.0 == mask).and_then(|o| o.2) {
            return c;
        }
        if idx.iter().all(|&i| item_color(&circles[i]).is_none()) {
            return p.bg;
        }
        let cs: Vec<Color32> = idx.iter().map(|&i| item_color(&circles[i]).unwrap_or(fill)).collect();
        let (r, g, b) = cs.iter().fold((0u32, 0u32, 0u32), |a, c| (a.0 + c.r() as u32, a.1 + c.g() as u32, a.2 + c.b() as u32));
        let l = cs.len() as u32;
        Color32::from_rgb((r / l) as u8, (g / l) as u8, (b / l) as u8)
    };
    fill_regions(&pa, &pt, &sh, |m| Some(region(m)));
    for s in &sh {
        pa.add(Shape::line(s.outline(&pt), Stroke::new((5.0 * k).max(1.0), og_line(p))));
    }
    let fs = label_size(k);
    for (mask, x, yy, clear) in label_spots(&sh) {
        let txt = if mask.count_ones() == 1 { circles[mask.trailing_zeros() as usize].label().map(String::from) } else { overlaps.iter().find(|o| o.0 == mask).and_then(|o| o.1.clone()) };
        if let Some(t) = txt {
            let bgc = region(mask);
            let fg = if bgc == p.bg || bgc == fill { p.text } else { contrast(bgc) };
            text(&pa, pt(x, yy), &t, fs, fg, 0.5, 0.5, (clear * 2.2).clamp(230.0, 600.0) * k);
        }
    }
}

fn nested(ui: &mut egui::Ui, p: &Pal, y: &Y, k: f32) {
    let circles: Vec<Y> = y.list("circles").into_iter().take(6).collect();
    let n = circles.len();
    if n == 0 {
        return empty(ui, p, "No circles.");
    }
    let rr = 361.0;
    let bottom = H / 2.0 + rr;
    let step = if n > 1 { 0.346_f32.min(0.75 / (n - 1) as f32) } else { 0.0 };
    let sh: Vec<Ell> = (0..n)
        .map(|i| {
            let r = rr * (1.0 - i as f32 * step);
            Ell::circle(W / 2.0, bottom - 4.0 * i as f32 - r, r)
        })
        .collect();
    let (pa, pt) = canvas(ui, k, 0.0, H);
    let fs = label_size(k);
    for (i, s) in sh.iter().enumerate() {
        let c = item_color(&circles[i]).unwrap_or(if i % 2 == 0 { og_fill(p) } else { og_fill2(p) });
        pa.add(fan(pt(s.cx, s.cy), &s.outline(&pt), c));
        pa.add(Shape::line(s.outline(&pt), Stroke::new((5.0 * k).max(1.0), og_line(p))));
    }
    for (i, s) in sh.iter().enumerate() {
        let Some(t) = circles[i].label() else { continue };
        let yy = match sh.get(i + 1) {
            Some(nx) => (s.cy - s.ry + (nx.cy - nx.ry)) / 2.0,
            None => s.cy,
        };
        let chord = 2.0 * (s.rx * s.rx - (yy - s.cy).powi(2)).max(0.0).sqrt();
        let fg = item_color(&circles[i]).map(contrast).unwrap_or(p.text);
        text(&pa, pt(s.cx, yy), t, fs, fg, 0.5, 0.5, (chord * 0.8).min(600.0) * k);
    }
}

// ---------------------------------------------------------------- radar

fn radar(ui: &mut egui::Ui, p: &Pal, y: &Y, k: f32) {
    let steps = (y.num("steps").unwrap_or(5.0).round() as i32).clamp(2, 10) as f32;
    let raw_axes = y.list("axes");
    let mut axes: Vec<String> = raw_axes.iter().take(12).map(|a| a.label().unwrap_or("").to_string()).collect();
    let shapes: Vec<(Option<String>, Option<Color32>, Vec<f32>)> = if !y.list("shapes").is_empty() {
        y.list("shapes").iter().take(8).map(|s| (s.name().map(String::from), item_color(s), s.list("values").iter().map(|v| v.text().and_then(|t| t.parse().ok()).unwrap_or(0.0)).collect())).collect()
    } else {
        // Older blocks keep the values in the axes.
        vec![(None, y.str("color").and_then(color), raw_axes.iter().map(|a| a.num("value").unwrap_or(0.0)).collect())]
    };
    while axes.len() < 3 {
        axes.push(format!("Var {}", axes.len() + 1));
    }
    let n = axes.len();
    let (cx, cy, r) = (W / 2.0, H / 2.0, 450.0);
    let (pa, pt) = canvas(ui, k, 0.0, H);
    let ang = |i: usize| -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / n as f32;
    let at = |i: usize, rad: f32| pt(cx + rad * ang(i).cos(), cy + rad * ang(i).sin());
    let line = og_line(p);
    for st in 1..=steps as i32 {
        let mut ring: Vec<Pos2> = (0..n).map(|i| at(i, st as f32 / steps * r)).collect();
        ring.push(ring[0]);
        pa.add(Shape::line(ring, Stroke::new(if st as f32 == steps { 4.0 } else { 2.5 } * k, line)));
    }
    for i in 0..n {
        pa.line_segment([pt(cx, cy), at(i, r)], Stroke::new((2.5 * k).max(1.0), line));
    }
    let fs = label_size(k);
    for st in 1..=steps as i32 {
        let q = at(0, st as f32 / steps * r);
        text(&pa, q + Vec2::new(20.0 * k, 0.0), &st.to_string(), fs * 0.6, p.faint, 0.0, 0.5, 80.0);
    }
    let shape_color = |k2: usize, c: Option<Color32>| c.unwrap_or_else(|| if k2 == 0 { p.text } else { color(RADAR_COLORS[(k2 - 1) % 7]).unwrap() });
    for (k2, (_, c, vals)) in shapes.iter().enumerate() {
        let c = shape_color(k2, *c);
        let pts: Vec<Pos2> = (0..n).map(|i| at(i, vals.get(i).copied().unwrap_or(0.0).clamp(0.0, steps).round() / steps * r)).collect();
        pa.add(fan(pt(cx, cy), &[pts.clone(), vec![pts[0]]].concat(), c.gamma_multiply(0.2)));
        pa.add(Shape::line([pts.clone(), vec![pts[0]]].concat(), Stroke::new((5.0 * k).max(1.0), c)));
        for (i, q) in pts.iter().enumerate() {
            if vals.get(i).copied().unwrap_or(0.0) > 0.0 {
                pa.circle_filled(*q, (14.0 * k).max(2.0), c);
            }
        }
    }
    for (i, l) in axes.iter().enumerate() {
        let (c, s) = (ang(i).cos(), ang(i).sin());
        let ax = if c.abs() < 0.2 { 0.5 } else if c > 0.0 { 0.0 } else { 1.0 };
        let ay = if s.abs() < 0.2 { 0.5 } else if s > 0.0 { 0.0 } else { 1.0 };
        text(&pa, at(i, r + 58.0), l, fs, p.text, ax, ay, 520.0 * k);
    }
    if shapes.len() > 1 {
        let mut x = pt(cx, 0.0).x - shapes.len() as f32 * 70.0 * k * 2.0 / 2.0;
        let yy = pt(0.0, H - 42.0).y;
        for (k2, (name, c, _)) in shapes.iter().enumerate() {
            let c = shape_color(k2, *c);
            pa.circle_filled(Pos2::new(x, yy), fs * 0.3, c);
            let rct = text(&pa, Pos2::new(x + fs * 0.5, yy), name.as_deref().unwrap_or(&format!("Shape {}", k2 + 1)), fs * 0.75, p.text, 0.0, 0.5, 300.0);
            x = rct.right() + fs;
        }
    }
}


// ---------------------------------------------------------------- Warframe build (text only: the plugin pulls pictures from the game's wiki)

fn warframe(ui: &mut egui::Ui, p: &Pal, y: &Y) {
    titles(ui, p, y);
    let slot = |ui: &mut egui::Ui, kind: &str, name: Option<&str>| {
        egui::Frame::new().fill(og_fill2(p)).stroke(Stroke::new(1.0, p.border)).corner_radius(4.0).inner_margin(8.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(kind).size(10.0).color(p.faint));
            ui.label(egui::RichText::new(name.unwrap_or("Empty")).size(13.0).color(if name.is_some() { p.text } else { p.faint }));
        });
    };
    let row = |ui: &mut egui::Ui, items: Vec<(String, Option<String>)>| {
        ui.columns(items.len().max(1), |cols| {
            for (c, (kind, name)) in cols.iter_mut().zip(items) {
                slot(c, &kind, name.as_deref());
            }
        });
    };
    ui.label(egui::RichText::new(y.str("warframe").unwrap_or("Warframe")).font(crate::bold(18.0)).color(p.text));
    ui.add_space(4.0);
    row(ui, vec![("Aura".into(), y.str("aura").map(String::from)), ("Exilus".into(), y.str("exilus").map(String::from))]);
    ui.add_space(4.0);
    let mods: Vec<Option<String>> = (0..8).map(|i| y.list("mods").get(i).and_then(|m| m.text()).map(String::from)).collect();
    for half in mods.chunks(4) {
        row(ui, half.iter().enumerate().map(|(_, m)| ("Mod".to_string(), m.clone())).collect());
        ui.add_space(4.0);
    }
    let arc: Vec<(String, Option<String>)> = (0..2).map(|i| ("Arcane".to_string(), y.list("arcanes").get(i).and_then(|m| m.text()).map(String::from))).collect();
    row(ui, arc);
    ui.add_space(4.0);
    let ab: Vec<(String, Option<String>)> = y.list("abilities").iter().take(4).enumerate().map(|(i, a)| (format!("Ability {}", i + 1), a.text().map(String::from))).collect();
    if !ab.is_empty() {
        row(ui, ab);
        ui.add_space(4.0);
    }
    for s in y.list("shards") {
        if let Some(t) = s.text() {
            let (kind, effect) = t.split_once(':').unwrap_or((t, ""));
            let tint = match kind.trim().trim_start_matches("Tauforged ").to_lowercase().as_str() {
                "crimson" => Color32::from_rgb(214, 70, 70),
                "amber" => Color32::from_rgb(230, 170, 60),
                "azure" => Color32::from_rgb(70, 140, 230),
                "violet" => Color32::from_rgb(160, 90, 220),
                "topaz" => Color32::from_rgb(230, 130, 50),
                "emerald" => Color32::from_rgb(70, 190, 110),
                _ => p.muted,
            };
            ui.horizontal_wrapped(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                ui.painter().add(Shape::convex_polygon(vec![r.center_top(), r.right_center(), r.center_bottom(), r.left_center()], tint, Stroke::NONE));
                ui.label(egui::RichText::new(kind.trim()).font(crate::bold(14.0)).color(p.text));
                ui.label(egui::RichText::new(effect.trim()).color(p.muted));
            });
        }
    }
    ui.label(egui::RichText::new("Mod and ability pictures come from the game's wiki in the original plugin; this build shows names only.").size(10.0).color(p.faint));
}

// ---------------------------------------------------------------- Color Palette and Thumbnails

pub fn palette_colors(src: &str) -> Vec<(String, Color32)> {
    src.split(|c: char| c == ',' || c == '\n' || c == ' ' || c == ';' || c == '-')
        .filter_map(|w| {
            let w = w.trim().trim_matches(|c| c == '"' || c == '\'');
            let hex = if w.starts_with('#') { w.to_string() } else if w.len() == 6 && w.chars().all(|c| c.is_ascii_hexdigit()) { format!("#{w}") } else { return None };
            color(&hex).map(|c| (hex.to_uppercase(), c))
        })
        .collect()
}

fn palette(ui: &mut egui::Ui, p: &Pal, src: &str) {
    let cols = palette_colors(src);
    if cols.is_empty() {
        return empty(ui, p, "No colors. List hex codes like #ff8800, #3366ff.");
    }
    ui.add_space(4.0);
    let w = ui.available_width() / cols.len() as f32;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 120.0), egui::Sense::click());
    let pa = ui.painter();
    let hover = resp.hover_pos();
    for (i, (hex, c)) in cols.iter().enumerate() {
        let r = Rect::from_min_size(rect.min + Vec2::new(i as f32 * w, 0.0), Vec2::new(w, rect.height()));
        let corner = if cols.len() == 1 { egui::CornerRadius::same(8) } else if i == 0 { egui::CornerRadius { nw: 8, sw: 8, ..Default::default() } } else if i + 1 == cols.len() { egui::CornerRadius { ne: 8, se: 8, ..Default::default() } } else { egui::CornerRadius::ZERO };
        pa.rect_filled(r, corner, *c);
        pa.text(r.center_bottom() - Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, hex, FontId::monospace(12.0), contrast(*c));
        if hover.is_some_and(|h| r.contains(h)) && resp.clicked() {
            ui.ctx().copy_text(hex.clone());
        }
    }
    resp.on_hover_text("Click a color to copy its code");
    ui.add_space(4.0);
}

fn video(ui: &mut egui::Ui, p: &Pal, src: &str) {
    let url = src.lines().map(str::trim).find(|l| l.starts_with("http")).unwrap_or("").to_string();
    ui.add_space(4.0);
    let w = ui.available_width().min(480.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, w * 9.0 / 16.0 + 28.0), egui::Sense::click());
    let pic = Rect::from_min_size(rect.min, Vec2::new(w, w * 9.0 / 16.0));
    let pa = ui.painter();
    pa.rect_filled(pic, 8.0, mix(p.panel, ACCENT, 0.25));
    pa.circle_filled(pic.center(), 30.0, Color32::from_black_alpha(150));
    icons::paint(pa, Rect::from_center_size(pic.center() + Vec2::new(3.0, 0.0), Vec2::splat(30.0)), "play", Color32::WHITE);
    pa.text(Pos2::new(rect.left() + 4.0, pic.bottom() + 14.0), Align2::LEFT_CENTER, if url.is_empty() { "No video link" } else { &url }, FontId::proportional(12.0), p.muted);
    if resp.on_hover_text("Open the video in your browser").clicked() && !url.is_empty() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(&url));
    }
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_reads_the_plugin_blocks() {
        let y = parse_yaml("title: awd\nsteps: 5\naxes:\n  - Var 1\n  - Var 2\nshapes:\n  - name: Test 1\n    color: \"#ff4000\"\n    values: [1, 3, 5]\n  - name: test 2\n    values: [5, 5]\n");
        assert_eq!(y.str("title"), Some("awd"));
        assert_eq!(y.num("steps"), Some(5.0));
        assert_eq!(y.list("axes").len(), 2);
        let s = y.list("shapes");
        assert_eq!(s[0].str("color"), Some("#ff4000"));
        assert_eq!(s[0].list("values").len(), 3);
        assert_eq!(s[1].name(), Some("test 2"));
        let g = parse_yaml("cells:\n  - [Edit Text, {icon: check}]\n  - [x, '']\n");
        assert_eq!(g.list("cells").len(), 2);
        let v = parse_yaml("overlaps:\n- sets: [1, 2]\n  label: Value C\n");
        assert_eq!(v.list("overlaps")[0].label(), Some("Value C"));
    }

    #[test]
    fn pie_percents_add_to_100() {
        assert_eq!(round_percents(&[1.0, 1.0, 1.0]).iter().sum::<u32>(), 100);
        assert_eq!(round_percents(&[0.0, 0.0]), vec![0, 0]);
    }

    #[test]
    fn venn_span_matches_inside() {
        for e in venn_shapes(4) {
            let (a, b) = e.span(e.cy).unwrap();
            assert!(e.inside((a + b) / 2.0, e.cy) && !e.inside(a - 1.0, e.cy) && !e.inside(b + 1.0, e.cy));
        }
        assert_eq!(palette_colors("#fff, 00ff00\n#123456").len(), 3);
    }
}

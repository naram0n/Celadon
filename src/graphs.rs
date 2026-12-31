//! The drawings of the person's "Obsidian Graphs" plugin (pie, scale, grid, Venn, nested circles, radar), Color Palette
//! (`palette`) and Thumbnails (`vid`). `blocks` draws the frame around the graphs and their editors. Layout numbers come from the plugin's own code; see MECHANICS.md.

use crate::pictures::{self, Pic, Source};
use crate::player::{youtube, Player};
use crate::yaml::{number, Y};
use crate::{accent, icons, Pal};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Shape, Stroke, Vec2};

/// Graph area in the plugin's mockup units.
pub const W: f32 = 1702.8;
pub const H: f32 = 1290.0;
pub const PIE_COLORS: [&str; 12] = ["#9fc5d5", "#d39399", "#ccd88a", "#9eda86", "#b8a6d9", "#e8b88e", "#8fd3c4", "#e3a6c9", "#a8b6e0", "#d9c68f", "#c4c4c4", "#f0a3a3"];
const RADAR_COLORS: [&str; 7] = ["#4e79a7", "#e15759", "#59a14f", "#f28e2b", "#b07aa1", "#edc948", "#76b7b2"];

pub const LANGS: [&str; 13] = ["graph-pie", "graph-scale", "graph-grid", "graph-venn", "graph-nested", "graph-radar", "radar-chart", "sankey", "sankeymatic", "warframe-build", "media-tracker", "palette", "vid"];

// ---------------------------------------------------------------- colors and drawing helpers

pub fn color(s: &str) -> Option<Color32> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        let h: String = if h.len() == 3 || h.len() == 4 { h.chars().take(3).flat_map(|c| [c, c]).collect() } else { h.chars().take(6).collect() };
        let v = u32::from_str_radix(&h, 16).ok()?;
        return (h.len() == 6).then(|| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
    }
    let s = s.to_lowercase();
    if let Some(v) = s.strip_prefix("rgb").and_then(|r| r.trim_start_matches('a').strip_prefix('(')?.strip_suffix(')')) {
        let mut n = v.split([',', ' ', '/']).filter(|x| !x.is_empty()).map(|x| match x.strip_suffix('%') {
            Some(share) => share.parse::<f32>().map(|x| x * 2.55),
            None => x.parse(),
        });
        let mut next = || n.next()?.ok().map(|x| x.round() as u8);
        return Some(Color32::from_rgb(next()?, next()?, next()?));
    }
    // The web's names for colors; the common ones below have softer colors here.
    const NAMES: &str = "aqua 00ffff aquamarine 7fffd4 beige f5f5dc bisque ffe4c4 blueviolet 8a2be2 brown a52a2a burlywood deb887 cadetblue 5f9ea0 chartreuse 7fff00 chocolate d2691e coral ff7f50 cornflowerblue 6495ed crimson dc143c \
        darkblue 00008b darkcyan 008b8b darkgray a9a9a9 darkgrey a9a9a9 darkgreen 006400 darkkhaki bdb76b darkmagenta 8b008b darkolivegreen 556b2f darkorange ff8c00 darkorchid 9932cc darkred 8b0000 darksalmon e9967a darkseagreen 8fbc8f \
        darkslateblue 483d8b darkslategray 2f4f4f darkturquoise 00ced1 darkviolet 9400d3 deeppink ff1493 deepskyblue 00bfff dimgray 696969 dodgerblue 1e90ff firebrick b22222 forestgreen 228b22 fuchsia ff00ff gold ffd700 goldenrod daa520 \
        greenyellow adff2f hotpink ff69b4 indianred cd5c5c indigo 4b0082 ivory fffff0 khaki f0e68c lavender e6e6fa lawngreen 7cfc00 lightblue add8e6 lightcoral f08080 lightcyan e0ffff lightgray d3d3d3 lightgrey d3d3d3 lightgreen 90ee90 \
        lightpink ffb6c1 lightsalmon ffa07a lightseagreen 20b2aa lightskyblue 87cefa lightyellow ffffe0 lime 00ff00 limegreen 32cd32 linen faf0e6 magenta ff00ff maroon 800000 mediumblue 0000cd mediumorchid ba55d3 mediumpurple 9370db \
        mediumseagreen 3cb371 mediumslateblue 7b68ee mediumspringgreen 00fa9a mediumturquoise 48d1cc mediumvioletred c71585 midnightblue 191970 moccasin ffe4b5 navy 000080 olive 808000 olivedrab 6b8e23 orangered ff4500 orchid da70d6 \
        palegreen 98fb98 paleturquoise afeeee palevioletred db7093 peachpuff ffdab9 peru cd853f plum dda0dd powderblue b0e0e6 rebeccapurple 663399 rosybrown bc8f8f royalblue 4169e1 saddlebrown 8b4513 salmon fa8072 sandybrown f4a460 \
        seagreen 2e8b57 sienna a0522d silver c0c0c0 skyblue 87ceeb slateblue 6a5acd slategray 708090 springgreen 00ff7f steelblue 4682b4 tan d2b48c teal 008080 thistle d8bfd8 tomato ff6347 turquoise 40e0d0 violet ee82ee wheat f5deb3 yellowgreen 9acd32";
    let mut names = NAMES.split_whitespace();
    while let (Some(name), Some(hex)) = (names.next(), names.next()) {
        if name == s {
            return color(&format!("#{hex}"));
        }
    }
    Some(match s.as_str() {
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
pub fn contrast(c: Color32) -> Color32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let lum = 0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b());
    if lum > 0.36 { Color32::from_rgb(0x1b, 0x1b, 0x1b) } else { Color32::from_rgb(0xf4, 0xf4, 0xf4) }
}

/// Fill colors from the plugin's stylesheet: text color mixed into the background.
pub fn og_line(p: &Pal) -> Color32 {
    mix(p.bg, p.text, 0.25)
}
pub fn og_fill(p: &Pal) -> Color32 {
    mix(p.bg, p.text, 0.10)
}
pub fn og_fill2(p: &Pal) -> Color32 {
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

/// A round spot in a graph that can be clicked.
fn spot(ui: &egui::Ui, at: Pos2, r: f32, id: impl std::hash::Hash + std::fmt::Debug, label: &str) -> egui::Response {
    let resp = ui.interact(Rect::from_center_size(at, Vec2::splat(r * 2.0)), ui.scope_id().with(id), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if resp.hovered() {
        ui.painter().circle_stroke(at, r + 1.0, Stroke::new(2.0, accent()));
    }
    resp
}

pub fn empty(ui: &mut egui::Ui, p: &Pal, msg: &str) {
    ui.add_space(12.0);
    ui.vertical_centered(|ui| ui.label(egui::RichText::new(msg).color(p.faint)));
    ui.add_space(12.0);
}

// ---------------------------------------------------------------- pie (3D)

pub fn round_percents(vals: &[f32]) -> Vec<u32> {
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

pub fn pie(ui: &mut egui::Ui, p: &Pal, y: &Y, k: f32) {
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

/// Returns true when a click changed a value (only while `edit`).
pub fn scale(ui: &mut egui::Ui, p: &Pal, y: &mut Y, k: f32, edit: bool) -> bool {
    let mut changed = false;
    let lines: Vec<Y> = y.list("lines").into_iter().take(12).collect();
    if lines.is_empty() {
        empty(ui, p, "No lines.");
        return false;
    }
    let s = (y.num("steps").unwrap_or(8.0).round() as i32).clamp(2, 15);
    let sp = if s <= 8 { 111.0 } else { 777.0 / (s - 1) as f32 };
    let r = 27.55_f32.min(sp * 0.31);
    let span = (s - 1) as f32 * sp;
    let x0 = W / 2.0 - span / 2.0;
    let gap = 180.0;
    let blk = (lines.len() - 1) as f32 * gap;
    let height = H.max(blk + 400.0);
    let (pa, pt) = canvas(ui, k, 0.0, height);
    let y0 = if height == H { 577.0 } else { height / 2.0 } - blk / 2.0;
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
            if edit && spot(ui, ctr, r * k, ("step", li, j), &format!("Step {}", j + 1)).clicked() {
                y.items("lines")[li].set("value", Y::S(if v == Some(j + 1) { String::new() } else { (j + 1).to_string() }));
                changed = true;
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
    changed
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

pub fn icon_alias(s: &str) -> Option<&'static str> {
    Some(match s.trim().to_lowercase().as_str() {
        "check" | "tick" | "yes" | "✓" | "✔" => "check",
        "cross" | "x" | "no" | "✗" | "✕" => "cross",
        "dot" | "circle" => "dot",
        "dash" | "minus" | "-" => "dash",
        _ => return None,
    })
}

pub fn grid(ui: &mut egui::Ui, p: &Pal, y: &mut Y, k: f32, edit: bool) -> bool {
    let mut changed = false;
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
    // In the middle of the graph area, a little above the center (46 units, as in the plugin).
    let gh = head + m as f32 * s;
    let above = head + ((H - gh - 46.0) / 2.0).max(20.0);
    let (pa, pt) = canvas(ui, k, -above, (H - above).max(m as f32 * s + 40.0));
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
            if edit {
                if let Some(Y::L(row)) = y.items("cells").get_mut(i) {
                    changed |= row.get_mut(j).is_some_and(|c| edit_cell(ui, r, c, icon, fg, (48.0_f32.min(s * 0.115) * k).max(9.0), (i, j)));
                }
            }
            if let Some(ic) = icon {
                cell_icon(&pa, r, ic, fg);
            } else if let Some(t) = cell.filter(|_| !edit).and_then(|c| c.text().or_else(|| c.str("text"))) {
                text(&pa, r.center(), t, (48.0_f32.min(s * 0.115) * k).max(9.0), fg, 0.5, 0.5, r.width() - 8.0);
            }
            pa.rect_stroke(r, 0.0, Stroke::new((2.0 * k).max(1.0), line), egui::StrokeKind::Middle);
        }
    }
    let outer = Rect::from_min_max(pt(gx, 0.0), pt(gx + n as f32 * s, m as f32 * s));
    pa.rect_stroke(outer, 12.0 * k, Stroke::new((4.0 * k).max(1.0), line), egui::StrokeKind::Middle);
    changed
}

/// One box while editing: type in it, or pick an icon and colors in its menu.
fn edit_cell(ui: &mut egui::Ui, r: Rect, c: &mut Y, icon: Option<&str>, fg: Color32, size: f32, at: (usize, usize)) -> bool {
    let mut changed = false;
    if icon.is_none() {
        let input = egui::TextEdit::singleline(c.field("text")).id(ui.scope_id().with(("cell", at))).frame(egui::Frame::NONE).font(FontId::proportional(size)).text_color(fg).align(egui::Align2::CENTER_CENTER).hint_text("Text");
        let at = Rect::from_center_size(r.center(), Vec2::new(r.width() * 0.86, size * 1.4));
        changed = ui.new_child(egui::UiBuilder::new().max_rect(at)).add(input.margin(egui::Margin::ZERO).desired_width(at.width())).changed();
    }
    let b = Rect::from_min_size(r.right_top() + Vec2::new(-24.0, 4.0), Vec2::splat(20.0));
    let more = ui.interact(b, ui.scope_id().with(("cell-menu", at)), egui::Sense::click());
    more.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Box options: text, icon, colors"));
    if more.hovered() {
        ui.painter().rect_filled(b, 4.0, crate::pal().hover);
    }
    icons::paint(ui.painter(), b.shrink(3.0), "more-horizontal", fg);
    egui::Popup::menu(&more).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        for (key, name) in [("", "Text"), ("check", "Check mark"), ("cross", "Cross"), ("dot", "Dot"), ("dash", "Dash")] {
            if ui.selectable_label(icon.unwrap_or("") == key, name).clicked() {
                *c.field("icon") = key.into();
                if !key.is_empty() {
                    c.field("text").clear();
                }
                changed = true;
                ui.close();
            }
        }
        ui.separator();
        for (key, name, def) in [("color", "Text or icon color", fg), ("fill", "Box color", crate::pal().bg)] {
            ui.horizontal(|ui| {
                changed |= crate::blocks::color_field(ui, c.field(key), def);
                ui.label(name);
            });
        }
    });
    changed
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

pub fn venn(ui: &mut egui::Ui, p: &Pal, y: &Y, k: f32) {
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

pub fn nested(ui: &mut egui::Ui, p: &Pal, y: &Y, k: f32) {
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

/// The color of radar shape `k` when it has none of its own: the first is the text color.
pub fn radar_color(p: &Pal, k: usize) -> Color32 {
    if k == 0 { p.text } else { color(RADAR_COLORS[(k - 1) % 7]).unwrap() }
}

/// `edit`: the shape whose values the dots on the axes set.
pub fn radar(ui: &mut egui::Ui, p: &Pal, y: &mut Y, k: f32, edit: Option<usize>) -> bool {
    let mut changed = false;
    let steps = (y.num("steps").unwrap_or(5.0).round() as i32).clamp(2, 10) as f32;
    let raw_axes = y.list("axes");
    let mut axes: Vec<String> = raw_axes.iter().take(12).map(|a| a.label().unwrap_or("").to_string()).collect();
    let shapes: Vec<(Option<String>, Option<Color32>, Vec<f32>)> = if !y.list("shapes").is_empty() {
        y.list("shapes").iter().take(8).map(|s| (s.name().map(String::from), item_color(s), s.list("values").iter().map(|v| v.text().and_then(number).unwrap_or(0.0)).collect())).collect()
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
    let shape_color = |k2: usize, c: Option<Color32>| c.unwrap_or_else(|| radar_color(p, k2));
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
    if let Some(act) = edit {
        let c = shape_color(act, shapes.get(act).and_then(|s| s.1));
        for i in 0..n {
            for st in 1..=steps as i32 {
                let q = at(i, st as f32 / steps * r);
                let on = shapes.get(act).and_then(|s| s.2.get(i)).is_some_and(|v| v.round() as i32 == st);
                pa.circle(q, if on { 17.0 } else { 11.0 } * k, if on { c } else { p.bg }, Stroke::new((2.5 * k).max(1.0), c));
                let hit = spot(ui, q, 34.0_f32.min(r / steps * 0.48) * k, ("dot", i, st), &format!("{}: {st}", axes[i]));
                if hit.clicked() || hit.secondary_clicked() {
                    if let Some(v) = y.items("shapes").get_mut(act).and_then(|s| s.items("values").get_mut(i)) {
                        *v.own() = if on || hit.secondary_clicked() { 0 } else { st }.to_string();
                        changed = true;
                    }
                }
            }
        }
    }
    changed
}


// ---------------------------------------------------------------- Color Palette and Thumbnails

/// The colors in a palette block: where each is written, its name and itself.
pub fn palette_colors(src: &str) -> Vec<(std::ops::Range<usize>, String, Color32)> {
    src.split(|c: char| c == ',' || c == '\n' || c == ' ' || c == ';' || c == '-')
        .filter_map(|w| {
            let w = w.trim().trim_matches(|c| c == '"' || c == '\'');
            let hex = if w.starts_with('#') { w.to_string() } else if w.len() == 6 && w.chars().all(|c| c.is_ascii_hexdigit()) { format!("#{w}") } else { return None };
            let at = w.as_ptr() as usize - src.as_ptr() as usize;
            color(&hex).map(|c| (at..at + w.len(), hex.to_uppercase(), c))
        })
        .collect()
}

/// Draws the colors. A click on a color's code copies it. `edit`: with a pencil on each color to change it; returns the new text.
pub fn palette(ui: &mut egui::Ui, p: &Pal, src: &str, edit: bool) -> Option<String> {
    let cols = palette_colors(src);
    if cols.is_empty() {
        empty(ui, p, "No colors. List hex codes like #ff8800, #3366ff.");
        return None;
    }
    let mut new = None;
    ui.add_space(4.0);
    let w = ui.available_width() / cols.len() as f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 120.0), egui::Sense::hover());
    let now = ui.input(|i| i.time);
    for (i, (at, hex, c)) in cols.iter().enumerate() {
        let r = Rect::from_min_size(rect.min + Vec2::new(i as f32 * w, 0.0), Vec2::new(w, rect.height()));
        let corner = if cols.len() == 1 { egui::CornerRadius::same(8) } else if i == 0 { egui::CornerRadius { nw: 8, sw: 8, ..Default::default() } } else if i + 1 == cols.len() { egui::CornerRadius { ne: 8, se: 8, ..Default::default() } } else { egui::CornerRadius::ZERO };
        ui.painter().rect_filled(r, corner, *c);
        let ink = contrast(*c);
        let hover = |ui: &egui::Ui, b: Rect, resp: &egui::Response| if resp.hovered() { _ = ui.painter().rect_filled(b, 4.0, ink.gamma_multiply(0.2)) };
        let b = Rect::from_center_size(r.center_bottom() - Vec2::new(0.0, 14.0), Vec2::new((w - 2.0).min(72.0), 22.0));
        let id = ui.scope_id().with(("hex", i));
        let resp = ui.interact(b, id, egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        hover(ui, b, &resp);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Copy {hex}")));
        if resp.clicked() {
            ui.ctx().copy_text(hex.clone());
            ui.data_mut(|d| d.insert_temp(id, now));
        }
        let copied = ui.data(|d| d.get_temp::<f64>(id)).is_some_and(|t| now - t < 1.2);
        if copied {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        ui.painter().text(b.center(), Align2::CENTER_CENTER, if copied { "Copied" } else { hex }, FontId::monospace(12.0), ink);
        resp.on_hover_text("Copy to clipboard");
        if edit {
            let b = Rect::from_center_size(r.center(), Vec2::splat(30.0_f32.min(w)));
            let resp = ui.interact(b, ui.scope_id().with(("pencil", i)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            hover(ui, b, &resp);
            crate::icons::paint(ui.painter(), b.shrink(b.width() * 0.2), "pencil", ink);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Change {hex}")));
            let mut c = *c;
            egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::Opaque) {
                    let hash = if src[at.clone()].starts_with('#') { "#" } else { "" };
                    new = Some(format!("{}{hash}{:02x}{:02x}{:02x}{}", &src[..at.start], c.r(), c.g(), c.b(), &src[at.end..]));
                }
            });
            resp.on_hover_text("Change this color");
        }
    }
    ui.add_space(4.0);
    new
}

pub fn video(ui: &mut egui::Ui, p: &Pal, src: &str, note: &str, player: &mut Player) {
    let url = src.lines().map(str::trim).find(|l| l.starts_with("http")).unwrap_or("").to_string();
    let title = src.lines().find_map(|l| l.trim().strip_prefix("Title:")).map(str::trim).filter(|t| !t.is_empty()).unwrap_or(if url.is_empty() { "No video link" } else { &url });
    let id = youtube(&url);
    ui.add_space(4.0);
    let w = ui.available_width().min(640.0);
    let (pic, resp) = ui.allocate_exact_size(Vec2::new(w, (w * 9.0 / 16.0).round()), egui::Sense::click());
    let pa = ui.painter();
    pa.rect_filled(pic, 8.0, mix(p.panel, accent(), 0.25));
    if let Some(Pic::Ready(t)) = id.clone().map(|id| pictures::get(ui.ctx(), Source::Video(id), 480, false)) {
        // YouTube's picture is 4:3, with black bars above and below.
        egui::Image::new((t.id(), pic.size())).uv(Rect::from_min_max(Pos2::new(0.0, 0.125), Pos2::new(1.0, 0.875))).corner_radius(8.0).paint_at(ui, pic);
    }
    pa.circle_filled(pic.center(), 30.0, Color32::from_black_alpha(if resp.hovered() { 210 } else { 150 }));
    icons::paint(pa, Rect::from_center_size(pic.center() + Vec2::new(3.0, 0.0), Vec2::splat(30.0)), "play", Color32::WHITE);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Play {title}")));
    let clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    let name = ui.add(egui::Label::new(RichText::new(title).size(13.0).color(p.muted)).truncate().sense(egui::Sense::click()));
    let browser = name.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Open in the browser").clicked();
    if let Some(id) = id {
        let this = Some((note.to_string(), id));
        if clicked {
            player.playing = this.clone();
        }
        if player.playing == this {
            player.at = Some((pic, pic.intersect(ui.clip_rect())));
        }
    } else if clicked && !url.is_empty() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(&url));
    }
    if browser && !url.is_empty() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(&url));
    }
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let src = "#fff, 00ff00\n'#123456'";
        assert_eq!(palette_colors(src).into_iter().map(|c| &src[c.0]).collect::<Vec<_>>(), ["#fff", "00ff00", "#123456"]);
    }
}

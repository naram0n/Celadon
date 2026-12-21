//! Sankey Flow blocks (`sankey`, `sankeymatic`): SankeyMATIC's text format and the plugin's layout rules (see MECHANICS.md).

use crate::graphs::{color, empty, text};
use crate::Pal;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Shape, Vec2};

struct Flow {
    from: usize,
    to: usize,
    amount: Option<f32>,
    color: Option<Color32>,
}

struct Node {
    name: String,
    color: Option<Color32>,
    /// ":Name #c <<" lends the node's color to flows into it, ">>" to flows out of it.
    lends_in: bool,
    lends_out: bool,
}

struct Data {
    title: Option<String>,
    subtitle: Option<String>,
    notes: Vec<String>,
    nodes: Vec<Node>,
    flows: Vec<Flow>,
    w: f32,
    h: f32,
    opacity: f32,
    curvature: f32,
    spacing: f32,
    notes_w: f32,
    notes_left: bool,
    label_size: f32,
}

impl Data {
    fn node(&mut self, name: &str) -> usize {
        let name = name.trim();
        self.nodes.iter().position(|n| n.name == name).unwrap_or_else(|| {
            self.nodes.push(Node { name: name.to_string(), color: None, lends_in: false, lends_out: false });
            self.nodes.len() - 1
        })
    }
}

/// "Rent #f28e2b" -> ("Rent", color).
fn split_color(s: &str) -> (&str, Option<Color32>) {
    match s.rfind(" #").and_then(|i| color(&s[i + 1..]).map(|c| (s[..i].trim(), Some(c)))) {
        Some(x) => x,
        None => (s.trim(), None),
    }
}

fn parse(src: &str) -> Data {
    let mut d = Data { title: None, subtitle: None, notes: Vec::new(), nodes: Vec::new(), flows: Vec::new(), w: 500.0, h: 500.0, opacity: 0.45, curvature: 0.1, spacing: 100.0, notes_w: 0.0, notes_left: false, label_size: 10.0 };
    for l in src.lines().map(str::trim) {
        if let Some(c) = l.strip_prefix("//").map(str::trim) {
            if let Some(t) = c.strip_prefix("title:") {
                d.title = Some(t.trim().to_string());
            } else if let Some(t) = c.strip_prefix("subtitle:") {
                d.subtitle = Some(t.trim().to_string());
            } else if let Some(t) = c.strip_prefix("note:") {
                d.notes.push(t.trim().to_string());
            }
            continue;
        }
        if let Some(rest) = l.strip_prefix(':') {
            let (name, c) = split_color(rest.trim_end_matches(['<', '>', ' ']));
            let i = d.node(name);
            let n = &mut d.nodes[i];
            n.color = c.or(n.color);
            n.lends_in |= rest.contains("<<");
            n.lends_out |= rest.contains(">>");
            continue;
        }
        if let Some((from, (amount, to))) = l.split_once(" [").and_then(|(a, r)| Some((a, r.split_once("] ")?))) {
            let (to, color) = split_color(to);
            let (from, to) = (d.node(from), d.node(to));
            d.flows.push(Flow { from, to, amount: amount.trim().replace(',', "").parse().ok().filter(|a: &f32| a.is_finite() && *a >= 0.0), color });
            continue;
        }
        let words: Vec<&str> = l.split_whitespace().collect();
        let num = words.last().and_then(|w| w.parse::<f32>().ok()).filter(|v| v.is_finite());
        match (words.as_slice(), num) {
            (["size", "w", _], Some(v)) => d.w = v.max(40.0),
            (["size", "h", _], Some(v)) => d.h = v.max(40.0),
            (["flow", "opacity", _], Some(v)) => d.opacity = v.clamp(0.0, 1.0),
            (["flow", "curvature", _], Some(v)) => d.curvature = v.clamp(0.1, 0.9),
            (["node", "spacing", _], Some(v)) => d.spacing = v.clamp(0.0, 100.0),
            (["notes", "width", _], Some(v)) => d.notes_w = v.max(0.0),
            (["labelname", "size", _], Some(v)) => d.label_size = v.max(6.0),
            (["notes", "position", side], _) => d.notes_left = *side == "left",
            _ => {}
        }
    }
    d
}

/// Flow amounts, with "[*]" as what's left of the source's inflow.
fn amounts(d: &Data) -> Vec<f32> {
    let mut amt: Vec<Option<f32>> = d.flows.iter().map(|f| f.amount).collect();
    for _ in 0..d.nodes.len() {
        for (fi, f) in d.flows.iter().enumerate().filter(|(_, f)| f.amount.is_none()) {
            let inflow: Option<f32> = d.flows.iter().zip(&amt).filter(|(g, _)| g.to == f.from).map(|(_, a)| *a).sum();
            let others: Option<f32> = d.flows.iter().zip(&amt).enumerate().filter(|(gi, (g, _))| g.from == f.from && *gi != fi).map(|(_, (_, a))| *a).sum();
            if let (Some(i), Some(o)) = (inflow, others) {
                amt[fi] = Some((i - o).max(0.0));
            }
        }
    }
    amt.into_iter().map(|a| a.unwrap_or(0.0)).collect()
}

/// Where nodes go, in the diagram's own units: (column of each node, its top, units per amount, number of columns).
// shortcut: the plugin's 25 relaxation passes after this first placement are left out; add them if big diagrams tangle.
fn layout(d: &Data, val: &[f32]) -> (Vec<usize>, Vec<f32>, f32, usize) {
    let n = d.nodes.len();
    // Columns: longest path from a source (nodes named only by a ":Name" line stay out).
    let mut col = vec![0usize; n];
    for _ in 0..n {
        for f in d.flows.iter().filter(|f| f.from != f.to) {
            col[f.to] = col[f.to].max(col[f.from] + 1).min(n);
        }
    }
    let ncols = d.flows.iter().map(|f| col[f.to].max(col[f.from])).max().unwrap_or(0) + 1;
    let used = |i: usize| d.flows.iter().any(|f| f.from == i || f.to == i);
    let columns: Vec<Vec<usize>> = (0..ncols).map(|c| (0..n).filter(|&i| col[i] == c && used(i)).collect()).collect();
    let most = columns.iter().map(Vec::len).max().unwrap_or(1);
    let sum = |s: &[usize]| s.iter().map(|&i| val[i]).sum::<f32>();
    let max_gap = if most > 1 { 0.5 * (d.h - most as f32).max(2.0) / (most - 1) as f32 } else { 0.0 };
    let gap = max_gap * d.spacing / 100.0;
    let free = |len: usize| if most > 1 { d.h - (len.max(1) - 1) as f32 * max_gap } else { d.h * 0.5 };
    let ky = columns.iter().filter(|s| sum(s) > 0.0).map(|s| free(s.len()) / sum(s)).fold(f32::MAX, f32::min);
    let ky = if ky == f32::MAX { 1.0 } else { ky };
    let mut top = vec![0.0f32; n];
    for s in &columns {
        let size = sum(s) * ky + gap * s.len().saturating_sub(1) as f32;
        // Centre a column on the nodes that feed it, weighted by amount.
        let mut feeders: Vec<usize> = d.flows.iter().filter(|f| s.contains(&f.to)).map(|f| f.from).collect();
        feeders.sort_unstable();
        feeders.dedup();
        let weight = sum(&feeders);
        let center = if weight > 0.0 { feeders.iter().map(|&i| (top[i] + val[i] * ky / 2.0) * val[i]).sum::<f32>() / weight } else { d.h / 2.0 };
        let mut y = (center - size / 2.0).min(d.h - size).max(0.0);
        for &i in s {
            top[i] = y;
            y += val[i] * ky + gap;
        }
    }
    (col, top, ky, ncols)
}

/// "3,333" or "12.50".
fn amount_text(v: f32) -> String {
    let s = if (v - v.round()).abs() < 0.005 { format!("{}", v.round() as i64) } else { format!("{v:.2}") };
    let (int, frac) = s.split_at(s.find('.').unwrap_or(s.len()));
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out + frac
}

pub fn draw(ui: &mut egui::Ui, p: &Pal, src: &str) {
    let d = parse(src);
    if let Some(t) = &d.title {
        ui.label(egui::RichText::new(t).font(crate::bold(20.0)).color(p.text));
    }
    if let Some(t) = &d.subtitle {
        ui.label(egui::RichText::new(t).font(crate::bold(12.0)).color(p.faint));
    }
    if d.flows.is_empty() {
        return empty(ui, p, "No flows. Write lines like: Wages [1500] Budget");
    }
    let amts = amounts(&d);
    let n = d.nodes.len();
    let total = |into: bool, i: usize| d.flows.iter().zip(&amts).filter(|(f, _)| (if into { f.to } else { f.from }) == i).map(|(_, a)| a).sum::<f32>();
    let val: Vec<f32> = (0..n).map(|i| total(true, i).max(total(false, i))).collect();
    let has_in = |i: usize| d.flows.iter().any(|f| f.to == i);
    let has_out = |i: usize| d.flows.iter().any(|f| f.from == i);
    let (col, top, ky, ncols) = layout(&d, &val);
    let notes_units = if d.notes.is_empty() { 0.0 } else { d.notes_w };
    let k = ui.available_width() / (d.w + notes_units);
    let fs = (d.label_size * k).max(9.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), d.h * k + fs * 1.5), egui::Sense::hover());
    let pa = ui.painter_at(rect.expand(2.0));
    let notes_w = notes_units * k;
    let area = Rect::from_min_size(rect.min + Vec2::new(if d.notes_left { notes_w } else { 0.0 }, fs * 0.75), Vec2::new(rect.width() - notes_w, d.h * k));
    // Labels: before nodes with nothing flowing in, after nodes with nothing flowing out, on top of the others.
    let label = |i: usize| format!("{}: {}", d.nodes[i].name, amount_text(val[i]));
    let size = |i: usize| pa.layout_no_wrap(label(i), FontId::proportional(fs), p.text).size();
    let widest = |ins: bool| (0..n).filter(|&i| has_in(i) != has_out(i) && has_in(i) == ins).map(|i| size(i).x + 6.0).fold(0.0, f32::max).min(area.width() * 0.35);
    let (left, right) = (widest(false), widest(true));
    let node_w = 9.0 * k;
    let x_of = |c: usize| area.left() + left + (area.width() - left - right - node_w) * c as f32 / (ncols - 1).max(1) as f32;
    let y_of = |y: f32| area.top() + y * k;
    let ncolor = |i: usize| d.nodes[i].color.unwrap_or(Color32::from_gray(0x88));
    let mut out_y = top.clone();
    let mut in_y = top.clone();
    for (f, a) in d.flows.iter().zip(&amts) {
        let th = a * ky;
        let (y0, y1) = (y_of(out_y[f.from]), y_of(in_y[f.to]));
        out_y[f.from] += th;
        in_y[f.to] += th;
        let lent = if d.nodes[f.to].lends_in { Some(ncolor(f.to)) } else { d.nodes[f.from].lends_out.then(|| ncolor(f.from)) };
        let c = f.color.or(lent).unwrap_or(Color32::from_gray(0x99)).gamma_multiply(d.opacity);
        let (x0, x1) = (x_of(col[f.from]) + node_w, x_of(col[f.to]));
        let mut m = egui::Mesh::default();
        for s in 0..=32u32 {
            let t = s as f32 / 32.0;
            let u = 1.0 - t;
            let (b1, b2, b3) = (3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            let at = Pos2::new(x0 + (x1 - x0) * (b1 * d.curvature + b2 * (1.0 - d.curvature) + b3), y0 + (y1 - y0) * (b2 + b3));
            m.colored_vertex(at, c);
            m.colored_vertex(at + Vec2::new(0.0, th * k), c);
            if s > 0 {
                m.add_triangle(s * 2 - 2, s * 2 - 1, s * 2);
                m.add_triangle(s * 2 - 1, s * 2, s * 2 + 1);
            }
        }
        pa.add(Shape::mesh(m));
    }
    for i in (0..n).filter(|&i| has_in(i) || has_out(i)) {
        let r = Rect::from_min_size(Pos2::new(x_of(col[i]), y_of(top[i])), Vec2::new(node_w, (val[i] * ky * k).max(1.0)));
        pa.rect_filled(r, 0.0, ncolor(i));
        let (x, ax) = if !has_in(i) {
            (r.left() - 5.0, 1.0)
        } else if !has_out(i) {
            (r.right() + 5.0, 0.0)
        } else {
            pa.rect_filled(Rect::from_center_size(r.center(), size(i) + Vec2::splat(4.0)), 3.0, p.bg.gamma_multiply(0.75));
            (r.center().x, 0.5)
        };
        text(&pa, Pos2::new(x, r.center().y), &label(i), fs, p.text, ax, 0.5, area.width());
    }
    if notes_w > 24.0 {
        let x = if d.notes_left { rect.left() } else { area.right() + 12.0 };
        let nr = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(notes_w - 12.0, rect.height()));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(nr));
        egui::ScrollArea::vertical().id_salt(("sankey-notes", src.len(), &d.title)).max_height(nr.height()).show(&mut child, |ui| {
            ui.set_width(nr.width());
            crate::markdown::markdown_lines(ui, &d.notes.join("\n"), fs.max(11.0));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_takes_the_rest_and_nodes_fit() {
        let d = parse("// title: T\nPay [2000] Budget\nBudget [800] Rent #f28e2b\nBudget [*] Savings\n:Pay #ff9da7 >>\nsize h 400\n");
        assert_eq!(d.title.as_deref(), Some("T"));
        assert_eq!(amounts(&d), vec![2000.0, 800.0, 1200.0]);
        assert!(d.nodes[0].color.is_some() && d.nodes[0].lends_out);
        assert_eq!(amount_text(3333.0), "3,333");
        let (col, top, ky, ncols) = layout(&d, &[2000.0, 2000.0, 800.0, 1200.0]);
        assert_eq!((col, ncols), (vec![0, 1, 2, 2], 3));
        assert!(top[3] > top[2] + 800.0 * ky && top[3] + 1200.0 * ky <= 400.1);
    }
}

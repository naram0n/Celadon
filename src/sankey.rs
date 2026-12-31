//! Sankey Flow blocks (`sankey`, `sankeymatic`): SankeyMATIC's text format and the plugin's layout rules (see MECHANICS.md).

use crate::graphs::{color, empty, text};
use crate::yaml::{map, Y};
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
    nodes: Vec<Node>,
    flows: Vec<Flow>,
    w: f32,
    h: f32,
    opacity: f32,
    curvature: f32,
    spacing: f32,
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
    let mut d = Data { nodes: Vec::new(), flows: Vec::new(), w: 500.0, h: 500.0, opacity: 0.45, curvature: 0.1, spacing: 100.0, label_size: 10.0 };
    for l in src.lines().map(str::trim) {
        if l.starts_with("//") || l.starts_with('\'') {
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
        if let Some([from, amount, to, c]) = flow_parts(l) {
            let (from, to) = (d.node(from), d.node(to));
            d.flows.push(Flow { from, to, amount: amount.replace([',', ' '], "").parse().ok().filter(|a: &f32| a.is_finite() && *a >= 0.0), color: color(c) });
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
            (["labelname", "size", _], Some(v)) => d.label_size = v.clamp(6.0, 100.0),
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
    // The plugin's pixels, a tenth smaller like the other graphs: at most the width of the note, in its middle.
    let k = 0.9;
    let w = (d.w * k).min(ui.available_width());
    let fs = d.label_size;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), d.h * k + fs * 1.5), egui::Sense::hover());
    let pa = ui.painter_at(rect.expand(2.0));
    let area = Rect::from_min_size(Pos2::new(rect.center().x - w / 2.0, rect.top() + fs * 0.75), Vec2::new(w, d.h * k));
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
}

// ---------------------------------------------------------------- editing: the block line by line

/// Marks where the note lines go in the list of lines.
const NOTES: &str = "\u{1}";

/// "From [amount] To #color": the four parts, color "" when there is none.
fn flow_parts(l: &str) -> Option<[&str; 4]> {
    let l = l.trim();
    if l.starts_with([':', '\'']) || l.starts_with("//") {
        return None;
    }
    let (from, rest) = l.split_once('[')?;
    let (amount, to) = rest.split_once(']')?;
    let amount = amount.trim();
    if !(matches!(amount, "" | "*" | "?") || amount.chars().all(|c| c.is_ascii_digit() || " .,+-".contains(c))) {
        return None;
    }
    let (to, c) = match to.rfind(" #") {
        Some(i) if color(&to[i + 1..]).is_some() => (&to[..i], to[i + 1..].trim()),
        _ => (to, ""),
    };
    let parts = [from.trim(), amount, to.trim(), c];
    (!parts[0].is_empty() && !parts[2].is_empty()).then_some(parts)
}

/// The block as values to edit: title, subtitle, notes, and `lines` (flows as maps, all others as text).
pub fn read(src: &str) -> Y {
    let mut y = map(&[("title", ""), ("subtitle", ""), ("notes", "")]);
    let mut lines = Vec::new();
    let mut notes: Option<Vec<&str>> = None;
    for l in src.lines() {
        let comment = l.trim().strip_prefix("//").map(str::trim_start).and_then(|c| c.split_once(':'));
        if let Some((key, v)) = comment {
            let key = key.to_lowercase();
            if (key == "title" || key == "subtitle") && y.str(&key).is_none() {
                *y.field(&key) = v.trim().to_string();
                continue;
            }
            if key == "note" {
                notes.get_or_insert_with(|| {
                    lines.push(Y::S(NOTES.into()));
                    Vec::new()
                });
                notes.as_mut().unwrap().push(v.strip_prefix(' ').unwrap_or(v));
                continue;
            }
        }
        lines.push(match flow_parts(l) {
            Some([from, amount, to, c]) => map(&[("raw", l), ("from", from), ("amount", amount), ("to", to), ("color", c)]),
            None => Y::S(l.to_string()),
        });
    }
    *y.field("notes") = notes.unwrap_or_default().join("\n");
    y.set("lines", Y::L(lines));
    y
}

pub fn write(y: &Y) -> String {
    let mut out: Vec<String> = ["title", "subtitle"].iter().filter_map(|k| y.str(k).map(|v| format!("// {k}: {v}"))).collect();
    let notes: Vec<String> = match y.get("notes") {
        Some(Y::S(n)) if !n.trim().is_empty() => n.trim_end().lines().map(|l| format!("// note: {}", l.trim_end()).trim_end().to_string()).collect(),
        _ => Vec::new(),
    };
    let lines = y.list("lines");
    for l in &lines {
        match l {
            Y::S(s) if s == NOTES => out.extend(notes.iter().cloned()),
            Y::S(s) => out.push(s.clone()),
            // As typed last time it made sense: a name that is still empty would lose the line.
            _ => out.extend(l.get("raw").and_then(Y::text).map(String::from)),
        }
    }
    if !lines.contains(&Y::S(NOTES.into())) {
        out.extend(notes);
    }
    out.join("\n")
}

/// The line that starts with `key` ("size h 380", ":Rent #f28e2b"), as its place in `lines` and the rest of it.
fn find_line(lines: &[Y], key: &str) -> Option<(usize, String)> {
    lines.iter().enumerate().rev().find_map(|(i, l)| {
        let Y::S(s) = l else { return None };
        let rest = s.trim().strip_prefix(key)?;
        (rest.is_empty() || rest.starts_with(' ')).then(|| (i, rest.trim().to_string()))
    })
}

fn put_line(lines: &mut Vec<Y>, at: Option<usize>, new: String) {
    match at {
        Some(i) if new.is_empty() => {
            lines.remove(i);
        }
        Some(i) => lines[i] = Y::S(new),
        None if new.is_empty() => {}
        None => {
            let end = lines.iter().rposition(|l| !matches!(l, Y::S(s) if s.trim().is_empty())).map_or(0, |i| i + 1);
            lines.insert(end, Y::S(new));
        }
    }
}

/// The chart options this app draws: line, name, range, value without a line.
const OPTIONS: [(&str, &str, std::ops::RangeInclusive<f32>, f32); 6] = [
    ("size h", "Height (px)", 40.0..=10000.0, 500.0),
    ("size w", "Maximum width (px)", 40.0..=10000.0, 500.0),
    ("flow curvature", "Curviness", 0.1..=0.9, 0.1),
    ("flow opacity", "Flow opacity", 0.0..=1.0, 0.45),
    ("node spacing", "Node spacing", 0.0..=100.0, 100.0),
    ("labelname size", "Text size (px)", 6.0..=100.0, 10.0),
];

pub fn editor(ui: &mut egui::Ui, y: &mut Y) -> bool {
    use crate::blocks::{add_button, color_field, heading, small_button, text_field};
    let mut changed = false;
    let nodes = parse(&write(y)).nodes;
    let lines = y.items("lines");
    heading(ui, "Flows");
    let mut delete = None;
    for (i, l) in lines.iter_mut().enumerate().filter(|(_, l)| matches!(l, Y::M(_))) {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                let w = ((ui.available_width() - 210.0) / 2.0).max(60.0);
                let mut now = text_field(ui, l.field("from"), "From", w);
                now |= text_field(ui, l.field("amount"), "100", 80.0);
                now |= text_field(ui, l.field("to"), "To", w);
                now |= color_field(ui, l.field("color"), Color32::from_gray(0x99));
                if small_button(ui, "trash", "Delete flow") {
                    delete = Some(i);
                }
                if now {
                    let [from, amount, to, c] = ["from", "amount", "to", "color"].map(|k| l.str(k).unwrap_or("").to_string());
                    let raw = format!("{from} [{amount}] {to} {c}").trim_end().to_string();
                    let good = flow_parts(&raw).is_some_and(|p| p == [&from, &amount, &to, &c]);
                    if good {
                        *l.field("raw") = raw;
                        changed = true;
                    }
                }
            });
        });
    }
    if let Some(i) = delete {
        lines.remove(i);
        changed = true;
    }
    if add_button(ui, "Add flow", true) {
        let last = lines.iter().rposition(|l| matches!(l, Y::M(_)));
        let from = last.and_then(|i| lines[i].str("from").map(String::from)).unwrap_or_else(|| "Source".into());
        let to = (1..).map(|k| if k == 1 { "New node".to_string() } else { format!("New node {k}") }).find(|n| nodes.iter().all(|x| x.name != *n)).unwrap();
        lines.insert(last.map_or(0, |i| i + 1), map(&[("raw", &format!("{from} [100] {to}")), ("from", &from), ("amount", "100"), ("to", &to), ("color", "")]));
        changed = true;
    }
    heading(ui, "Nodes");
    ui.horizontal_wrapped(|ui| {
        for n in &nodes {
            let key = format!(":{}", n.name);
            // What follows the name: a color, then the "<<" and ">>" marks.
            let line = find_line(lines, &key);
            let rest = line.as_ref().map(|l| l.1.clone()).unwrap_or_default();
            let (mut c, marks): (String, Vec<&str>) = (rest.split(' ').find(|w| w.starts_with('#')).unwrap_or("").into(), rest.split(' ').filter(|w| w.starts_with(['<', '>'])).collect());
            ui.push_id(&n.name, |ui| {
                if color_field(ui, &mut c, Color32::from_gray(0x88)) {
                    let new = [&[c.as_str()][..], &marks].concat().join(" ");
                    put_line(lines, line.map(|l| l.0), if new.trim().is_empty() { String::new() } else { format!("{key} {}", new.trim()) });
                    changed = true;
                }
                ui.label(&n.name);
                ui.add_space(10.0);
            });
        }
    });
    heading(ui, "Chart");
    for (key, name, range, def) in OPTIONS {
        ui.horizontal(|ui| {
            let line = find_line(lines, key);
            let mut v = line.as_ref().and_then(|l| l.1.parse::<f32>().ok()).unwrap_or(def);
            let step = if *range.end() <= 1.0 { 0.01 } else { 1.0 };
            if ui.add(egui::DragValue::new(&mut v).range(range).speed(step).max_decimals(if step < 1.0 { 2 } else { 0 })).changed() {
                put_line(lines, line.as_ref().map(|l| l.0), format!("{key} {}", (v * 100.0).round() / 100.0));
                changed = true;
            }
            ui.label(name);
            if line.is_some() && small_button(ui, "rotate-ccw", "Use the default") {
                put_line(lines, line.map(|l| l.0), String::new());
                changed = true;
            }
        });
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_size_has_a_limit() {
        // A font of this size doesn't fit in the picture of all letters, which ends the app.
        assert_eq!(parse("A [5] B\nlabelname size 100000").label_size, 100.0);
    }

    #[test]
    fn star_takes_the_rest_and_nodes_fit() {
        let d = parse("// title: T\nPay [2000] Budget\nBudget [800] Rent #f28e2b\nBudget [*] Savings\n:Pay #ff9da7 >>\nsize h 400\n");
        assert_eq!(amounts(&d), vec![2000.0, 800.0, 1200.0]);
        assert!(d.nodes[0].color.is_some() && d.nodes[0].lends_out);
        assert_eq!(amount_text(3333.0), "3,333");
        let (col, top, ky, ncols) = layout(&d, &[2000.0, 2000.0, 800.0, 1200.0]);
        assert_eq!((col, ncols), (vec![0, 1, 2, 2], 3));
        assert!(top[3] > top[2] + 800.0 * ky && top[3] + 1200.0 * ky <= 400.1);
    }

    #[test]
    fn editing_keeps_every_other_line() {
        let src = "// title: T\nPay [2000] Budget\n// a comment\n// note: one\n// note:\n// note: - two\nBudget [*] Savings & More #59a14f\n:Pay #ff9da7 >>\nnotes width 350\nlayout order exact";
        let mut y = read(src);
        assert_eq!(y.str("notes"), Some("one\n\n- two"));
        assert_eq!(write(&y), src);
        *y.field("notes") = "new".into();
        put_line(y.items("lines"), None, "size h 300".into());
        assert_eq!(write(&y), "// title: T\nPay [2000] Budget\n// a comment\n// note: new\nBudget [*] Savings & More #59a14f\n:Pay #ff9da7 >>\nnotes width 350\nlayout order exact\nsize h 300");
        assert_eq!(find_line(&y.list("lines"), ":Pay").unwrap().1, "#ff9da7 >>");
        assert_eq!(flow_parts("A [1] Room #5"), Some(["A", "1", "Room #5", ""]));
    }
}

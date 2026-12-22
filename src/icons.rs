//! Icons come from the bundled Lucide icon font (`lucide/`, ISC license). The few it doesn't have are drawn with the painter
//! (24 x 24 design grid, like the font).
//!
//! Each drawn icon is a tiny path script: `M x y` starts a line, `L x y` continues it,
//! `A cx cy r a0 a1` adds an arc (degrees, screen y points down), `C cx cy r` strokes a circle,
//! `D cx cy r` fills a dot and `R x0 y0 x1 y1 r` strokes a rounded box.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use std::sync::OnceLock;

const UNKNOWN: &str = "R 4 4 20 20 2";

/// Every Lucide icon, by name, with its character in the icon font.
pub fn library() -> &'static [(String, char)] {
    static ALL: OnceLock<Vec<(String, char)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let codes: std::collections::BTreeMap<String, u32> = serde_json::from_str(include_str!("lucide/codepoints.json")).unwrap_or_default();
        codes.into_iter().filter_map(|(name, c)| Some((name, char::from_u32(c)?))).collect()
    })
}

fn script(name: &str) -> &'static str {
    match name {
        "dice" => "R 3 3 21 21 2 D 8 8 1.4 D 12 12 1.4 D 16 16 1.4",
        "heading-n" => "M 3 5 L 3 18 M 11 5 L 11 18 M 3 11.5 L 11 11.5 M 15 10 L 15 18 M 15 13 A 18 13 3 180 360 L 21 18",
        "text-ltr" => "M 3 5 L 21 5 M 3 10 L 16 10 M 3 15 L 10 15 M 13 18 L 21 18 M 18 15 L 21 18 L 18 21",
        "text-rtl" => "M 3 5 L 21 5 M 8 10 L 21 10 M 14 15 L 21 15 M 11 18 L 3 18 M 6 15 L 3 18 L 6 21",
        "clear-format" => "M 2 16 L 8 3 L 14 16 M 4.2 11.5 L 11.8 11.5",
        "letter" => "M 7 15 L 12 4 L 17 15 M 8.7 11.5 L 15.3 11.5",
        _ => UNKNOWN,
    }
}

/// Draw icon `name` inside `rect` (square works best).
pub fn paint(p: &egui::Painter, rect: Rect, name: &str, color: Color32) {
    let size = rect.width().min(rect.height());
    let script = script(name);
    if script == UNKNOWN {
        let all = library();
        if let Ok(k) = all.binary_search_by(|i| i.0.as_str().cmp(name)) {
            p.text(rect.center(), egui::Align2::CENTER_CENTER, all[k].1, egui::FontId::new(size, egui::FontFamily::Name("lucide".into())), color);
            return;
        }
    }
    let s = size / 24.0;
    let o = rect.center() - Vec2::splat(12.0 * s);
    let pt = |x: f32, y: f32| Pos2::new(o.x + x * s, o.y + y * s);
    let stroke = Stroke::new((s * 1.9).max(1.1), color);
    let mut path: Vec<Pos2> = Vec::new();
    let flush = |path: &mut Vec<Pos2>| {
        if path.len() > 1 {
            p.add(egui::Shape::line(std::mem::take(path), stroke));
        }
        path.clear();
    };
    let words: Vec<&str> = script.split_whitespace().collect();
    let mut i = 0;
    let n = |i: &mut usize| {
        *i += 1;
        words.get(*i - 1).and_then(|t| t.parse::<f32>().ok()).unwrap_or(0.0)
    };
    while i < words.len() {
        let cmd = words[i];
        i += 1;
        match cmd {
            "M" => {
                flush(&mut path);
                let (x, y) = (n(&mut i), n(&mut i));
                path.push(pt(x, y));
            }
            "L" => {
                let (x, y) = (n(&mut i), n(&mut i));
                path.push(pt(x, y));
            }
            "A" => {
                let (cx, cy, r, a0, a1) = (n(&mut i), n(&mut i), n(&mut i), n(&mut i), n(&mut i));
                let steps = (((a1 - a0).abs() / 12.0).ceil() as usize).max(2);
                for k in 0..=steps {
                    let a = (a0 + (a1 - a0) * k as f32 / steps as f32).to_radians();
                    path.push(pt(cx + r * a.cos(), cy + r * a.sin()));
                }
            }
            "C" => {
                flush(&mut path);
                let (cx, cy, r) = (n(&mut i), n(&mut i), n(&mut i));
                p.circle_stroke(pt(cx, cy), r * s, stroke);
            }
            "D" => {
                flush(&mut path);
                let (cx, cy, r) = (n(&mut i), n(&mut i), n(&mut i));
                p.circle_filled(pt(cx, cy), (r * s).max(1.0), color);
            }
            "R" => {
                flush(&mut path);
                let (x0, y0, x1, y1, r) = (n(&mut i), n(&mut i), n(&mut i), n(&mut i), n(&mut i));
                p.rect_stroke(Rect::from_min_max(pt(x0, y0), pt(x1, y1)), r * s, stroke, egui::StrokeKind::Middle);
            }
            _ => {}
        }
    }
    flush(&mut path);
}

/// A clickable square icon button with a hover background. `label` is its tooltip and what screen readers announce.
pub fn button(ui: &mut egui::Ui, name: &str, label: &str, size: f32, color: Color32, hover_bg: Color32, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    if on || resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, hover_bg);
    }
    paint(ui.painter(), rect.shrink(size * 0.22), name, color);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    resp.on_hover_text(label)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_script_parses() {
        let used = crate::editor::COMMANDS.iter().map(|c| c.icon).chain(["sidebar", "folder-open", "clock", "chevron-right", "more-vertical", "more-horizontal", "trash", "rotate-ccw", "scan-eye", "heading-n", "clear-format", "letter", "chevron-down", "case-sensitive", "table", "star", "goal", "lightbulb", "sticky-note", "pencil-line"]);
        for name in used {
            let s = super::script(name);
            assert!(s != super::UNKNOWN || super::library().iter().any(|i| i.0 == name), "{name} has no drawing");
            assert!(s.split_whitespace().all(|t| matches!(t, "M" | "L" | "A" | "C" | "D" | "R") || t.parse::<f32>().is_ok()), "{name}");
        }
    }
}

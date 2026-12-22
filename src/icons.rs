//! Line icons drawn with the painter (24 x 24 design grid, like the original's icon set), so they stay sharp at any size.
//! Any other Lucide icon comes from the bundled icon font (`lucide/`, ISC license).
//!
//! Each icon is a tiny path script: `M x y` starts a line, `L x y` continues it, `Z` closes it,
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
        "folder" => "M 2 5 L 2 18 A 4 18 2 180 90 L 20 20 A 20 18 2 90 0 L 22 8 A 20 8 2 0 -90 L 12 6 L 10 3.6 L 9.5 3 L 4 3 A 4 5 2 -90 -180 Z",
        "folder-plus" => "M 2 5 L 2 18 A 4 18 2 180 90 L 20 20 A 20 18 2 90 0 L 22 8 A 20 8 2 0 -90 L 12 6 L 10 3.6 L 9.5 3 L 4 3 A 4 5 2 -90 -180 Z M 12 10 L 12 16 M 9 13 L 15 13",
        "folder-open" => "M 6 14 L 7.5 11 A 9.2 12 2 180 270 L 20 10 A 20 12 2 270 360 L 18.5 18.5 A 16.5 18 2 0 90 L 4 20 A 4 18 2 90 180 L 2 5 A 4 5 2 180 270 L 7.9 3 L 9.7 4.9 L 18 5 A 18 7 2 270 360 L 20 10",
        "file-text" => "M 15 2 L 6 2 A 6 4 2 270 180 L 4 20 A 6 20 2 180 90 L 18 22 A 18 20 2 90 0 L 20 7 Z M 14 2 L 14 8 L 20 8 M 16 13 L 8 13 M 16 17 L 8 17 M 10 9 L 8 9",
        "sticky-note" => "M 16 3 L 5 3 A 5 5 2 270 180 L 3 19 A 5 19 2 180 90 L 19 21 A 19 19 2 90 0 L 21 8 Z M 15 3 L 15 9 L 21 9",
        "chevron-right" => "M 9 18 L 15 12 L 9 6",
        "chevron-left" => "M 15 18 L 9 12 L 15 6",
        "chevron-down" => "M 6 9 L 12 15 L 18 9",
        "square-pen" => "M 12 3 L 5 3 A 5 5 2 270 180 L 3 19 A 5 19 2 180 90 L 19 21 A 19 19 2 90 0 L 21 12 M 18.4 2.6 L 21.4 5.6 L 12.4 14.6 L 8.6 15.4 L 9.4 11.6 Z",
        "house" => "M 3 10 L 12 3 L 21 10 L 21 20 L 15 20 L 15 13 L 9 13 L 9 20 L 3 20 Z",
        "clock" => "C 12 12 10 M 12 6 L 12 12 L 16 14",
        "search" => "C 11 11 8 M 21 21 L 16.7 16.7",
        "settings" => "C 12 12 3 C 12 12 7.2 M 12 2 L 12 4.8 M 12 19.2 L 12 22 M 2 12 L 4.8 12 M 19.2 12 L 22 12 M 4.9 4.9 L 6.9 6.9 M 17.1 17.1 L 19.1 19.1 M 4.9 19.1 L 6.9 17.1 M 17.1 6.9 L 19.1 4.9",
        "sun" => "C 12 12 4 M 12 2 L 12 4 M 12 20 L 12 22 M 2 12 L 4 12 M 20 12 L 22 12 M 4.9 4.9 L 6.3 6.3 M 17.7 17.7 L 19.1 19.1 M 4.9 19.1 L 6.3 17.7 M 17.7 6.3 L 19.1 4.9",
        "moon" => "A 12 12 9 0 270 A 16.5 7.5 6.36 225 45 Z",
        "terminal" => "M 4 17 L 10 11 L 4 5 M 12 19 L 20 19",
        "dice" => "R 3 3 21 21 2 D 8 8 1.4 D 12 12 1.4 D 16 16 1.4",
        "ruler" => "M 21.3 15.3 L 21.3 18.7 L 18.7 21.3 L 15.3 21.3 L 2.7 8.7 L 2.7 5.3 L 5.3 2.7 L 8.7 2.7 Z M 14.5 12.5 L 16.5 10.5 M 11.5 9.5 L 13.5 7.5 M 8.5 6.5 L 10.5 4.5 M 17.5 15.5 L 19.5 13.5",
        "bookmark" => "M 6 3 L 18 3 L 18 21 L 12 17 L 6 21 Z",
        "files" => "M 16 2 L 9 2 A 9 4 2 270 180 L 7 16 A 9 16 2 180 90 L 18 18 A 18 16 2 90 0 L 20 6 Z M 15 2 L 15 7 L 20 7 M 3 7.6 L 3 20.4 A 4.6 20.4 1.6 180 90 L 14.4 22",
        "layout" => "R 3 3 21 21 2 M 3 9 L 21 9 M 9 21 L 9 9",
        "x" => "M 18 6 L 6 18 M 6 6 L 18 18",
        "plus" => "M 12 5 L 12 19 M 5 12 L 19 12",
        "minus" => "M 5 12 L 19 12",
        "arrow-left" => "M 19 12 L 5 12 M 12 19 L 5 12 L 12 5",
        "arrow-right" => "M 5 12 L 19 12 M 12 5 L 19 12 L 12 19",
        "book-open" => "M 12 7 L 12 21 M 12 7 A 8 7 4 0 -90 L 3 3 L 2 4 L 2 17 L 3 18 L 9 18 A 9 21 3 -90 0 M 12 7 A 16 7 4 180 270 L 21 3 L 22 4 L 22 17 L 21 18 L 15 18 A 15 21 3 270 180",
        "pencil" => "M 17 3 L 21 7 L 7.5 20.5 L 2 22 L 3.5 16.5 Z M 15 5 L 19 9",
        "more-horizontal" => "D 5 12 1.5 D 12 12 1.5 D 19 12 1.5",
        "trash" => "M 3 6 L 21 6 M 19 6 L 19 20 A 17 20 2 0 90 L 7 22 A 7 20 2 90 180 L 5 6 M 8 6 L 8 3 L 16 3 L 16 6",
        "rotate-ccw" => "A 12 12 9 200 500 M 3 3 L 3 9 L 9 9",
        "more-vertical" => "D 12 5 1.5 D 12 12 1.5 D 12 19 1.5",
        "chevrons-up-down" => "M 7 15 L 12 20 L 17 15 M 7 9 L 12 4 L 17 9",
        "heading-n" => "M 3 5 L 3 18 M 11 5 L 11 18 M 3 11.5 L 11 11.5 M 15 10 L 15 18 M 15 13 A 18 13 3 180 360 L 21 18",
        "box" => "M 12 2 L 21 7 L 21 17 L 12 22 L 3 17 L 3 7 Z M 3.3 7.2 L 12 12 L 20.7 7.2 M 12 22 L 12 12",
        "text-code" => "M 6 7 L 6 5 L 16 5 L 16 7 M 11 5 L 11 19 M 9 19 L 13 19 C 20.5 5 1.6 M 5 12 L 2 15 L 5 18 M 17 12 L 20 15 L 17 18",
        "scan-eye" => "M 3 7 L 3 5 A 5 5 2 180 270 L 7 3 M 17 3 L 19 3 A 19 5 2 270 360 L 21 7 M 21 17 L 21 19 A 19 19 2 0 90 L 17 21 M 7 21 L 5 21 A 5 19 2 90 180 L 3 17 C 12 12 1.6 M 5 12 A 12 16 8 210 330 A 12 8 8 30 150 Z",
        "pencil-line" => "M 12 20 L 21 20 M 16.5 3.5 L 19.5 6.5 L 7 19 L 3 20 L 4 16 Z",
        "crosshair" => "C 12 12 10 M 22 12 L 18 12 M 6 12 L 2 12 M 12 6 L 12 2 M 12 22 L 12 18",
        "bold" => "M 6 4 L 14 4 A 14 8 4 270 450 L 6 12 M 6 12 L 15 12 A 15 16 4 270 450 L 6 20 L 6 4",
        "italic" => "M 19 4 L 10 4 M 14 20 L 5 20 M 15 4 L 9 20",
        "strikethrough" => "M 16 4 L 9 4 A 9 7 3 270 160 M 14 12 A 14 16 4 270 450 L 6 20 M 4 12 L 20 12",
        "underline" => "M 6 4 L 6 10 A 12 10 6 180 0 L 18 4 M 4 20 L 20 20",
        "letter" => "M 7 15 L 12 4 L 17 15 M 8.7 11.5 L 15.3 11.5",
        "highlighter" => "M 5 13 L 13 3.5 L 19 9.5 L 10 17 L 6 17 L 5 16 Z M 9 9 L 14.5 13.5 M 6 17 L 3.5 18",
        "eraser" => "M 7 21 L 2.7 16.7 L 12.3 4 L 15.7 4 L 21.3 9.6 L 21.3 13 L 13 21 M 22 21 L 7 21 M 5 11 L 14 20",
        "paintbrush" => "M 14.6 9.4 L 19 3.5 L 20.5 5 L 14.6 9.4 M 11 6.5 L 17.5 13 L 14.5 16 L 8 9.5 Z M 8 9.5 L 3 13 L 11 21 L 14.5 16 M 7 17 L 9.5 14.5",
        "heading" => "M 6 12 L 18 12 M 6 20 L 6 4 M 18 20 L 18 4",
        "paperclip" => "M 16 6 L 7.6 14.6 A 9 16 2 225 45 L 18.8 7.4 A 16 4.6 4 45 -135 L 4.8 13.2 A 9 17.4 6 225 45 L 21.6 9",
        "table" => "R 3 3 21 21 2 M 3 9 L 21 9 M 3 15 L 21 15 M 12 3 L 12 21",
        "wrench" => "M 14.7 6.3 A 17.6 6.4 3 180 -40 L 21.4 6.5 A 15 9 6.6 -10 120 L 6 20.5 L 3.5 18 L 12.5 9 A 15 9 6.6 190 230",
        "code" => "M 16 18 L 22 12 L 16 6 M 8 6 L 2 12 L 8 18",
        "square-code" => "R 3 3 21 21 2 M 10 9 L 7 12 L 10 15 M 14 9 L 17 12 L 14 15",
        "link" => "M 10 13 L 9 12 A 6.5 9.5 3.5 135 315 L 9 7 M 14 11 L 15 12 A 17.5 14.5 3.5 -45 135 L 15 17 M 8.5 15.5 L 15.5 8.5",
        "sigma" => "M 18 7 L 18 4 L 6 4 L 12 12 L 6 20 L 18 20 L 18 17",
        "superscript" => "M 4 19 L 12 11 M 12 19 L 4 11 M 16 7 L 17.2 5.4 L 18.8 5.2 L 20 6.4 L 19.6 8 L 16 12 L 20 12",
        "subscript" => "M 4 5 L 12 13 M 12 5 L 4 13 M 16 15 L 17.2 13.4 L 18.8 13.2 L 20 14.4 L 19.6 16 L 16 20 L 20 20",
        "list" => "M 8 6 L 21 6 M 8 12 L 21 12 M 8 18 L 21 18 D 3.5 6 1 D 3.5 12 1 D 3.5 18 1",
        "list-ordered" => "M 10 6 L 21 6 M 10 12 L 21 12 M 10 18 L 21 18 M 4 4 L 5 4 L 5 9 M 4 9 L 6 9 M 4 14 L 6 14 L 6 16 L 4 17 L 4 19 L 6 19",
        "list-checks" => "M 3 6 L 4.5 7.5 L 7 5 M 3 13 L 4.5 14.5 L 7 12 M 11 6 L 21 6 M 11 13 L 21 13 M 11 19 L 21 19",
        "square-check" => "R 3 3 21 21 2 M 8 12 L 11 15 L 16 9",
        "indent" => "M 3 8 L 7 12 L 3 16 M 21 12 L 11 12 M 21 6 L 11 6 M 21 18 L 11 18",
        "outdent" => "M 7 8 L 3 12 L 7 16 M 21 12 L 11 12 M 21 6 L 11 6 M 21 18 L 11 18",
        "align-justify" => "M 3 6 L 21 6 M 3 12 L 21 12 M 3 18 L 21 18",
        "align-left" => "M 3 6 L 21 6 M 3 12 L 15 12 M 3 18 L 17 18",
        "align-center" => "M 3 6 L 21 6 M 7 12 L 17 12 M 5 18 L 19 18",
        "align-right" => "M 3 6 L 21 6 M 9 12 L 21 12 M 7 18 L 21 18",
        "file-code" => "M 15 2 L 6 2 A 6 4 2 270 180 L 4 20 A 6 20 2 180 90 L 18 22 A 18 20 2 90 0 L 20 7 Z M 14 2 L 14 8 L 20 8 M 10 12 L 8 14.5 L 10 17 M 14 12 L 16 14.5 L 14 17",
        "type" => "M 4 7 L 4 4 L 20 4 L 20 7 M 9 20 L 15 20 M 12 4 L 12 20",
        "palette" => "A 12 12 10 100 -180 A 16 17 3 100 260 L 14 15 A 12 12 10 -180 -280 D 13.5 6.5 1 D 17.5 10.5 1 D 8.5 7.5 1 D 6.5 12.5 1",
        "star" => "M 12 2 L 15.1 8.3 L 22 9.3 L 17 14.1 L 18.2 21 L 12 17.8 L 5.8 21 L 7 14.1 L 2 9.3 L 8.9 8.3 Z",
        "goal" => "M 12 13 L 12 2 L 20 6 L 12 10 A 12 12 9 -100 -405 M 8 10 A 12 13 5 -140 -400",
        "lightbulb" => "M 15 14 A 12 8 6 50 -230 L 9 14 L 9 16 M 9 18 L 15 18 M 10 22 L 14 22 M 15 14 L 15 16",
        "sidebar" => "R 2 4 22 20 3 M 7 8 L 7 16",
        "eye-off" => "M 2 12 A 12 20 13 230 310 M 22 12 A 12 4 13 50 130 M 3 3 L 21 21",
        "check" => "M 20 6 L 9 17 L 4 12",
        "puzzle" => "R 4 7 18 21 2 M 9 7 A 11 5 2 180 0 M 18 12 A 20 14 2 270 450",
        "image" => "R 3 3 21 21 2 C 9 9 2 M 21 15 L 16 10 L 5 21",
        "play" => "M 6 3 L 20 12 L 6 21 Z",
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
    let flush = |path: &mut Vec<Pos2>, closed: bool| {
        if path.len() > 1 {
            let mut pts = std::mem::take(path);
            if closed {
                pts.push(pts[0]);
            }
            p.add(egui::Shape::line(pts, stroke));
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
                flush(&mut path, false);
                let (x, y) = (n(&mut i), n(&mut i));
                path.push(pt(x, y));
            }
            "L" => {
                let (x, y) = (n(&mut i), n(&mut i));
                path.push(pt(x, y));
            }
            "Z" => flush(&mut path, true),
            "A" => {
                let (cx, cy, r, a0, a1) = (n(&mut i), n(&mut i), n(&mut i), n(&mut i), n(&mut i));
                let steps = (((a1 - a0).abs() / 12.0).ceil() as usize).max(2);
                for k in 0..=steps {
                    let a = (a0 + (a1 - a0) * k as f32 / steps as f32).to_radians();
                    path.push(pt(cx + r * a.cos(), cy + r * a.sin()));
                }
            }
            "C" => {
                flush(&mut path, false);
                let (cx, cy, r) = (n(&mut i), n(&mut i), n(&mut i));
                p.circle_stroke(pt(cx, cy), r * s, stroke);
            }
            "D" => {
                flush(&mut path, false);
                let (cx, cy, r) = (n(&mut i), n(&mut i), n(&mut i));
                p.circle_filled(pt(cx, cy), (r * s).max(1.0), color);
            }
            "R" => {
                flush(&mut path, false);
                let (x0, y0, x1, y1, r) = (n(&mut i), n(&mut i), n(&mut i), n(&mut i), n(&mut i));
                p.rect_stroke(Rect::from_min_max(pt(x0, y0), pt(x1, y1)), r * s, stroke, egui::StrokeKind::Middle);
            }
            _ => {}
        }
    }
    flush(&mut path, false);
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
        let used = crate::editor::COMMANDS.iter().map(|c| c.icon).chain(["sidebar", "folder-open", "clock", "chevron-right", "more-vertical", "more-horizontal", "trash", "rotate-ccw", "scan-eye", "heading-n", "box", "text-code", "star", "goal", "lightbulb", "sticky-note", "pencil-line"]);
        for name in used {
            let s = super::script(name);
            assert_ne!(s, super::script("missing"), "{name} has no drawing");
            assert!(s.split_whitespace().all(|t| matches!(t, "M" | "L" | "Z" | "A" | "C" | "D" | "R") || t.parse::<f32>().is_ok()), "{name}");
        }
    }
}

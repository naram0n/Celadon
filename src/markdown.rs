//! Reading view: Markdown with wiki-links, tables, callouts, the Editing Toolbar's HTML marks, plugin code blocks,
//! icon shortcodes (Icon Shortcodes) and Bionic Reading.

use crate::pictures::{self, Pic, Source};
use crate::{accent, blocks, bold, graphs, icons, line, pal};
use eframe::egui::{self, Color32, FontFamily, Rect, RichText, Stroke, Vec2};
use std::ops::Range;

#[derive(Clone, Copy)]
pub struct Md {
    pub size: f32,
    /// Share of each long word that Bionic Reading bolds; None = off.
    pub bionic: Option<f32>,
    pub icons: bool,
    pub plugins: bool,
}

fn heading(t: &str) -> Option<(usize, &str)> {
    let level = t.chars().take_while(|&c| c == '#').count();
    (1..=6).contains(&level).then(|| t[level..].strip_prefix(' ')).flatten().map(|r| (level, r))
}

fn numbered(t: &str) -> Option<(&str, &str)> {
    let (num, rest) = t.split_once(". ")?;
    (!num.is_empty() && num.chars().all(|c| c.is_ascii_digit())).then_some((num, rest))
}

/// Split a note into the pieces the reading view draws one by one (byte ranges without the final line break): properties, a
/// code block, table or quote as a whole, else a single line. `front`: `text` is the start of the note. `strict`: lines of
/// plain text that follow each other form one paragraph.
pub fn blocks(text: &str, front: bool, strict: bool) -> Vec<Range<usize>> {
    let mut lines: Vec<Range<usize>> = Vec::new();
    let mut pos = 0;
    for l in text.split_inclusive('\n') {
        lines.push(pos..pos + l.trim_end_matches('\n').trim_end_matches('\r').len());
        pos += l.len();
    }
    let line = |k: usize| text[lines[k].clone()].trim_start();
    let plain = |t: &str| {
        let marked = ["```", "|", ">", "- ", "* ", "+ ", "<center>", "<p "].iter().any(|m| t.starts_with(m));
        !(t.is_empty() || marked || heading(t).is_some() || numbered(t).is_some() || matches!(t, "---" | "***" | "___"))
    };
    let mut out = Vec::new();
    let mut k = 0;
    while k < lines.len() {
        let t = line(k);
        let run = |same: &dyn Fn(&str) -> bool| (k + 1..lines.len()).take_while(|&j| same(line(j))).last().unwrap_or(k);
        let end = if t.starts_with("```") {
            (k + 1..lines.len()).find(|&j| line(j).starts_with("```")).unwrap_or(lines.len() - 1)
        } else if front && k == 0 && t.trim_end() == "---" {
            (1..lines.len()).find(|&j| line(j).trim_end() == "---").unwrap_or(0)
        } else if t.starts_with('|') {
            run(&|l| l.starts_with('|'))
        } else if t.starts_with('>') {
            run(&|l| l.starts_with('>'))
        } else if strict && plain(t) {
            run(&plain)
        } else {
            k
        };
        out.push(lines[k].start..lines[end].end);
        k = end + 1;
    }
    out
}

/// Draw `text`; a clicked wiki-link lands in `clicked`, a ticked task's line number in `toggle`.
pub fn render(ui: &mut egui::Ui, text: &str, o: &Md, clicked: &mut Option<String>, toggle: &mut Option<usize>) {
    let p = pal();
    let lines: Vec<&str> = text.lines().collect();
    let body = o.size;
    let mut k = 0;
    while k < lines.len() {
        let raw = lines[k];
        let t = raw.trim_start();
        let indent = raw[..raw.len() - t.len()].chars().map(|c| if c == '\t' { 16.0 } else { 4.0 }).sum::<f32>();
        // Fenced code: plugin blocks draw themselves, others show as code.
        if let Some(lang) = t.strip_prefix("```") {
            let lang = lang.trim().to_lowercase();
            let mut src = String::new();
            k += 1;
            while k < lines.len() && !lines[k].trim_start().starts_with("```") {
                src.push_str(lines[k]);
                src.push('\n');
                k += 1;
            }
            k += 1;
            if o.plugins && blocks::handles(&lang) {
                // Inside a quote: shown, but not changed here.
                let look = blocks::Look { id: ui.scope_id().with(("graph", k)), wide: false, edit: false, md: *o };
                blocks::show(ui, &lang, src.trim_end(), &look, clicked);
            } else if o.plugins && lang == "palette" {
                graphs::palette(ui, &p, &src);
            } else if o.plugins && lang == "vid" {
                graphs::video(ui, &p, &src);
            } else {
                egui::Frame::new().fill(p.panel).inner_margin(10.0).corner_radius(4.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(RichText::new(src.trim_end()).monospace().size(body - 2.0).color(p.text));
                });
            }
            continue;
        }
        // Tables
        if t.starts_with('|') {
            let mut rows: Vec<Vec<String>> = Vec::new();
            while k < lines.len() && lines[k].trim_start().starts_with('|') {
                let l = lines[k].trim();
                if !l.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
                    rows.push(l.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect());
                }
                k += 1;
            }
            let n = rows.iter().map(|r| r.len()).max().unwrap_or(1);
            egui::Frame::new().stroke(Stroke::new(1.0, p.border)).corner_radius(4.0).inner_margin(6.0).show(ui, |ui| {
                egui::Grid::new(("table", k)).min_col_width(60.0).spacing(Vec2::new(16.0, 6.0)).show(ui, |ui| {
                    for (ri, r) in rows.iter().enumerate() {
                        for c in 0..n {
                            ui.horizontal_wrapped(|ui| inline(ui, r.get(c).map(String::as_str).unwrap_or(""), body - 1.0, ri == 0, o, clicked));
                        }
                        ui.end_row();
                    }
                });
            });
            ui.add_space(4.0);
            continue;
        }
        // Quotes and callouts
        if t.starts_with('>') {
            let mut block = Vec::new();
            while k < lines.len() && lines[k].trim_start().starts_with('>') {
                block.push(lines[k].trim_start()[1..].trim_start());
                k += 1;
            }
            match block[0].strip_prefix("[!").and_then(|r| r.split_once(']')) {
                Some((kind, title)) => {
                    let kind = kind.trim_end_matches(['-', '+']).to_lowercase();
                    let c = match kind.as_str() {
                        "tip" | "success" | "check" | "done" => Color32::from_rgb(8, 185, 78),
                        "warning" | "caution" | "attention" => Color32::from_rgb(236, 117, 0),
                        "danger" | "error" | "bug" | "failure" => Color32::from_rgb(233, 49, 71),
                        "question" | "help" | "faq" => Color32::from_rgb(224, 172, 0),
                        "quote" | "cite" => Color32::from_gray(158),
                        _ => Color32::from_rgb(2, 122, 255),
                    };
                    egui::Frame::new().fill(c.gamma_multiply(0.12)).corner_radius(4.0).inner_margin(12.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let title = if title.trim().is_empty() { kind.clone() } else { title.trim().to_string() };
                        ui.label(RichText::new(title).font(bold(body)).color(c));
                        for l in &block[1..] {
                            ui.horizontal_wrapped(|ui| inline(ui, l, body, false, o, clicked));
                        }
                    });
                }
                None => {
                    egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 4, top: 2, bottom: 2 }).show(ui, |ui| {
                        let r = ui.vertical(|ui| {
                            for l in &block {
                                ui.horizontal_wrapped(|ui| inline(ui, l, body, false, o, clicked));
                            }
                        });
                        ui.painter().vline(r.response.rect.left() - 12.0, r.response.rect.y_range(), Stroke::new(2.0, accent()));
                    });
                }
            }
            continue;
        }
        let ln = k;
        k += 1;
        // Alignment wrappers from the toolbar's alignment menu.
        let (t, align) = align_of(t);
        if t.is_empty() {
            ui.add_space(8.0);
        } else if let Some((level, rest)) = heading(t) {
            let size = [26.0, 23.0, 20.0, 18.0, 16.0, 16.0][level - 1] * body / 16.0;
            ui.add_space(if level <= 2 { 10.0 } else { 6.0 });
            wrapped(ui, align, |ui| inline(ui, rest, size, true, o, clicked));
        } else if t == "---" || t == "***" || t == "___" {
            ui.add_space(6.0);
            line(ui, p.border);
            ui.add_space(6.0);
        } else if let Some(rest) = t.strip_prefix("- [ ] ").or(t.strip_prefix("- [x] ")).or(t.strip_prefix("- [X] ")) {
            let mut done = !t.starts_with("- [ ]");
            let tick = |ui: &mut egui::Ui| {
                if ui.checkbox(&mut done, "").changed() {
                    *toggle = Some(ln);
                }
            };
            list_item(ui, indent, tick, |ui| inline(ui, rest, body, false, o, clicked));
        } else if let Some(rest) = t.strip_prefix("- ").or(t.strip_prefix("* ")).or(t.strip_prefix("+ ")) {
            let dot = |ui: &mut egui::Ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(18.0, body * 1.3), egui::Sense::hover());
                ui.painter().circle_filled(r.left_center() + Vec2::new(4.0, 1.0), 2.5, p.muted);
            };
            list_item(ui, indent + 8.0, dot, |ui| inline(ui, rest, body, false, o, clicked));
        } else if let Some((num, rest)) = numbered(t) {
            let number = |ui: &mut egui::Ui| {
                ui.label(RichText::new(format!("{num}.  ")).size(body).color(p.muted));
            };
            list_item(ui, indent + 8.0, number, |ui| inline(ui, rest, body, false, o, clicked));
        } else {
            wrapped(ui, align, |ui| inline(ui, t, body, false, o, clicked));
        }
    }
}

/// A list line: its marker, then text that wraps beside the marker rather than under it.
fn list_item(ui: &mut egui::Ui, indent: f32, marker: impl FnOnce(&mut egui::Ui), text: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(indent);
        marker(ui);
        ui.vertical(|ui| ui.horizontal_wrapped(text));
    });
}

/// Text that wraps, optionally centred or right-aligned. egui can't align wrapped widgets, so last frame's width sets the gap.
fn wrapped(ui: &mut egui::Ui, align: egui::Align, add: impl FnOnce(&mut egui::Ui)) {
    if align == egui::Align::Min {
        ui.horizontal_wrapped(add);
        return;
    }
    let id = ui.next_auto_id().with("aligned");
    let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let gap = (ui.available_width() - last - 2.0).max(0.0) * align.to_factor();
    let mut width = 0.0;
    ui.horizontal(|ui| {
        ui.add_space(gap);
        width = ui.horizontal_wrapped(add).response.rect.width();
    });
    if (width - last).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, width));
        ui.ctx().request_repaint();
    }
}

/// `<center>…</center>` and `<p align="…">…</p>` around a whole line.
fn align_of(t: &str) -> (&str, egui::Align) {
    if let Some(r) = t.strip_prefix("<center>") {
        return (r.trim_end_matches("</center>"), egui::Align::Center);
    }
    if let Some(r) = t.strip_prefix("<p align=\"") {
        if let Some((a, rest)) = r.split_once("\">") {
            let al = match a {
                "center" => egui::Align::Center,
                "right" => egui::Align::Max,
                _ => egui::Align::Min,
            };
            return (rest.trim_end_matches("</p>"), al);
        }
    }
    (t, egui::Align::Min)
}

#[derive(Clone, Default)]
struct St {
    bold: bool,
    italic: bool,
    strike: bool,
    under: bool,
    hl: bool,
    sub: bool,
    sup: bool,
    color: Option<Color32>,
    bg: Option<Color32>,
}

enum Piece {
    Text(String, St),
    Code(String),
    Math(String),
    Link(String, String),
    /// A picture of the vault and what stands after its "|".
    Image(String, String),
    Url(String, String),
    Tag(String),
    Icon(String),
}

fn flush(buf: &mut String, out: &mut Vec<Piece>, st: &St) {
    if !buf.is_empty() {
        out.push(Piece::Text(std::mem::take(buf), st.clone()));
    }
}

/// Split one line of Markdown into styled pieces.
fn pieces(text: &str, icons_on: bool) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut st = St::default();
    let mut buf = String::new();
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        let after_space = (buf.is_empty() && out.is_empty()) || buf.ends_with(' ');
        if rest.starts_with("![[") || rest.starts_with("[[") {
            let s = if rest.starts_with('!') { 3 } else { 2 };
            if let Some(e) = rest[s..].find("]]") {
                flush(&mut buf, &mut out, &st);
                let inner = &rest[s..s + e];
                let target = inner.split('|').next().unwrap().split('#').next().unwrap().trim().to_string();
                let label = inner.split('|').nth(1).unwrap_or(inner).trim().to_string();
                out.push(if s == 3 && pictures::is_picture(&target) { Piece::Image(target, label) } else { Piece::Link(target, label) });
                rest = &rest[s + e + 2..];
                continue;
            }
        }
        if ch == '[' {
            if let Some(m) = rest.find("](") {
                if let Some(e) = rest[m + 2..].find(')') {
                    flush(&mut buf, &mut out, &st);
                    out.push(Piece::Url(rest[1..m].to_string(), rest[m + 2..m + 2 + e].to_string()));
                    rest = &rest[m + 3 + e..];
                    continue;
                }
            }
        }
        if let Some(m) = ["**", "~~", "==", "*"].into_iter().find(|m| rest.starts_with(m)) {
            let on = match m {
                "**" => st.bold,
                "~~" => st.strike,
                "==" => st.hl,
                _ => st.italic,
            };
            // A mark only counts when it closes later (or closes an open one).
            if on || rest[m.len()..].contains(m) {
                flush(&mut buf, &mut out, &st);
                match m {
                    "**" => st.bold = !on,
                    "~~" => st.strike = !on,
                    "==" => st.hl = !on,
                    _ => st.italic = !on,
                }
                rest = &rest[m.len()..];
                continue;
            }
        }
        if ch == '`' || (ch == '$' && !rest.starts_with("$$")) {
            if let Some(e) = rest[1..].find(ch) {
                flush(&mut buf, &mut out, &st);
                let inner = rest[1..1 + e].to_string();
                out.push(if ch == '`' { Piece::Code(inner) } else { Piece::Math(inner) });
                rest = &rest[e + 2..];
                continue;
            }
        }
        if ch == '<' {
            if let Some(e) = rest.find('>') {
                let tag = &rest[1..e];
                let name = tag.split_whitespace().next().unwrap_or("").to_lowercase();
                let known = ["u", "/u", "font", "/font", "span", "/span", "sub", "/sub", "sup", "/sup", "b", "/b", "i", "/i", "mark", "/mark", "br", "center", "/center", "p", "/p"];
                if known.contains(&name.as_str()) {
                    flush(&mut buf, &mut out, &st);
                    let attr = |key: &str| tag.split(key).nth(1).map(|r| r.trim_start_matches(['=', '"', ':', ' ']).split(['"', ';']).next().unwrap_or("").trim().to_string());
                    match name.as_str() {
                        "u" => st.under = true,
                        "/u" => st.under = false,
                        "b" => st.bold = true,
                        "/b" => st.bold = false,
                        "i" => st.italic = true,
                        "/i" => st.italic = false,
                        "mark" => st.hl = true,
                        "/mark" => st.hl = false,
                        "font" => st.color = attr("color").and_then(|c| graphs::color(&c)),
                        "/font" => st.color = None,
                        "span" => st.bg = attr("background").and_then(|c| graphs::color(&c)),
                        "/span" => st.bg = None,
                        "sub" => st.sub = true,
                        "/sub" => st.sub = false,
                        "sup" => st.sup = true,
                        "/sup" => st.sup = false,
                        _ => {}
                    }
                    rest = &rest[e + 1..];
                    continue;
                }
            }
        }
        if ch == '#' && after_space {
            let tag: String = rest[1..].chars().take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '/')).collect();
            if !tag.is_empty() && !tag.chars().all(|c| c.is_ascii_digit()) {
                flush(&mut buf, &mut out, &st);
                rest = &rest[1 + tag.len()..];
                out.push(Piece::Tag(tag));
                continue;
            }
        }
        if ch == ':' && icons_on {
            if let Some(e) = rest[1..].find(':') {
                let code = &rest[1..1 + e];
                if let Some(name) = code.strip_prefix("lucide-").filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_lowercase() || c == '-')) {
                    flush(&mut buf, &mut out, &st);
                    out.push(Piece::Icon(name.to_string()));
                    rest = &rest[e + 2..];
                    continue;
                }
            }
        }
        buf.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    flush(&mut buf, &mut out, &st);
    out
}

fn small_digits(s: &str, sup: bool) -> String {
    let set: Vec<char> = if sup { "⁰¹²³⁴⁵⁶⁷⁸⁹" } else { "₀₁₂₃₄₅₆₇₈₉" }.chars().collect();
    s.bytes().map(|b| set[(b - b'0') as usize]).collect()
}

fn fam(b: bool, i: bool) -> FontFamily {
    if b {
        FontFamily::Name("bold".into())
    } else if i {
        FontFamily::Name("italic".into())
    } else {
        FontFamily::Proportional
    }
}

/// An embedded picture: at its own size or the one asked for, never wider than the note. A picture that can't be shown is a link.
fn image(ui: &mut egui::Ui, target: &str, spec: &str, text: f32, clicked: &mut Option<String>) {
    let p = pal();
    let pic = match pictures::find(target) {
        Some(path) => pictures::get(ui.ctx(), Source::File(path), 2048, false),
        None => {
            ui.label(RichText::new(format!("{target} isn't in this vault")).size(text).color(p.faint));
            return;
        }
    };
    match pic {
        Pic::Ready(t) => {
            let own = t.resolution_vec2();
            let mut size = match pictures::size(spec) {
                Some((w, Some(h))) => Vec2::new(w, h),
                Some((w, None)) => Vec2::new(w, w * own.y / own.x),
                None => own,
            };
            size *= (ui.max_rect().width() / size.x).min(1.0);
            let r = ui.add(egui::Image::new((t.id(), size)));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, target));
        }
        Pic::Loading => {
            ui.label(RichText::new("Loading picture...").size(text).color(p.faint));
        }
        Pic::Failed => {
            let r = ui.add(egui::Label::new(RichText::new(target).size(text).color(accent()).underline()).sense(egui::Sense::click()));
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                *clicked = Some(target.into());
            }
        }
    }
}

/// Inline Markdown as one widget per word, so lines wrap. Bionic Reading bolds the start of plain words.
fn inline(ui: &mut egui::Ui, text: &str, size: f32, heading: bool, o: &Md, clicked: &mut Option<String>) {
    let p = pal();
    ui.spacing_mut().item_spacing.x = 0.0;
    for piece in pieces(text, o.icons) {
        match piece {
            Piece::Text(s, st) => {
                // Digits have their own small characters; other sub- and superscript text is just drawn smaller.
                let raised = st.sub || st.sup;
                let digits = raised && s.chars().all(|c| c.is_ascii_digit());
                let sz = if raised && !digits { size * 0.75 } else { size };
                let s = if digits { small_digits(&s, st.sup) } else { s };
                let style = |r: RichText, b: bool| {
                    let mut r = r.size(sz).family(fam(b || st.bold || heading, st.italic)).color(st.color.unwrap_or(p.text));
                    if st.strike {
                        r = r.strikethrough();
                    }
                    if st.under {
                        r = r.underline();
                    }
                    if st.hl {
                        r = r.background_color(Color32::from_rgba_unmultiplied(255, 208, 0, 70));
                    }
                    if let Some(bg) = st.bg {
                        r = r.background_color(bg);
                    }
                    r
                };
                // Spaces stay at the end of words, so a wrapped line doesn't start with one.
                for word in s.split_inclusive(' ') {
                    let core = word.trim_end();
                    let letters = core.chars().count();
                    if let Some(share) = o.bionic.filter(|_| !heading && !st.bold && letters > 0 && core.chars().any(|c| c.is_alphabetic())) {
                        // Bionic Reading: 1 letter of 1-3, 2 of 4, else its share rounded up.
                        let n = match letters {
                            0..=3 => 1,
                            4 => 2,
                            n => (n as f32 * share).ceil() as usize,
                        };
                        let split = core.char_indices().nth(n).map(|(b, _)| b).unwrap_or(core.len());
                        let mut job = egui::text::LayoutJob::default();
                        style(RichText::new(&word[..split]), true).append_to(&mut job, ui.style(), egui::FontSelection::Default, egui::Align::Center);
                        style(RichText::new(&word[split..]), false).append_to(&mut job, ui.style(), egui::FontSelection::Default, egui::Align::Center);
                        ui.label(job);
                    } else {
                        ui.label(style(RichText::new(word), false));
                    }
                }
            }
            Piece::Code(s) => {
                ui.label(RichText::new(s).size(size - 2.0).monospace().color(p.text).background_color(p.panel));
            }
            Piece::Math(s) => {
                ui.label(RichText::new(s).size(size).family(fam(false, true)).color(p.text));
            }
            Piece::Image(target, spec) => image(ui, &target, &spec, size, clicked),
            Piece::Link(target, label) => {
                let r = ui.add(egui::Label::new(RichText::new(label).size(size).color(accent()).underline()).sense(egui::Sense::click()));
                if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    *clicked = Some(target);
                }
            }
            Piece::Url(label, url) => {
                let r = ui.add(egui::Label::new(RichText::new(label).size(size).color(accent()).underline()).sense(egui::Sense::click()));
                if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(&url));
                }
            }
            Piece::Tag(t) => {
                ui.label(RichText::new(format!("#{t}")).size(size - 1.0).color(accent()).background_color(accent().linear_multiply(0.15)));
            }
            Piece::Icon(name) => {
                let (r, _) = ui.allocate_exact_size(Vec2::new(size + 4.0, size * 1.3), egui::Sense::hover());
                icons::paint(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(size)), &name, p.text);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_split_into_blocks() {
        let t = "---\ntags: a\n---\none\ntwo\r\n\n```x\n\n---\n```\n| a |\n| b |\n> q\n---\nend\n";
        let get = |strict| blocks(t, true, strict).into_iter().map(|r| &t[r]).collect::<Vec<_>>();
        assert_eq!(get(false), ["---\ntags: a\n---", "one", "two", "", "```x\n\n---\n```", "| a |\n| b |", "> q", "---", "end"]);
        assert_eq!(get(true)[1], "one\ntwo");
        assert_eq!(blocks("```\nopen", false, false), vec![0..8]);
        assert!(blocks("", true, false).is_empty());
    }

    #[test]
    fn inline_pieces() {
        let ps = pieces("a **b** [[N|lab]] <font color=\"#c0504d\">x</font> :lucide-star: `c` [t](http://u) 2*3", true);
        assert!(ps.iter().any(|p| matches!(p, Piece::Text(s, st) if s == "b" && st.bold)));
        assert!(ps.iter().any(|p| matches!(p, Piece::Link(t, l) if t == "N" && l == "lab")));
        assert!(ps.iter().any(|p| matches!(p, Piece::Text(s, st) if s == "x" && st.color.is_some())));
        assert!(ps.iter().any(|p| matches!(p, Piece::Icon(n) if n == "star")));
        assert!(matches!(&pieces("![[a b.png|300]]", true)[..], [Piece::Image(t, s)] if t == "a b.png" && s == "300"));
        assert!(matches!(&pieces("[[a.png]] ![[Note]]", true)[..], [Piece::Link(..), Piece::Text(..), Piece::Link(..)]));
        assert!(ps.iter().any(|p| matches!(p, Piece::Url(l, u) if l == "t" && u == "http://u")));
        assert!(ps.iter().any(|p| matches!(p, Piece::Text(s, st) if s.contains("2*3") && !st.italic)));
        assert_eq!(small_digits("12", true) + &small_digits("0", false), "¹²₀");
        assert_eq!(align_of("<center>hi</center>").0, "hi");
    }
}

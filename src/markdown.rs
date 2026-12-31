//! Reading view: Markdown with wiki-links, tables, callouts, the Editing Toolbar's HTML marks, plugin code blocks,
//! icon shortcodes (Icon Shortcodes) and Bionic Reading.

use crate::pictures::{self, Pic, Source};
use crate::marks::{self, What};
use egui::emath::GuiRounding;
use crate::{accent, blocks, bold, graphs, icons, line, math, pal, typeface};
use eframe::egui::{self, Color32, FontFamily, Pos2, Rect, RichText, Stroke, Vec2};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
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

/// A line across the page: three or more of "-", "*" or "_", and nothing else.
fn is_rule(t: &str) -> bool {
    let first = t.chars().next();
    matches!(first, Some('-' | '*' | '_')) && t.chars().filter(|c| Some(*c) == first).count() > 2 && t.chars().all(|c| Some(c) == first || c == ' ')
}

/// `$$…$$` with words after it on the same line, which makes it a part of the text: those words.
fn equation_line(t: &str) -> Option<&str> {
    let (_, words) = t.strip_prefix("$$")?.split_once("$$")?;
    Some(words).filter(|w| !w.trim().is_empty())
}

/// "12. text" or "12) text": the number with its sign, and the text.
fn numbered(t: &str) -> Option<(&str, &str)> {
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0 && (t[digits..].starts_with(". ") || t[digits..].starts_with(") "))).then(|| (&t[..=digits], &t[digits + 2..]))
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
        let marked = ["```", "$$", "|", ">", "- ", "* ", "+ ", "<center>", "<p "].iter().any(|m| t.starts_with(m));
        !(t.is_empty() || marked || heading(t).is_some() || numbered(t).is_some() || is_rule(t))
    };
    let mut out = Vec::new();
    let mut k = 0;
    while k < lines.len() {
        let t = line(k);
        let run = |same: &dyn Fn(&str) -> bool| (k + 1..lines.len()).take_while(|&j| same(line(j))).last().unwrap_or(k);
        let end = if t.starts_with("```") {
            (k + 1..lines.len()).find(|&j| line(j).starts_with("```")).unwrap_or(lines.len() - 1)
        } else if t.starts_with("$$") && !t[2..].contains("$$") {
            (k + 1..lines.len()).find(|&j| line(j).contains("$$")).unwrap_or(k)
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

/// Draw `text`; a clicked wiki-link lands in `clicked`, a clicked task's line number in `toggle`.
pub fn render(ui: &mut egui::Ui, text: &str, o: &Md, clicked: &mut Option<String>, toggle: &mut Option<(usize, Tick)>) {
    let p = pal();
    let lines: Vec<&str> = text.lines().collect();
    let body = o.size;
    let mut k = 0;
    while k < lines.len() {
        let raw = lines[k];
        let t = raw.trim_start();
        let indent = indent_of(raw);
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
                graphs::palette(ui, &p, &src, false);
            } else {
                egui::Frame::new().fill(p.panel).inner_margin(10.0).corner_radius(4.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(RichText::new(src.trim_end()).monospace().size(body - 2.0).color(p.text));
                });
            }
            continue;
        }
        // An equation on lines of its own.
        if let Some(first) = t.strip_prefix("$$").filter(|_| equation_line(t).is_none()) {
            let end = if first.contains("$$") { k } else { (k + 1..lines.len()).find(|&j| lines[j].contains("$$")).unwrap_or(k) };
            let src = [&[first], &lines[k + 1..=end]].concat().join("\n");
            let (latex, words) = src.split_once("$$").unwrap_or((&src, ""));
            k = end + 1;
            ui.add_space(4.0);
            ui.vertical_centered(|ui| math::show(ui, latex.trim(), body * 1.15, true, p.text));
            ui.add_space(4.0);
            if !words.trim().is_empty() {
                ui.horizontal_wrapped(|ui| inline(ui, words.trim(), body, false, o, clicked));
            }
            continue;
        }
        // Tables
        if t.starts_with('|') {
            let from = k;
            while k < lines.len() && lines[k].trim_start().starts_with('|') {
                k += 1;
            }
            table(ui, &lines[from..k].join("\n"), o, clicked, &mut HashMap::new(), None);
            ui.add_space(4.0);
            continue;
        }
        // Quotes and callouts
        // shortcut: 20 quotes inside each other, the rest shows as text; raise it if someone writes that.
        if t.starts_with('>') && t.chars().take_while(|c| matches!(c, '>' | ' ')).filter(|c| *c == '>').count() <= 20 {
            let from = k;
            let mut block = Vec::new();
            while k < lines.len() && lines[k].trim_start().starts_with('>') {
                let l = &lines[k].trim_start()[1..];
                block.push(l.strip_prefix(' ').unwrap_or(l));
                k += 1;
            }
            // What is inside has lists, headings and so on, like the note itself.
            let mut ticked = None;
            match block[0].trim_start().strip_prefix("[!").and_then(|r| r.split_once(']')) {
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
                        render(ui, &block[1..].join("\n"), o, clicked, &mut ticked);
                    });
                    ticked = ticked.map(|(n, what)| (n + 1, what));
                }
                None => quote(ui, |ui| {
                    // Only words: laid out as one text, as while typing.
                    let words = |l: &&str| {
                        let t = l.trim_start();
                        let other = ["```", "$$", "|", ">", "<center>", "<p "].iter().any(|m| t.starts_with(m));
                        !(other || heading(t).is_some() || list_mark(t).is_some() || is_rule(t))
                    };
                    if !(block.iter().all(words) && as_typed(ui, &lines[from..k].join("\n"), body, None, egui::Align::Min, false, o, clicked)) {
                        render(ui, &block.join("\n"), o, clicked, &mut ticked);
                    }
                }),
            }
            if let Some((n, what)) = ticked {
                *toggle = Some((from + n, what));
            }
            continue;
        }
        let ln = k;
        k += 1;
        // Alignment wrappers from the toolbar's alignment menu.
        let (t, align, justify) = align_of(t);
        if t.is_empty() {
            ui.add_space(8.0);
        } else if let Some((level, rest)) = heading(t) {
            let size = heading_size(level, body);
            ui.add_space(heading_gap(level));
            if !as_typed(ui, raw, body, None, align, justify, o, clicked) {
                wrapped(ui, align, t, |ui| inline(ui, rest, size, true, o, clicked));
            }
        } else if is_rule(t) {
            ui.add_space(6.0);
            line(ui, p.border);
            ui.add_space(6.0);
        } else if let Some((mark, len)) = list_mark(t) {
            let mut ticked = None;
            list_item(ui, indent, &mark, body, &mut ticked, |ui| {
                // (In "<center>- a</center>" the "- " is text while typing.)
                let bare = t.len() == raw.trim_start().len();
                if !(bare && as_typed(ui, raw, body, None, align, justify, o, clicked)) {
                    ui.horizontal_wrapped(|ui| inline(ui, &t[len..], body, false, o, clicked));
                }
            });
            if let Some(what) = ticked {
                *toggle = Some((ln, what));
            }
        } else if !as_typed(ui, raw, body, None, align, justify, o, clicked) {
            wrapped(ui, align, t, |ui| inline(ui, t, body, false, o, clicked));
        }
    }
}

/// Is line `n` of a table the one under the header?
pub fn is_table_rule(n: usize, line: &str) -> bool {
    n < 2 && line.contains('-') && line.trim_end().chars().all(|c| "|-: \t".contains(c))
}

/// Where the cells of a table's line start and end.
pub fn bars(line: &str) -> Vec<usize> {
    line.match_indices('|').map(|(k, _)| k).filter(|&k| !line[..k].ends_with('\\')).collect()
}

/// The cells of each row of a table, without the spaces around them (byte ranges). The line under the header is left out.
pub fn table_cells(src: &str) -> Vec<Vec<Range<usize>>> {
    let mut rows = Vec::new();
    let mut at = 0;
    for (n, line) in src.split('\n').enumerate() {
        let l = line.trim_end();
        if !is_table_rule(n, l) {
            let bars = bars(l);
            let end = Some(l.len()).filter(|&e| bars.last().is_some_and(|&b| b + 1 < e));
            let ends: Vec<usize> = bars.iter().copied().chain(end).collect();
            let cell = |w: &[usize]| {
                let raw = &l[w[0] + 1..w[1]];
                let start = at + w[0] + 1 + if raw.trim().is_empty() { raw.len().min(1) } else { raw.len() - raw.trim_start().len() };
                start..start + raw.trim().len()
            };
            rows.push(ends.windows(2).map(cell).collect());
        }
        at += line.len() + 1;
    }
    rows
}

/// Where the text of each column goes, by the ":" in the line under the header.
fn table_aligns(src: &str) -> Vec<egui::Align> {
    let side = |c: &str| match (c.trim().starts_with(':'), c.trim().ends_with(':')) {
        (true, true) => egui::Align::Center,
        (false, true) => egui::Align::Max,
        _ => egui::Align::Min,
    };
    let rule = src.lines().enumerate().find(|(n, l)| is_table_rule(*n, l));
    rule.map_or(Vec::new(), |(_, l)| l.trim().trim_matches('|').split('|').map(side).collect())
}

/// A cell as it is read and typed: "\|" is a "|" and "<br>" a new line. `cell_source` is the way back.
pub fn cell_text(raw: &str) -> String {
    ["<br>", "<br/>", "<br />"].iter().fold(raw.replace("\\|", "|"), |s, br| s.replace(br, "\n"))
}

pub fn cell_source(text: &str) -> String {
    text.replace('|', "\\|").replace('\r', "").replace('\n', "<br>")
}

/// Where a cell was drawn, where its text starts, and its row and column.
pub struct Cell {
    pub rect: Rect,
    pub text: Pos2,
    pub row: usize,
    pub col: usize,
}

/// A table. Columns are as wide as their text if there is room, else long ones wrap; words stay whole, and a table that is
/// still too wide scrolls sideways. `live`: the cell being typed in and what draws it. `known`: sizes from earlier frames.
pub fn table(ui: &mut egui::Ui, src: &str, o: &Md, clicked: &mut Option<String>, known: &mut HashMap<u64, f32>, mut live: Option<(Range<usize>, &mut dyn FnMut(&mut egui::Ui))>) -> Vec<Cell> {
    const PAD: Vec2 = Vec2::new(8.0, 5.0);
    let rows = table_cells(src);
    let n = rows.iter().map(Vec::len).max().unwrap_or(0);
    if n == 0 {
        ui.label(RichText::new(src).size(o.size).color(pal().text));
        return Vec::new();
    }
    let size = o.size - 1.0;
    let aligns = table_aligns(src);
    let align = |c: usize| aligns.get(c).copied().unwrap_or(egui::Align::Min);
    // (Measured again when a font the text asks for has loaded.)
    let fonts = typeface::loaded();
    let hash = |what: &dyn Fn(&mut std::hash::DefaultHasher)| {
        let mut h = std::hash::DefaultHasher::new();
        (size.to_bits(), o.bionic.map(f32::to_bits), o.icons, fonts).hash(&mut h);
        what(&mut h);
        h.finish()
    };
    // Each column's widest text and longest word.
    let mut cols = vec![(24.0f32, 24.0f32); n];
    for (ri, row) in rows.iter().enumerate() {
        for (r, col) in row.iter().zip(&mut cols) {
            let raw = &src[r.clone()];
            let [full, word] = [0, 1].map(|k| hash(&|h| (k, ri == 0, raw).hash(h)));
            if !(known.contains_key(&full) && known.contains_key(&word)) {
                let (a, b) = cell_width(ui, &cell_text(raw), size, ri == 0, o);
                known.insert(full, a);
                known.insert(word, b);
            }
            *col = (col.0.max(known[&full]), col.1.max(known[&word]));
        }
    }
    let room = ui.available_width() - 2.0 * PAD.x * n as f32 - 1.0;
    let (full, words) = cols.iter().fold((0.0, 0.0), |s, c| (s.0 + c.0, s.1 + c.1));
    let share = if full <= room { 1.0 } else { ((room - words) / (full - words)).max(0.0) };
    let widths: Vec<f32> = cols.iter().map(|c| c.1 + (c.0 - c.1) * share).collect();
    let total = widths.iter().sum::<f32>() + 2.0 * PAD.x * n as f32;
    let mut cells = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        let origin = ui.cursor().min;
        let clip = ui.clip_rect();
        let line = Stroke::new(1.0, pal().border);
        let least = ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(size)));
        let mut y = origin.y;
        for (ri, row) in rows.iter().enumerate() {
            let typing = live.as_ref().and_then(|(l, _)| row.iter().position(|r| r.start <= l.start && l.end <= r.end));
            let key = hash(&|h| {
                (2, ri == 0).hash(h);
                widths.iter().for_each(|w| w.to_bits().hash(h));
                row.iter().for_each(|r| src[r.clone()].hash(h));
            });
            // Rows off the screen only take up their height, which keeps long tables fast.
            let mut height = known.get(&key).copied().unwrap_or(0.0);
            if height == 0.0 || typing.is_some() || (y + height >= clip.top() && y <= clip.bottom()) {
                let finished = height;
                height = least;
                let mut x = origin.x;
                for (c, w) in widths.iter().enumerate() {
                    let text = Pos2::new(x, y) + PAD;
                    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(text, Vec2::new(*w, 10_000.0))).id_salt((ri, c)).layout(egui::Layout::top_down(align(c))));
                    match (&mut live, row.get(c)) {
                        (Some((_, edit)), Some(_)) if typing == Some(c) => edit(&mut ui),
                        (_, Some(r)) => {
                            // Lines as close as those of a text box.
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let text = cell_text(&src[r.clone()]);
                            if !as_typed(&mut ui, &text, size, Some(ri == 0), align(c), false, o, clicked) {
                                for l in text.split('\n') {
                                    let l = if l.is_empty() { " " } else { l };
                                    wrapped(&mut ui, align(c), l, |ui| inline(ui, l, size, ri == 0, o, clicked));
                                }
                            }
                        }
                        _ => {}
                    }
                    height = height.max(ui.min_rect().height());
                    cells.push(Cell { rect: Rect::from_min_size(Pos2::new(x, y), Vec2::new(w + 2.0 * PAD.x, 0.0)), text, row: ri, col: c });
                    x += w + 2.0 * PAD.x;
                }
                height += 2.0 * PAD.y;
                // (A text box is a fraction of a pixel higher.)
                if typing.is_some() && (height < finished || height - finished < 1.5) && finished > 0.0 {
                    height = finished;
                }
                let drawn = cells.len() - n;
                cells[drawn..].iter_mut().for_each(|c| c.rect.set_height(height));
                if typing.is_none() {
                    known.insert(key, height);
                }
                ui.painter().hline(origin.x..=origin.x + total, y, line);
                for x in cells[drawn..].iter().map(|c| c.rect.left()).chain([origin.x + total]) {
                    ui.painter().vline(x, y..=y + height, line);
                }
            }
            y += height;
        }
        ui.painter().hline(origin.x..=origin.x + total, y, line);
        ui.allocate_space(Vec2::new(total, y - origin.y + 1.0));
    };
    if share == 0.0 && words > room {
        egui::ScrollArea::horizontal().show(ui, draw);
    } else {
        draw(ui);
    }
    cells
}

/// How wide a cell's text is on one line, and its longest word.
// shortcut: icons and equations count as wide as their source; measure them drawn if columns get too wide.
fn cell_width(ui: &egui::Ui, text: &str, size: f32, head: bool, o: &Md) -> (f32, f32) {
    let picture = pieces(text, o.icons).iter().filter_map(|p| if let Piece::Image(_, spec) = p { Some(pictures::size(spec).map_or(240.0, |s| s.0)) } else { None }).reduce(f32::max);
    if let Some(w) = picture {
        return (w, w.min(80.0));
    }
    let galley = ui.fonts_mut(|f| f.layout_job(live_job(text, size, None, o.bionic.filter(|_| !head), Some(head))));
    let mut word = 0.0f32;
    for row in &galley.rows {
        let mut start = None;
        for g in &row.glyphs {
            if g.chr.is_whitespace() {
                start = None;
            } else {
                word = word.max(g.pos.x + g.advance_width - *start.get_or_insert(g.pos.x));
            }
        }
    }
    // (Rounding up, so nothing wraps for a fraction of a pixel. Only very long words, such as addresses, are broken.)
    let full = galley.size().x.ceil() + 2.0;
    (full, (word.ceil() + 2.0).min(240.0).min(full))
}

/// Draw `text` with the very layout it has in a text box, so no letter moves when typing starts or ends. False if it has
/// something in it that isn't text, such as a picture or an equation: `inline` draws that.
fn as_typed(ui: &mut egui::Ui, text: &str, size: f32, cell: Option<bool>, align: egui::Align, justify: bool, o: &Md, clicked: &mut Option<String>) -> bool {
    let mut links = Vec::new();
    let mut plain = String::new();
    let mut at = 0;
    for l in text.split('\n') {
        for p in pieces(l, o.icons) {
            let Piece::Text(s, _) = p else { return false };
            plain += s;
        }
        for m in marks::scan(l, 0..l.len(), o.icons) {
            let to = match m.what {
                What::Comment | What::Break => return false,
                What::Web => To::Url(&l[m.inner()]),
                What::Link(to) | What::Picture(to) => To::Url(to),
                What::Wiki(to) | What::Embed(to) => To::Note(to),
                _ => continue,
            };
            if m.inner().is_empty() {
                return false;
            }
            links.push((at + m.inner().start..at + m.inner().end, to));
        }
        at += l.len() + 1;
    }
    let mut job = live_job(text, size, None, o.bionic.filter(|_| cell != Some(true)), cell);
    job.wrap.max_width = ui.available_width();
    job.halign = align;
    job.justify = justify;
    let g = ui.fonts_mut(|f| f.layout_job(job));
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), g.size().y), egui::Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &plain));
    // (egui's text box puts it on whole pixels too.)
    let pos = egui::Align2([align, egui::Align::Min]).align_size_within_rect(g.size(), rect).intersect(rect).min.round_to_pixels(ui.pixels_per_point());
    // (Aligned text is laid out around its own zero.)
    let pos = pos - Vec2::new(g.rect.left(), 0.0);
    for (k, (link, to)) in links.into_iter().enumerate() {
        let [a, b] = [link.start, link.end].map(|b| text[..b].chars().count());
        let mut from = 0;
        // Each row it is in has a part of it.
        for (n, row) in g.rows.iter().enumerate() {
            let len = row.glyphs.len();
            let (s, e) = (a.max(from) - from, b.min(from + len).saturating_sub(from));
            from += len + row.ends_with_newline as usize;
            if s >= e {
                continue;
            }
            let area = Rect::from_x_y_ranges(row.pos.x + row.x_offset(s.into())..=row.pos.x + row.x_offset(e.into()), row.min_y()..=row.max_y()).translate(pos.to_vec2());
            let r = ui.interact(area, r.id.with((k, n)), egui::Sense::click());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &text[link.clone()]));
            follow(ui, r, to, clicked);
        }
    }
    ui.painter().galley(pos, g, pal().text);
    true
}

/// Live Preview for the text being typed in: it stays formatted, and its marks (`**`, `# `, `[[ ]]`, …) only show while
/// the cursor or an end of the selection `sel` (characters) is inside one, so the text doesn't move when it is clicked.
/// Hidden marks are still in the text. `cell`: a table cell, and whether it is in the header; it has no headings or lists.
pub fn live_job(text: &str, body: f32, sel: Option<(usize, usize)>, bionic: Option<f32>, cell: Option<bool>) -> egui::text::LayoutJob {
    #[derive(Clone, Copy, PartialEq)]
    struct S<'a> {
        st: St<'a>,
        size: f32,
        /// The color of a mark that shows, or of a tag.
        tint: Option<Color32>,
        hide: bool,
        /// More space around the line this ends.
        gap: f32,
        /// How much larger than the text around it the line's largest text is.
        larger: f32,
    }
    let p = pal();
    let byte = |c: usize| text.char_indices().nth(c).map_or(text.len(), |(b, _)| b);
    let (sa, sb) = sel.map_or((usize::MAX, 0), |(a, b)| (byte(a), byte(b)));
    let within = |r: Range<usize>| sa > r.start && sa < r.end || sb > r.start && sb < r.end;
    let words = if cell.is_some() { 0..text.len() } else { inner(text) };
    let alone = cell.is_none() && !text.contains('\n');
    let quoted = is_quote(text);
    // In a code block, or an equation of several lines.
    let mut raw: Option<&str> = None;
    let mut st = vec![S { st: St { bold: cell == Some(true), ..Default::default() }, size: body, tint: None, hide: false, gap: 0.0, larger: 0.0 }; text.len()];
    // A mark: hidden, or faint while the cursor is at it.
    let mark = |st: &mut [S], r: Range<usize>, show: bool| st[r].iter_mut().for_each(|s| if show { s.tint = Some(p.faint) } else { s.hide = true });
    let mut ls = 0;
    for line in text.split('\n') {
        let le = ls + line.len();
        let t = line.trim_start();
        let mut at = le - t.len();
        // Lines in one text box are as far apart as pieces are.
        let fence = cell.is_none() && t.starts_with("```") && raw != Some("$$");
        if cell.is_none() && le < text.len() && raw.is_none() && !fence && !t.starts_with('|') {
            // (On the last letter: egui has no place for it on the line break, except in an empty line.)
            let last = line.char_indices().next_back().map_or(le, |(k, _)| ls + k);
            st[last].gap = 4.0 + heading(text[le + 1..].trim_start()).map_or(0.0, |h| heading_gap(h.0));
        }
        if fence {
            raw = if raw.is_some() { None } else { Some("```") };
        } else if raw == Some("$$") {
            raw = raw.filter(|_| !t.contains("$$"));
        } else if raw.is_none() && cell.is_none() && t.starts_with("$$") && equation_line(t).is_none() {
            raw = Some("$$").filter(|_| !t[2..].contains("$$"));
        } else if raw.is_none() {
            let title = if alone { align_of(t).0 } else { t };
            if cell.is_some() {
                at = ls;
            } else if let Some((level, rest)) = heading(title) {
                let size = heading_size(level, body);
                st[ls..le].iter_mut().for_each(|s| (s.size, s.st.bold) = (size, true));
                let end = if alone { words.start } else { at + t.len() - rest.len() };
                mark(&mut st, at..end, !alone && sa <= le && sb >= ls);
                at = end;
            } else if t.starts_with('>') {
                // The bar beside a quote stands for its marks, unless the cursor is before or in one.
                let end = at + if t.starts_with("> ") { 2 } else { 1 };
                mark(&mut st, at..end, !quoted || sa >= ls && sa < end);
                at = end;
            } else if let Some((_, n)) = list_mark(t) {
                mark(&mut st, at..at + n, true);
                at += n;
            }
            if alone && words.start > 0 {
                // Drawn beside the text.
                mark(&mut st, 0..words.start, false);
                mark(&mut st, words.end..text.len(), false);
                at = at.max(words.start);
            }
            let stop = if alone { words.end.max(at) } else { le };
            if cell.is_some() || !t.starts_with('|') {
                for m in marks::scan(text, at..stop, false) {
                    let (open, inner, close) = (m.open.clone(), m.inner(), m.close.clone());
                    let whole = open.start..close.end;
                    let (first, last) = match m.what {
                        What::Wiki(_) | What::Embed(_) => (within(whole.clone()), within(whole)),
                        // The address of a link shows while the cursor is in it.
                        What::Link(_) | What::Picture(_) => (within(close.clone()), within(close.clone())),
                        What::Escape => (sa <= whole.end && sb >= whole.start, false),
                        What::Math | What::Comment | What::Break => (true, true),
                        // Not closed (yet): shown right after it is typed.
                        _ if close.is_empty() && m.what != What::Stray => (within(open.clone()) || sa == open.end, false),
                        _ => (within(open.clone()), within(close.clone())),
                    };
                    mark(&mut st, open, first);
                    mark(&mut st, close, last);
                    for s in &mut st[inner] {
                        s.st.add(m.what);
                        match m.what {
                            What::Comment => s.tint = Some(p.faint),
                            What::Web => s.st.link = Some(To::Url(&text[m.inner()])),
                            _ => {}
                        }
                    }
                }
            }
        }
        // A line of only hidden marks is as high as others.
        if le > ls && st[ls..le].iter().all(|s| s.hide) {
            st[ls..le].iter_mut().for_each(|s| s.gap = s.gap.max(0.01));
        }
        let size = |s: &S| s.st.look.size.unwrap_or(s.size);
        let largest = st[ls..le].iter().map(size).fold(0.0, f32::max);
        st[ls..le].iter_mut().filter(|s| s.st.sub || s.st.sup).for_each(|s| s.larger = largest - size(s));
        ls = le + 1;
    }
    // Bionic Reading, as in the formatted text: the start of each plain word is bold.
    if let Some(share) = bionic {
        let plain = |s: &S| !s.st.bold && !s.st.code && !s.st.tag && !s.hide && s.tint.is_none() && s.st.link.is_none();
        let mut b = 0;
        while let Some(c) = text[b..].chars().next() {
            if c.is_whitespace() || !plain(&st[b]) {
                b += c.len_utf8();
                continue;
            }
            // A word ends at a space or where its style changes, like the formatted text's pieces.
            let first = st[b];
            let starts: Vec<usize> = text[b..].char_indices().map(|(k, _)| b + k).take_while(|&k| !text[k..].starts_with(char::is_whitespace) && st[k] == first).collect();
            let end = starts.last().map_or(b, |&k| k + text[k..].chars().next().map_or(1, char::len_utf8));
            if text[b..end].chars().any(char::is_alphabetic) {
                // 1 letter of 1-3, 2 of 4, else its share rounded up.
                let n = match starts.len() {
                    0..=3 => 1,
                    4 => 2,
                    n => (n as f32 * share).ceil() as usize,
                };
                let cut = starts.get(n).copied().unwrap_or(end);
                st[b..cut].iter_mut().for_each(|s| s.st.bold = true);
            }
            b = end;
        }
    }
    let mut job = egui::text::LayoutJob::default();
    if text.is_empty() {
        // Still a line as tall as the text, to type in.
        job.append("", 0.0, egui::TextFormat { font_id: egui::FontId::proportional(body), color: p.text, ..Default::default() });
        return job;
    }
    let mut add = |run: &str, s: S| {
        let mut f = format(&s.st, s.size);
        if let Some(c) = s.tint {
            f.color = c;
        }
        if s.hide {
            // Long marks such as a font's would leave a gap at size 1.
            f = egui::TextFormat { font_id: egui::FontId::proportional(0.02), color: Color32::TRANSPARENT, valign: egui::Align::Center, ..Default::default() };
        }
        if s.larger > 0.0 && !s.hide {
            // Above and below the words beside it, not at the edges of a line that is high for another word.
            f.line_height = Some((f.font_id.size + s.larger) * 1.33);
        }
        if s.gap > 0.0 {
            f.line_height = Some((s.size * 1.33).round() + s.gap);
        }
        job.append(run, 0.0, f);
    };
    let mut start = 0;
    for (b, _) in text.char_indices().skip(1).chain([(text.len(), ' ')]) {
        if b == text.len() || st[b] != st[start] {
            add(&text[start..b], st[start]);
            start = b;
        }
    }
    job
}

fn heading_size(level: usize, body: f32) -> f32 {
    [26.0, 23.0, 20.0, 18.0, 16.0, 16.0][level - 1] * body / 16.0
}

/// The space above a heading.
fn heading_gap(level: usize) -> f32 {
    if level <= 2 { 10.0 } else { 6.0 }
}

/// What was clicked at a task: its box, or the trash can beside it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tick {
    Flip,
    Remove,
}

enum Mark<'a> {
    Task(bool),
    Dot,
    Number(&'a str),
}

/// A task's line, done or not done the other way round.
pub fn flip_task(line: &str) -> String {
    let Some(k) = ["[ ] ", "[x] ", "[X] "].iter().filter_map(|b| line.find(b)).min() else { return line.into() };
    format!("{}{}{}", &line[..k], if line[k..].starts_with("[ ]") { "[x]" } else { "[ ]" }, &line[k + 3..])
}

/// What a list line starts with, and its length in the text.
fn list_mark(t: &str) -> Option<(Mark<'_>, usize)> {
    if let Some(r) = t.strip_prefix(['-', '*', '+']).and_then(|r| r.strip_prefix(' ')) {
        let task = ["[ ] ", "[x] ", "[X] "].iter().any(|b| r.starts_with(b));
        Some(if task { (Mark::Task(!r.starts_with("[ ]")), 6) } else { (Mark::Dot, 2) })
    } else {
        numbered(t).map(|(n, rest)| (Mark::Number(n), t.len() - rest.len()))
    }
}

/// A task's box, as large as the text and level with it. At a done one the mouse brings up a trash can, in the margin.
fn task_box(ui: &mut egui::Ui, done: bool, body: f32) -> Option<Tick> {
    let row = ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(body)));
    let size = (body * 1.15).round();
    let (r, _) = ui.allocate_exact_size(Vec2::new(size + 8.0, row), egui::Sense::hover());
    // (The middle of the letters is a little under the middle of their line.)
    let at = Rect::from_center_size(Pos2::new(r.left() + size / 2.0, r.top() + row * 0.55), Vec2::splat(size));
    // (Their own ui: the line stays as high as it is.)
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(at).id_salt("task"));
    let spacing = inside.spacing_mut();
    (spacing.icon_width, spacing.icon_width_inner, spacing.interact_size) = (size, size * 0.6, Vec2::splat(size));
    let mut ticked = inside.put(at, egui::Checkbox::without_text(&mut done.clone())).changed().then_some(Tick::Flip);
    let can = Rect::from_center_size(at.center() - Vec2::new(size + 7.0, 0.0), Vec2::splat(size + 4.0));
    let near = |q: Pos2| can.union(at).expand(2.0).contains(q) && ui.clip_rect().contains(q) && ui.ctx().layer_id_at(q) == Some(ui.layer_id());
    if done && ui.ctx().pointer_latest_pos().is_some_and(near) {
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(can).id_salt("task-trash"));
        inside.painter().rect_filled(can, 4.0, pal().panel);
        if icons::button(&mut inside, "trash", "Remove this to-do", can.width(), pal().text, pal().hover, false).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            ticked = Some(Tick::Remove);
        }
    }
    ticked
}

/// A list line: its marker, then text that wraps beside the marker rather than under it.
fn list_item<R>(ui: &mut egui::Ui, indent: f32, mark: &Mark, body: f32, ticked: &mut Option<Tick>, text: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = pal();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(if let Mark::Task(_) = mark { indent } else { indent + 8.0 });
        match mark {
            Mark::Task(done) => *ticked = task_box(ui, *done, body),
            Mark::Dot => {
                let (r, _) = ui.allocate_exact_size(Vec2::new(18.0, body * 1.3), egui::Sense::hover());
                ui.painter().circle_filled(r.left_center() + Vec2::new(4.0, 1.0), 2.5, p.muted);
            }
            Mark::Number(n) => _ = ui.label(RichText::new(format!("{n}  ")).size(body).color(p.muted)),
        }
        ui.vertical(text).inner
    })
    .inner
}

fn quote<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let frame = egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 4, top: 2, bottom: 2 });
    let r = frame.show(ui, |ui| ui.vertical(add)).inner;
    ui.painter().vline(r.response.rect.left() - 12.0, r.response.rect.y_range(), Stroke::new(2.0, accent()));
    r.inner
}

fn indent_of(raw: &str) -> f32 {
    raw.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 16.0 } else { 4.0 }).sum()
}

/// A quote and nothing else (callouts look different).
fn is_quote(text: &str) -> bool {
    !text.trim_start().starts_with("> [!") && !text.is_empty() && text.lines().all(|l| l.trim_start().starts_with('>'))
}

/// Byte `at`, or the end of the quote mark it is before or in: a click at the start of a line means its first word.
pub fn past_quote(text: &str, at: usize) -> usize {
    let ls = text[..at].rfind('\n').map_or(0, |k| k + 1);
    let line = text[ls..].split('\n').next().unwrap_or("");
    let words = line.trim_start().strip_prefix('>').map_or(line, str::trim_start);
    if is_quote(text) { at.max(ls + line.len() - words.len()) } else { at }
}

/// The part of a one-line piece that is typed in: without the marks at its ends, which are drawn (or done) by `framed`.
pub fn inner(text: &str) -> Range<usize> {
    if text.contains('\n') || text.trim_start().starts_with("> [!") {
        return 0..text.len();
    }
    let t = text.trim_start();
    let at = text.len() - t.len();
    if let Some(r) = t.strip_prefix('>') {
        return text.len() - r.trim_start().len()..text.len();
    }
    if let Some((_, n)) = list_mark(t) {
        return at + n..text.len();
    }
    let (words, ..) = align_of(t);
    // (`words` is a part of `text`.)
    let start = if words.len() < t.len() { words.as_ptr() as usize - text.as_ptr() as usize } else { 0 };
    let head = heading(words).map_or(0, |(_, rest)| if start == 0 { at } else { 0 } + words.len() - rest.len());
    let end = if words.len() < t.len() { start + words.len() } else { text.len() };
    (start + head).min(end)..end
}

/// Draws `add`, the text box for piece `text`, exactly where `render` puts its words: same marker, indent and space around
/// it. So nothing moves when typing starts or ends.
pub fn framed<R>(ui: &mut egui::Ui, text: &str, body: f32, ticked: &mut Option<Tick>, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let t = text.trim_start();
    if is_quote(text) {
        return quote(ui, add);
    }
    if text.contains('\n') {
        if let Some((level, _)) = heading(t) {
            ui.add_space(heading_gap(level));
        }
        return add(ui);
    }
    if let Some((mark, _)) = list_mark(t) {
        return list_item(ui, indent_of(text), &mark, body, ticked, add);
    }
    if let Some((level, _)) = heading(align_of(t).0) {
        ui.add_space(heading_gap(level));
        // Its level, in the margin.
        let at = ui.cursor().min + Vec2::new(-6.0, heading_size(level, body) * 0.67);
        ui.painter().text(at, egui::Align2::RIGHT_CENTER, "#".repeat(level), egui::FontId::proportional(body * 0.8), pal().faint);
    }
    add(ui)
}

/// Text that wraps, optionally centred or right-aligned. egui can't align wrapped widgets, so they are
/// measured with the whole width once, and that width sets the gap from then on.
fn wrapped(ui: &mut egui::Ui, align: egui::Align, text: &str, add: impl FnOnce(&mut egui::Ui)) {
    if align == egui::Align::Min {
        ui.horizontal_wrapped(add);
        return;
    }
    let id = ui.next_auto_id().with((text, ui.available_width() as i32));
    let last: Option<f32> = ui.data(|d| d.get_temp(id));
    let gap = last.map_or(0.0, |w| (ui.available_width() - w - 0.5).max(0.0) * align.to_factor());
    let mut width = 0.0;
    // (Not `horizontal`: in a right-aligned table cell that starts at the right.)
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.add_space(gap);
        width = ui.horizontal_wrapped(add).response.rect.width();
    });
    match last {
        None => {
            ui.data_mut(|d| d.insert_temp(id, width));
            ui.ctx().request_discard("aligned text was measured");
        }
        // Other fonts or text size: measure again.
        Some(w) if (width - w).abs() > 0.5 => {
            ui.data_mut(|d| d.remove::<f32>(id));
            ui.ctx().request_repaint();
        }
        _ => {}
    }
}

/// `<center>…</center>` and `<p align="…" dir="…">…</p>` around a whole line: the text, where it goes, and if both edges are straight.
// shortcut: right-to-left text goes to the right, but its words are not put in order for Arabic or Hebrew (egui can't do that yet).
pub fn align_of(t: &str) -> (&str, egui::Align, bool) {
    if let Some(r) = t.strip_prefix("<center>") {
        return (r.trim_end_matches("</center>"), egui::Align::Center, false);
    }
    let Some((tag, rest)) = t.strip_prefix("<p ").and_then(|r| r.split_once('>')) else { return (t, egui::Align::Min, false) };
    let align = tag.split("align=\"").nth(1).and_then(|a| a.split('"').next());
    let al = match align {
        Some("center") => egui::Align::Center,
        Some("right") => egui::Align::Max,
        None if tag.contains("dir=\"rtl\"") => egui::Align::Max,
        _ => egui::Align::Min,
    };
    (rest.trim_end_matches("</p>"), al, align == Some("justify"))
}

/// What a `<font>`, `<span>` or `<u>` tag says about its text.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Look<'a> {
    color: Option<Color32>,
    bg: Option<Color32>,
    face: Option<&'a str>,
    size: Option<f32>,
}

fn look(tag: &str) -> Look<'_> {
    let mut out = Look::default();
    let mut rest = tag;
    while let Some((before, after)) = rest.split_once('=') {
        let key = before.rsplit(' ').next().unwrap_or("").trim();
        let q = after.chars().next().filter(|c| matches!(c, '"' | '\''));
        let (value, more) = match q {
            Some(q) => after[1..].split_once(q).unwrap_or((&after[1..], "")),
            None => after.split_once(' ').unwrap_or((after, "")),
        };
        rest = more;
        let parts: Vec<(&str, &str)> = if key == "style" { value.split(';').filter_map(|d| d.split_once(':')).collect() } else { vec![(key, value)] };
        for (k, v) in parts {
            let v = v.trim();
            match k.trim() {
                "color" => out.color = graphs::color(v),
                "background" | "background-color" => out.bg = graphs::color(v),
                "face" | "font-family" => out.face = v.split(',').next().map(|f| f.trim_matches(['\'', '"', ' '])).filter(|f| !f.is_empty()),
                "font-size" => {
                    let points = if v.ends_with("pt") { 4.0 / 3.0 } else { 1.0 };
                    out.size = v.trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse::<f32>().ok().filter(|n| n.is_finite() && !v.ends_with("em")).map(|n| (n * points).clamp(4.0, 200.0));
                }
                _ => {}
            }
        }
    }
    out
}

/// Where a link goes.
#[derive(Clone, Copy, PartialEq, Debug)]
enum To<'a> {
    /// A note or file, by its name.
    Note(&'a str),
    /// What stands between the brackets of `[label](address)`, or an address on its own.
    Url(&'a str),
}

/// How some text looks.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct St<'a> {
    bold: bool,
    italic: bool,
    strike: bool,
    under: bool,
    hl: bool,
    sub: bool,
    sup: bool,
    code: bool,
    key: bool,
    tag: bool,
    look: Look<'a>,
    link: Option<To<'a>>,
}

impl<'a> St<'a> {
    /// The same inside such a mark.
    fn add(&mut self, what: What<'a>) {
        match what {
            What::Bold => self.bold = true,
            What::Italic => self.italic = true,
            What::Strike => self.strike = true,
            What::Highlight => self.hl = true,
            What::Under => self.under = true,
            What::Sub => (self.sub, self.sup) = (true, false),
            What::Sup => (self.sub, self.sup) = (false, true),
            What::Key => self.key = true,
            What::Code => self.code = true,
            What::Tag => self.tag = true,
            What::Look(tag) => {
                let l = look(tag);
                self.look = Look { color: l.color.or(self.look.color), bg: l.bg.or(self.look.bg), face: l.face.or(self.look.face), size: l.size.or(self.look.size) };
            }
            What::Link(to) => self.link = Some(To::Url(to)),
            // (One in a link's label goes where that goes.)
            What::Picture(to) => self.link = self.link.or(Some(To::Url(to))),
            What::Wiki(to) | What::Embed(to) => self.link = Some(To::Note(to)),
            _ => {}
        }
    }

    /// The background, and the color of what is on it.
    fn colors(&self) -> (Option<Color32>, Color32) {
        let p = pal();
        // (Not see-through: where the backgrounds of two words meet, a line would show.)
        let bg = self.look.bg.or(self.hl.then(|| graphs::mix(p.bg, Color32::from_rgb(255, 208, 0), 0.27))).or(self.key.then_some(p.hover)).or(self.code.then_some(p.panel)).or(self.tag.then(|| graphs::mix(p.bg, accent(), 0.15)));
        let color = match self.look {
            // Readable on any color the text was marked with.
            Look { bg: Some(b), color: None, .. } => graphs::contrast(b),
            _ if self.link.is_some() || self.tag => accent(),
            l => l.color.unwrap_or(p.text),
        };
        (bg, color)
    }
}

/// The way `st` looks in text of `size`; the same for finished text and text being typed in.
fn format(st: &St, size: f32) -> egui::TextFormat {
    let (bg, color) = st.colors();
    let size = st.look.size.unwrap_or(size) * if st.sub || st.sup { 0.75 } else { 1.0 } - if st.tag { 1.0 } else { 0.0 };
    let font_id = if st.code {
        egui::FontId::monospace(size - 2.0)
    } else {
        egui::FontId::new(size, st.look.face.map_or_else(|| fam(st.bold, st.italic), |f| typeface::family(f, st.bold, st.italic)))
    };
    let line = |on: bool| if on { Stroke::new(1.0, color) } else { Stroke::NONE };
    egui::TextFormat {
        font_id,
        color,
        background: bg.unwrap_or(Color32::TRANSPARENT),
        underline: line(st.under || st.link.is_some()),
        strikethrough: line(st.strike),
        valign: if st.sub { egui::Align::BOTTOM } else if st.sup { egui::Align::TOP } else { egui::Align::Center },
        ..Default::default()
    }
}

#[derive(Debug)]
enum Piece<'a> {
    Text(&'a str, St<'a>),
    Math(&'a str, St<'a>),
    /// A picture of the vault and what stands after its "|".
    Image(String, &'a str),
    Icon(&'a str),
    Break,
}

/// Split one line of Markdown into styled pieces.
fn pieces(text: &str, icons_on: bool) -> Vec<Piece<'_>> {
    fn walk<'a>(text: &'a str, r: Range<usize>, marks: &mut std::iter::Peekable<std::vec::IntoIter<marks::Mark<'a>>>, st: St<'a>, out: &mut Vec<Piece<'a>>) {
        let mut at = r.start;
        let plain = |r: Range<usize>, out: &mut Vec<Piece<'a>>| if !r.is_empty() { out.push(Piece::Text(&text[r], st)) };
        while let Some(m) = marks.next_if(|m| m.open.start < r.end) {
            plain(at..m.open.start, out);
            at = m.close.end;
            let inner = &text[m.inner()];
            let mut st = st;
            st.add(m.what);
            match m.what {
                What::Embed(file) if pictures::is_picture(file) => out.push(Piece::Image(file.into(), inner)),
                What::Picture(url) if link_path(url).is_some_and(|p| pictures::is_picture(&p)) => out.push(Piece::Image(link_path(url).unwrap(), inner.rsplit('|').next().unwrap())),
                What::Link(url) | What::Picture(url) if inner.is_empty() => out.push(Piece::Text(url, st)),
                What::Web => out.push(Piece::Text(inner, St { link: Some(To::Url(inner)), ..st })),
                What::Math => out.push(Piece::Math(inner.trim(), st)),
                What::Icon => out.push(Piece::Icon(inner)),
                What::Break => out.push(Piece::Break),
                What::Comment | What::Stray => {}
                What::Code | What::Tag | What::Wiki(_) | What::Embed(_) | What::Picture(_) | What::Escape => plain_piece(inner, st, out),
                _ => walk(text, m.inner(), marks, st, out),
            }
        }
        plain(at..r.end, out);
    }
    fn plain_piece<'a>(s: &'a str, st: St<'a>, out: &mut Vec<Piece<'a>>) {
        if !s.is_empty() {
            out.push(Piece::Text(s, st));
        }
    }
    let mut out = Vec::new();
    walk(text, 0..text.len(), &mut marks::scan(text, 0..text.len(), icons_on).into_iter().peekable(), St::default(), &mut out);
    out
}

/// The note or file of the vault an address means; None for something on the web.
pub fn link_path(url: &str) -> Option<String> {
    let url = bare(url);
    let scheme = url.split_once(':').is_some_and(|(s, _)| s.len() > 1 && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)));
    if scheme || url.starts_with("www.") {
        return None;
    }
    Some(plain(url.split('#').next().unwrap()))
}

/// An address without the title after it and the "<>" around it.
fn bare(url: &str) -> &str {
    url.split(" \"").next().unwrap().trim().trim_start_matches('<').trim_end_matches('>')
}

/// "%20" and the like as the characters they stand for.
fn plain(s: &str) -> String {
    let (mut out, mut k) = (Vec::new(), 0);
    while k < s.len() {
        let code = s.as_bytes()[k..].strip_prefix(b"%").and_then(|r| u8::from_str_radix(std::str::from_utf8(r.get(..2)?).ok()?, 16).ok());
        out.push(code.unwrap_or(s.as_bytes()[k]));
        k += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

pub fn fam(b: bool, i: bool) -> FontFamily {
    match (b, i) {
        (true, true) => FontFamily::Name("bold italic".into()),
        (true, false) => FontFamily::Name("bold".into()),
        (false, true) => FontFamily::Name("italic".into()),
        _ => FontFamily::Proportional,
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
    let pieces = pieces(text, o.icons);
    // Rows as high as the tallest thing in them from the start, so small and large text share a middle line.
    let line = |ui: &egui::Ui, font: egui::FontId| ui.fonts_mut(|f| f.row_height(&font));
    let tall = pieces.iter().map(|p| match p {
        Piece::Text(_, st) => line(ui, format(st, size).font_id),
        Piece::Math(s, st) => math::height(ui, s, st.look.size.unwrap_or(size)),
        _ => 0.0,
    });
    let tall = tall.fold(line(ui, egui::FontId::proportional(size)), f32::max);
    if tall > ui.cursor().height() {
        ui.set_row_height(tall);
    }
    for piece in pieces {
        match piece {
            Piece::Text(s, mut st) => {
                st.bold |= heading;
                if st.link.is_some() || st.code || st.tag || st.sub || st.sup {
                    text_piece(ui, s, &st, size, clicked);
                    continue;
                }
                // Spaces stay at the end of words, so a wrapped line doesn't start with one.
                for word in s.split_inclusive(' ') {
                    let core = word.trim_end();
                    let letters = core.chars().count();
                    let mut job = egui::text::LayoutJob::default();
                    let mut split = 0;
                    if let Some(share) = o.bionic.filter(|_| !st.bold && letters > 0 && core.chars().any(|c| c.is_alphabetic())) {
                        // Bionic Reading: 1 letter of 1-3, 2 of 4, else its share rounded up.
                        let n = match letters {
                            0..=3 => 1,
                            4 => 2,
                            n => (n as f32 * share).ceil() as usize,
                        };
                        split = core.char_indices().nth(n).map_or(core.len(), |(b, _)| b);
                        job.append(&word[..split], 0.0, format(&St { bold: true, ..st }, size));
                    }
                    job.append(&word[split..], 0.0, format(&st, size));
                    ui.label(job);
                }
            }
            Piece::Math(s, st) => {
                // Drawn first, so the background is known to be needed before its size is.
                let below = ui.painter().add(egui::Shape::Noop);
                let (bg, color) = st.colors();
                let r = math::show(ui, s, st.look.size.unwrap_or(size), false, color).rect;
                if let Some(bg) = bg {
                    ui.painter().set(below, egui::Shape::rect_filled(r, 0.0, bg));
                }
                for (on, y) in [(st.strike, r.center().y), (st.under, r.bottom() - 1.0)] {
                    if on {
                        ui.painter().hline(r.x_range(), y, Stroke::new(1.0, color));
                    }
                }
            }
            Piece::Image(target, spec) => image(ui, &target, spec, size, clicked),
            Piece::Icon(name) => {
                let (r, _) = ui.allocate_exact_size(Vec2::new(size + 4.0, size * 1.3), egui::Sense::hover());
                icons::paint(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(size)), name, p.text);
            }
            Piece::Break => ui.end_row(),
        }
    }
}

/// Text that is one widget: links, code, and what is above or below the line.
fn text_piece(ui: &mut egui::Ui, s: &str, st: &St, size: f32, clicked: &mut Option<String>) {
    let sense = if st.link.is_some() { egui::Sense::click() } else { egui::Sense::hover() };
    let job = egui::text::LayoutJob::single_section(s.into(), format(st, size));
    let r = if st.sub || st.sup {
        // As high as the text beside it, and at the top or bottom of that.
        let line = ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(st.look.size.unwrap_or(size))));
        let g = ui.fonts_mut(|f| f.layout_job(job));
        let (rect, r) = ui.allocate_exact_size(Vec2::new(g.size().x, line.max(g.size().y)), sense);
        let y = if st.sup { rect.top() } else { rect.bottom() - g.size().y };
        ui.painter().galley(Pos2::new(rect.left(), y), g, pal().text);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, s));
        r
    } else if st.link.is_some() {
        ui.add(egui::Label::new(job).sense(sense))
    } else {
        ui.label(job)
    };
    if let Some(to) = st.link {
        follow(ui, r, to, clicked);
    }
}

/// Go where a link goes when it is clicked.
fn follow(ui: &egui::Ui, r: egui::Response, to: To, clicked: &mut Option<String>) {
    if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        match to {
            To::Note(n) => *clicked = Some(n.into()),
            To::Url(u) => match link_path(u) {
                Some(path) => *clicked = Some(path),
                None => ui.ctx().open_url(egui::OpenUrl::new_tab(bare(u))),
            },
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
        assert_eq!(blocks("$$\nx\n$$\n$$y$$\n$$ open", false, false), vec![0..7, 8..13, 14..21]);
    }

    #[test]
    fn live_preview_hides_marks_away_from_the_cursor() {
        // A number just typed, with nothing after it yet.
        for t in ["1. ", "12) ", "### Head\n1. "] {
            assert_eq!(live_job(t, 16.0, None, None, None).text, t);
        }
        // The text of each section that is drawn (not hidden).
        let shown = |t: &str, sel| {
            let job = live_job(t, 16.0, sel, None, None);
            job.sections.iter().filter(|s| s.format.color != Color32::TRANSPARENT).map(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0]).collect::<String>()
        };
        let t = "# Title\nsome **bold** and [[Note|label]] `x`";
        assert_eq!(shown(t, None), "Title\nsome bold and label x");
        // Several lines: the cursor's line shows its "# ". Other marks only show with the cursor inside them.
        assert_eq!(shown(t, Some((2, 2))), "# Title\nsome bold and label x");
        assert_eq!(shown(t, Some((15, 15))), "Title\nsome bold and label x");
        assert_eq!(shown(t, Some((14, 14))), "Title\nsome **bold and label x");
        assert_eq!(shown("## some", Some((1, 1))), "some");
        let job = live_job(t, 16.0, None, None, None);
        let bold = job.sections.iter().find(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0] == "bold").unwrap();
        assert_eq!(bold.format.font_id.family, FontFamily::Name("bold".into()));
        assert!(live_job("", 16.0, None, None, None).sections.len() == 1);
        let t = "<p align=\"right\">a <u>b<u>c</u></u> $x*y*z$</p>";
        assert_eq!(shown(t, Some((18, 18))), "a bc $x*y*z$");
        assert_eq!(shown(t, Some((3, 3))), "a bc $x*y*z$");
        // Bionic Reading stays while typing: "reading" (7 letters, share 0.5) gets 4 bold, "go" 1; bold text is left alone.
        let job = live_job("reading go **all**", 16.0, None, Some(0.5), None);
        let bolded: Vec<&str> = job.sections.iter().filter(|s| s.format.font_id.family == FontFamily::Name("bold".into())).map(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0]).collect();
        assert_eq!(bolded, ["read", "g", "all"]);
    }

    /// Clicking into a line and out of it moves nothing: its text box is as high as the finished text, and so is the one
    /// for several lines.
    #[test]
    fn typing_moves_nothing() {
        let ctx = egui::Context::default();
        crate::fonts(&ctx);
        let long = "words that go on and on until the line is full and must wrap to the next one, twice if that can be managed at all, so more words";
        for t in ["one", long, "# Head", "## Head", "#### Head", "- item", &format!("- {long}"), "    - deep", "- [ ] task", &format!("12. {long}"), "> quote", "a **b** [[N|c]] `d` *e*", "<center># Mid</center>", "a\nb\nc", "a\n## Head\nb", "> a\n> b", "a <span style=\"font-size:28px\">big</span> b"] {
            for bionic in [None, Some(0.5)] {
                let mut h = [0.0f32; 2];
                let mut words = [Rect::NOTHING; 2];
                for _ in 0..4 {
                    let (mut top, mut middle) = (0, 0);
                    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                        crate::style(ui.ctx());
                        let o = Md { size: 16.0, bionic, icons: true, plugins: true };
                        let shapes = |ui: &egui::Ui| ui.ctx().graphics(|g| g.get(ui.layer_id()).map_or(0, |l| l.all_entries().count()));
                        top = shapes(ui);
                        h[0] = ui.scope(|ui| { ui.set_width(700.0); render(ui, t, &o, &mut None, &mut None) }).response.rect.height();
                        let edit = |ui: &mut egui::Ui| {
                            let mut job = live_job(t, 16.0, Some((999, 999)), bionic, None);
                            job.wrap.max_width = ui.available_width();
                            job.halign = align_of(t).1;
                            let g = ui.fonts_mut(|f| f.layout_job(job));
                            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), g.size().y), egui::Sense::hover());
                            let left = if g.job.halign == egui::Align::Center { r.center_top() } else { r.min };
                            ui.painter().galley(left, g, Color32::WHITE);
                        };
                        middle = shapes(ui);
                        h[1] = ui.scope(|ui| { ui.set_width(700.0); framed(ui, t, 16.0, &mut None, edit) }).response.rect.height();
                    });
                    out.textures_delta.clear();
                    let all: Vec<_> = out.shapes.iter().map(|s| if let egui::Shape::Text(t) = &s.shape { t.galley.rows.iter().filter(|r| !r.visuals.mesh_bounds.is_negative()).fold(Rect::NOTHING, |a, r| a.union(r.visuals.mesh_bounds.translate(t.pos.to_vec2() + r.pos.to_vec2()))) } else { Rect::NOTHING }).collect();
                    words = [&all[top..middle], &all[middle..]].map(|s| s.iter().fold(Rect::NOTHING, |a, r| a.union(*r)));
                }
                // (Headings also show their level in the margin, several lines sit a little lower, and hidden marks at the end count.)
                let slack = if t.contains('\n') { 8.0 } else if t.starts_with('<') { 4.0 } else { 1.5 };
                assert!((words[0].right() - words[1].right()).abs() <= slack && (words[1].top() - words[0].top() - h[0] - 4.0).abs() <= slack, "{words:?} {t}");
                assert!(heading(align_of(t).0).is_some() || t.contains('\n') || (words[0].left() - words[1].left()).abs() <= slack, "{words:?} {t}");
                assert!((h[0] - h[1]).abs() <= 1.0, "{h:?} {t}");
            }
        }
        assert_eq!([past_quote("> a\n> b", 4), past_quote("> a\n> b", 7), past_quote("a > b", 0)], [6, 7, 0]);
        let part = |t: &'static str| &t[inner(t)];
        assert_eq!([part("## a"), part("  - b"), part("- [x] c"), part("> d"), part("<p align=\"right\"># e</p>"), part("f"), part("<center></center>")], ["a", "b", "c", "d", "e", "f", ""]);
    }

    #[test]
    fn inline_pieces() {
        let ps = pieces("a **b** [[N|lab]] <font color=\"#c0504d\">x</font> :lucide-star: `c` [t](http://u) 2*3", true);
        let texts = |ps: &[Piece]| ps.iter().filter_map(|p| if let Piece::Text(s, st) = p { Some((s.to_string(), format!("{:?}", st.link))) } else { None }).collect::<Vec<_>>();
        assert!(ps.iter().any(|p| matches!(p, Piece::Text("b", st) if st.bold)));
        assert!(ps.iter().any(|p| matches!(p, Piece::Text("lab", st) if st.link == Some(To::Note("N")))));
        assert!(ps.iter().any(|p| matches!(p, Piece::Text("x", st) if st.look.color.is_some())));
        assert!(ps.iter().any(|p| matches!(p, Piece::Icon("star"))));
        assert!(ps.iter().any(|p| matches!(p, Piece::Text("t", st) if st.link == Some(To::Url("http://u")))));
        assert!(ps.iter().any(|p| matches!(p, Piece::Text(s, st) if s.contains("2*3") && !st.italic)));
        assert!(matches!(&pieces("![[a b.png|300]]", true)[..], [Piece::Image(t, "300")] if t == "a b.png"));
        assert_eq!(texts(&pieces("[[a.png]] ![[Note]]", true)).len(), 3);
        for (url, target) in [("My%20note.md#part", "My note.md"), ("<../B c.md>", "../B c.md"), ("x/B.md \"T\"", "x/B.md"), ("b.pdf", "b.pdf"), ("50%.md", "50%.md")] {
            assert_eq!(link_path(url).as_deref(), Some(target));
        }
        assert!(matches!(&pieces("![x|300](../b%20c.png)", true)[..], [Piece::Image(t, "300")] if t == "../b c.png"));
        for web in ["https://a.b/c.png", "<https://a.b>", "mailto:x@y.z", "obsidian://open", "www.a.b"] {
            assert_eq!(link_path(web), None);
        }
        // Formatting goes on inside links and equations, and ends where its own tag does.
        assert!(matches!(&pieces("**[*a*](u) $x$ `c`**", true)[..], [Piece::Text("a", l), _, Piece::Math("x", m), _, Piece::Text("c", c)] if l.bold && l.italic && m.bold && c.bold && c.code));
        assert!(matches!(&pieces("<u>a <u>b</u> c</u> d", true)[..], [.., Piece::Text(" c", c), Piece::Text(" d", d)] if c.under && !d.under));
        assert!(matches!(&pieces("a %%b%% <br>c", true)[..], [_, _, Piece::Break, Piece::Text("c", _)]));
        assert_eq!(align_of("<center>hi</center>").0, "hi");
        assert_eq!(align_of("<p align=\"justify\" dir=\"rtl\">hi</p>"), ("hi", egui::Align::Min, true));
        assert_eq!(align_of("<p dir=\"rtl\">hi</p>").1, egui::Align::Max);
        // Fonts and sizes, one inside the other; money is no equation.
        let ps = pieces("<span style=\"font-family:'Arial', x\">a<span style=\"font-size:12pt; background-color:#ff0000\">b</span>c</span>d $x^2$ or 5$ and 6$ $$y$$", true);
        let looks: Vec<_> = ps.iter().filter_map(|p| if let Piece::Text(s, st) = p { Some((*s, st.look.face, st.look.size, st.look.bg.is_some())) } else { None }).collect();
        assert_eq!(looks[..4], [("a", Some("Arial"), None, false), ("b", Some("Arial"), Some(16.0), true), ("c", Some("Arial"), None, false), ("d ", None, None, false)]);
        assert_eq!(looks[4].0, " or 5$ and 6$ ");
        assert_eq!(ps.iter().filter(|p| matches!(p, Piece::Math("x^2" | "y", _))).count(), 2);
        assert!(["---", "* * *", "-----", "_____"].iter().all(|t| is_rule(t)) && !["--", "- - a", "--*"].iter().any(|t| is_rule(t)));
        assert_eq!((flip_task("* [ ] a [x] b"), flip_task("1. a")), ("* [x] a [x] b".into(), "1. a".into()));
        assert_eq!((equation_line("$$x$$ is it"), equation_line("$$x$$ ")), (Some(" is it"), None));
        assert_eq!(table_aligns("| a | b | c |\n| :-- | :-: | --: |"), [egui::Align::Min, egui::Align::Center, egui::Align::Max]);
        assert_eq!((numbered("12) a"), numbered("1. b"), numbered("1.b")), (Some(("12)", "a")), Some(("1.", "b")), None));
    }
}

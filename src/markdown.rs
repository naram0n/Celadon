//! Reading view: Markdown with wiki-links, tables, callouts, the Editing Toolbar's HTML marks, plugin code blocks,
//! icon shortcodes (Icon Shortcodes) and Bionic Reading.

use crate::pictures::{self, Pic, Source};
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
        !(t.is_empty() || marked || heading(t).is_some() || numbered(t).is_some() || matches!(t, "---" | "***" | "___"))
    };
    let mut out = Vec::new();
    let mut k = 0;
    while k < lines.len() {
        let t = line(k);
        let run = |same: &dyn Fn(&str) -> bool| (k + 1..lines.len()).take_while(|&j| same(line(j))).last().unwrap_or(k);
        let end = if t.starts_with("```") {
            (k + 1..lines.len()).find(|&j| line(j).starts_with("```")).unwrap_or(lines.len() - 1)
        } else if t.starts_with("$$") && !(t.trim_end().len() > 3 && t.trim_end().ends_with("$$")) {
            (k + 1..lines.len()).find(|&j| line(j).trim_end().ends_with("$$")).unwrap_or(k)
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
        if let Some(first) = t.strip_prefix("$$") {
            let mut src = first.trim_end().to_string();
            while !src.ends_with("$$") && k + 1 < lines.len() {
                k += 1;
                src.push('\n');
                src.push_str(lines[k].trim_end());
            }
            k += 1;
            ui.add_space(4.0);
            ui.vertical_centered(|ui| math::show(ui, src.trim_end_matches("$$").trim(), body * 1.15, true));
            ui.add_space(4.0);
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
                    quote(ui, |ui| {
                        for l in &block {
                            ui.horizontal_wrapped(|ui| inline(ui, l, body, false, o, clicked));
                        }
                    });
                }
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
            wrapped(ui, align, t, |ui| inline(ui, rest, size, true, o, clicked));
        } else if t == "---" || t == "***" || t == "___" {
            ui.add_space(6.0);
            line(ui, p.border);
            ui.add_space(6.0);
        } else if let Some((mark, len)) = list_mark(t) {
            let mut ticked = false;
            list_item(ui, indent, &mark, body, &mut ticked, |ui| ui.horizontal_wrapped(|ui| inline(ui, &t[len..], body, false, o, clicked)));
            if ticked {
                *toggle = Some(ln);
            }
        } else if !(justify && justified(ui, t, body, o)) {
            wrapped(ui, align, t, |ui| inline(ui, t, body, false, o, clicked));
        }
    }
}

/// The cells of each row of a table, without the spaces around them (byte ranges). The line under the header is left out.
pub fn table_cells(src: &str) -> Vec<Vec<Range<usize>>> {
    let mut rows = Vec::new();
    let mut at = 0;
    for (n, line) in src.split('\n').enumerate() {
        let l = line.trim_end();
        let rule = n < 2 && l.contains('-') && l.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'));
        if !rule {
            let bars: Vec<usize> = l.match_indices('|').map(|(k, _)| k).filter(|&k| !l[..k].ends_with('\\')).collect();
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
    let hash = |what: &dyn Fn(&mut std::hash::DefaultHasher)| {
        let mut h = std::hash::DefaultHasher::new();
        (size.to_bits(), o.bionic.map(f32::to_bits), o.icons).hash(&mut h);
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
                    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(text, Vec2::new(*w, 10_000.0))).id_salt((ri, c)));
                    match (&mut live, row.get(c)) {
                        (Some((_, edit)), Some(_)) if typing == Some(c) => edit(&mut ui),
                        (_, Some(r)) => {
                            // Lines as close as those of a text box.
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for l in cell_text(&src[r.clone()]).split('\n') {
                                let l = if l.is_empty() { " " } else { l };
                                ui.horizontal_wrapped(|ui| inline(ui, l, size, ri == 0, o, clicked));
                            }
                        }
                        _ => {}
                    }
                    height = height.max(ui.min_rect().height());
                    cells.push(Cell { rect: Rect::from_min_size(Pos2::new(x, y), Vec2::new(w + 2.0 * PAD.x, 0.0)), text, row: ri, col: c });
                    x += w + 2.0 * PAD.x;
                }
                height += 2.0 * PAD.y;
                // (Wrapped code is a little lower in a text box.)
                if typing.is_some() {
                    height = height.max(finished);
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

/// A paragraph with both edges straight.
// shortcut: only for text without links, pictures, code or equations (those stay left-aligned); needs a text layout of its own.
fn justified(ui: &mut egui::Ui, text: &str, size: f32, o: &Md) -> bool {
    let mut job = egui::text::LayoutJob { justify: true, ..Default::default() };
    for piece in pieces(text, o.icons) {
        let Piece::Text(s, st) = piece else { return false };
        styled(&s, false, &st, st.size.unwrap_or(size)).append_to(&mut job, ui.style(), egui::FontSelection::Default, egui::Align::Center);
    }
    job.wrap.max_width = ui.available_width();
    ui.label(job);
    true
}

/// Live Preview for the text being typed in: it stays formatted, and its marks (`**`, `# `, `[[ ]]`, …) only show while
/// the cursor or an end of the selection `sel` (characters) is inside one, so the text doesn't move when it is clicked.
/// Hidden marks are still in the text. `cell`: a table cell, and whether it is in the header; it has no headings or lists.
pub fn live_job(text: &str, body: f32, sel: Option<(usize, usize)>, bionic: Option<f32>, cell: Option<bool>) -> egui::text::LayoutJob {
    #[derive(Clone, Copy, PartialEq)]
    struct S<'a> {
        tag: Look<'a>,
        rise: Option<egui::Align>,
        size: f32,
        bold: bool,
        italic: bool,
        strike: bool,
        code: bool,
        hl: bool,
        under: bool,
        color: Color32,
        hide: bool,
        /// More space around the line this ends.
        gap: f32,
    }
    let p = pal();
    let byte = |c: usize| text.char_indices().nth(c).map_or(text.len(), |(b, _)| b);
    let (sa, sb) = sel.map_or((usize::MAX, 0), |(a, b)| (byte(a), byte(b)));
    let within = |r: Range<usize>| sa > r.start && sa < r.end || sb > r.start && sb < r.end;
    let words = if cell.is_some() { 0..text.len() } else { inner(text) };
    let alone = cell.is_none() && !text.contains('\n');
    let quoted = is_quote(text);
    let mut code = false;
    let mut st = vec![S { tag: Look::default(), rise: None, size: body, bold: cell == Some(true), italic: false, strike: false, code: false, hl: false, under: false, color: p.text, hide: false, gap: 0.0 }; text.len()];
    // A mark: hidden, or faint while the cursor is at it.
    let mark = |st: &mut [S], r: Range<usize>, show: bool| st[r].iter_mut().for_each(|s| if show { s.color = p.faint } else { s.hide = true });
    let mut ls = 0;
    for line in text.split('\n') {
        let le = ls + line.len();
        let t = line.trim_start();
        let mut at = le - t.len();
        // Lines in one text box are as far apart as pieces are.
        let fence = cell.is_none() && t.starts_with("```");
        if cell.is_none() && le < text.len() && !code && !fence && !t.starts_with('|') {
            // (On the last letter: egui has no place for it on the line break, except in an empty line.)
            let last = line.char_indices().next_back().map_or(le, |(k, _)| ls + k);
            st[last].gap = 4.0 + heading(text[le + 1..].trim_start()).map_or(0.0, |h| heading_gap(h.0));
        }
        if code || fence {
            code ^= fence;
            ls = le + 1;
            continue;
        }
        let title = if alone { align_of(t).0 } else { t };
        if cell.is_some() {
            at = ls;
        } else if let Some((level, rest)) = heading(title) {
            let size = heading_size(level, body);
            st[ls..le].iter_mut().for_each(|s| (s.size, s.bold) = (size, true));
            let end = if alone { words.start } else { at + t.len() - rest.len() };
            mark(&mut st, at..end, !alone && sa <= le && sb >= ls);
            at = end;
        } else if let Some(m) = ["- [ ] ", "- [x] ", "- [X] ", "- ", "* ", "+ ", "> "].into_iter().find(|m| t.starts_with(m)) {
            // The bar beside a quote stands for its marks, unless the cursor is before or in one.
            mark(&mut st, at..at + m.len(), m != "> " || !quoted || sa >= ls && sa < at + m.len());
            at += m.len();
        } else if let Some((num, _)) = numbered(t) {
            mark(&mut st, at..at + num.len() + 1, true);
            at += num.len() + 1;
        }
        if alone && words.start > 0 {
            // Drawn beside the text.
            mark(&mut st, 0..words.start, false);
            mark(&mut st, words.end..text.len(), false);
            at = at.max(words.start);
        }
        if cell.is_none() && (t.starts_with('|') || t.starts_with("$$")) {
            ls = le + 1;
            continue;
        }
        // Closing marks already paired with an opening one.
        let mut taken = vec![false; le + 1];
        let mut i = at;
        let stop = if alone { words.end.max(at) } else { le };
        while i < stop {
            let rest = &text[i..stop];
            if taken[i] {
                i += 1;
                continue;
            }
            if let Some(e) = rest.strip_prefix("[[").and_then(|r| r.find("]]")) {
                let (inner, close) = (i + 2..i + 2 + e, i + 2 + e);
                let show = within(i..close + 2);
                let label = text[inner.clone()].find('|').map_or(inner.start, |k| inner.start + k + 1);
                mark(&mut st, i..label, show);
                mark(&mut st, close..close + 2, show);
                st[label..close].iter_mut().for_each(|s| (s.color, s.under) = (accent(), true));
                i = close + 2;
                continue;
            }
            // The address of a link shows while the cursor is in it.
            if let Some((m, e)) = rest.strip_prefix('[').and_then(|r| r.find("](")).and_then(|m| Some((i + 1 + m, i + 4 + m + rest[m + 3..].find(')')?))) {
                let show = within(m..e);
                mark(&mut st, i..i + 1, show);
                mark(&mut st, m..e, show);
                st[i + 1..m].iter_mut().for_each(|s| (s.color, s.under) = (accent(), true));
                i = e;
                continue;
            }
            // HTML marks stay out of sight, like in a word processor, unless the cursor is inside one.
            if let Some((tag, e)) = rest.strip_prefix('<').and_then(|r| r.split_once('>').map(|(t, _)| (t, t.len() + 2))) {
                let name = tag.split(' ').next().unwrap_or("").to_lowercase();
                let known = ["u", "font", "span", "sub", "sup", "b", "i", "mark", "center", "p"].contains(&name.as_str());
                if let Some((c, len)) = closing(&rest[e..], &name).filter(|_| known) {
                    let close = i + e + c;
                    mark(&mut st, i..i + e, within(i..i + e));
                    mark(&mut st, close..close + len, within(close..close + len));
                    taken[close..close + len].iter_mut().for_each(|t| *t = true);
                    let look = look(tag);
                    for s in &mut st[i + e..close] {
                        match name.as_str() {
                            "u" => s.under = true,
                            "b" => s.bold = true,
                            "i" => s.italic = true,
                            "mark" => s.hl = true,
                            "sub" => (s.size, s.rise) = (s.size * 0.75, Some(egui::Align::BOTTOM)),
                            "sup" => (s.size, s.rise) = (s.size * 0.75, Some(egui::Align::TOP)),
                            _ => {}
                        }
                        s.color = look.color.unwrap_or(s.color);
                        s.size = look.size.unwrap_or(s.size);
                        s.tag = Look { face: look.face.or(s.tag.face), bg: look.bg.or(s.tag.bg), ..Look::default() };
                    }
                    i += e;
                    continue;
                }
            }
            // The LaTeX of an equation is not Markdown.
            if let Some(e) = rest.strip_prefix('$').filter(|r| !r.starts_with('$')).and_then(equation) {
                mark(&mut st, i..i + 1, true);
                mark(&mut st, i + 1 + e..i + 2 + e, true);
                i += e + 2;
                continue;
            }
            if let Some(m) = ["**", "~~", "==", "*", "`"].into_iter().find(|m| rest.starts_with(m)) {
                if let Some(e) = rest[m.len()..].find(m).filter(|&e| e > 0) {
                    let close = i + m.len() + e;
                    mark(&mut st, i..i + m.len(), within(i..i + m.len()));
                    mark(&mut st, close..close + m.len(), within(close..close + m.len()));
                    taken[close..close + m.len()].iter_mut().for_each(|t| *t = true);
                    for s in &mut st[i + m.len()..close] {
                        match m {
                            "**" => s.bold = true,
                            "~~" => s.strike = true,
                            "==" => s.hl = true,
                            "*" => s.italic = true,
                            _ => s.code = true,
                        }
                    }
                    // Code holds no other marks.
                    i = if m == "`" { close + 1 } else { i + m.len() };
                    continue;
                }
            }
            if rest.starts_with('#') && (i == at || text[..i].ends_with(' ')) {
                let n = rest[1..].chars().take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '/')).map(char::len_utf8).sum::<usize>();
                if n > 0 {
                    st[i..i + 1 + n].iter_mut().for_each(|s| s.color = accent());
                    i += 1 + n;
                    continue;
                }
            }
            i += rest.chars().next().map_or(1, char::len_utf8);
        }
        ls = le + 1;
    }
    // Bionic Reading, as in the formatted text: the start of each plain word is bold.
    if let Some(share) = bionic {
        let plain = |s: &S| !s.bold && !s.code && !s.hide && s.color == p.text;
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
                st[b..cut].iter_mut().for_each(|s| s.bold = true);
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
        let mut f = egui::TextFormat { color: s.color, ..Default::default() };
        f.font_id = if s.hide {
            // Long marks such as a font's would leave a gap at size 1.
            egui::FontId::proportional(0.02)
        } else if s.code {
            egui::FontId::monospace(s.size - 2.0)
        } else {
            egui::FontId::new(s.size, s.tag.face.map_or_else(|| fam(s.bold, s.italic), |n| typeface::family(n, s.bold, s.italic)))
        };
        f.valign = s.rise.unwrap_or(egui::Align::Center);
        if s.gap > 0.0 {
            f.line_height = Some((s.size * 1.33).round() + s.gap);
        }
        if s.hide {
            f.color = Color32::TRANSPARENT;
        }
        if s.code {
            f.background = p.panel;
        }
        if let Some(bg) = s.tag.bg {
            f.background = bg;
        }
        if s.hl {
            f.background = Color32::from_rgba_unmultiplied(255, 208, 0, 70);
        }
        if s.strike {
            f.strikethrough = Stroke::new(1.0, s.color);
        }
        if s.under {
            f.underline = Stroke::new(1.0, s.color);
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

enum Mark<'a> {
    Task(bool),
    Dot,
    Number(&'a str),
}

/// What a list line starts with, and its length in the text.
fn list_mark(t: &str) -> Option<(Mark<'_>, usize)> {
    if ["- [ ] ", "- [x] ", "- [X] "].iter().any(|m| t.starts_with(m)) {
        Some((Mark::Task(!t.starts_with("- [ ]")), 6))
    } else if ["- ", "* ", "+ "].iter().any(|m| t.starts_with(m)) {
        Some((Mark::Dot, 2))
    } else {
        numbered(t).map(|(n, rest)| (Mark::Number(n), t.len() - rest.len()))
    }
}

/// A list line: its marker, then text that wraps beside the marker rather than under it.
fn list_item<R>(ui: &mut egui::Ui, indent: f32, mark: &Mark, body: f32, ticked: &mut bool, text: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = pal();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(if let Mark::Task(_) = mark { indent } else { indent + 8.0 });
        match mark {
            Mark::Task(done) => *ticked = ui.checkbox(&mut done.clone(), "").changed(),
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
pub fn framed<R>(ui: &mut egui::Ui, text: &str, body: f32, ticked: &mut bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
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
    ui.horizontal(|ui| {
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
#[derive(Clone, Copy, Default, PartialEq)]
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

/// Where in `s` the closing tag of an already open `name` is, and its length.
fn closing(s: &str, name: &str) -> Option<(usize, usize)> {
    let mut open = 1;
    let mut at = 0;
    while let Some(i) = s[at..].find('<') {
        let tag = &s[at + i..];
        let e = tag.find('>')?;
        let word = |t: &str| t.split([' ', '>']).next().is_some_and(|n| n.eq_ignore_ascii_case(name));
        if tag.strip_prefix("</").is_some_and(word) {
            open -= 1;
            if open == 0 {
                return Some((at + i, e + 1));
            }
        } else if word(&tag[1..]) {
            open += 1;
        }
        at += i + 1;
    }
    None
}

/// Length of the equation `s` starts with, which ends at a "$". "5$ or 6$" and the like are money.
fn equation(s: &str) -> Option<usize> {
    let e = s.find('$')?;
    let ok = e > 0 && !s.starts_with(' ') && !s[..e].ends_with([' ', '\\']) && !s[e + 1..].starts_with(|c: char| c.is_ascii_digit());
    ok.then_some(e)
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
    face: Option<String>,
    size: Option<f32>,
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
    // How the text looked before each open <font> or <span>.
    let mut outer: Vec<St> = Vec::new();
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
        if ch == '[' || rest.starts_with("![") {
            if let Some(m) = rest.find("](") {
                if let Some(e) = rest[m + 2..].find(')') {
                    flush(&mut buf, &mut out, &st);
                    out.push(address(rest[..m].trim_start_matches('!').strip_prefix('[').unwrap(), &rest[m + 2..m + 2 + e], ch == '!'));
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
        if ch == '`' {
            if let Some(e) = rest[1..].find(ch) {
                flush(&mut buf, &mut out, &st);
                out.push(Piece::Code(rest[1..1 + e].to_string()));
                rest = &rest[e + 2..];
                continue;
            }
        }
        if ch == '$' {
            let n = if rest.starts_with("$$") { 2 } else { 1 };
            let end = if n == 2 { rest[2..].find("$$").filter(|&e| e > 0) } else { equation(&rest[1..]) };
            if let Some(e) = end {
                flush(&mut buf, &mut out, &st);
                out.push(Piece::Math(rest[n..n + e].trim().to_string()));
                rest = &rest[e + 2 * n..];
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
                    match name.as_str() {
                        "u" => st.under = true,
                        "/u" => st.under = false,
                        "b" => st.bold = true,
                        "/b" => st.bold = false,
                        "i" => st.italic = true,
                        "/i" => st.italic = false,
                        "mark" => st.hl = true,
                        "/mark" => st.hl = false,
                        "font" | "span" => {
                            outer.push(st.clone());
                            let l = look(tag);
                            (st.color, st.bg, st.size) = (l.color.or(st.color), l.bg.or(st.bg), l.size.or(st.size));
                            st.face = l.face.map(String::from).or(st.face);
                        }
                        "/font" | "/span" => {
                            let o = outer.pop().unwrap_or_default();
                            st = St { color: o.color, bg: o.bg, face: o.face, size: o.size, ..st };
                        }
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

/// `[label](url)`, or a picture when `embed`: something on the web, or a note or file of the vault ("My%20note.md#part").
fn address(label: &str, url: &str, embed: bool) -> Piece {
    let scheme = url.split_once(':').is_some_and(|(s, _)| s.len() > 1 && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)));
    let label = if label.is_empty() { url } else { label }.to_string();
    if scheme || url.starts_with("www.") {
        return Piece::Url(label, url.to_string());
    }
    let path = url.split(" \"").next().unwrap().trim().trim_start_matches('<').trim_end_matches('>');
    let path = plain(path.split('#').next().unwrap());
    if embed && pictures::is_picture(&path) { Piece::Image(path, label.rsplit('|').next().unwrap().to_string()) } else { Piece::Link(path, label) }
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

fn small_digits(s: &str, sup: bool) -> String {
    let set: Vec<char> = if sup { "⁰¹²³⁴⁵⁶⁷⁸⁹" } else { "₀₁₂₃₄₅₆₇₈₉" }.chars().collect();
    s.bytes().map(|b| set[(b - b'0') as usize]).collect()
}

pub fn fam(b: bool, i: bool) -> FontFamily {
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

/// `text` the way `st` says. `bold`: also for Bionic Reading and headings.
fn styled(text: &str, bold: bool, st: &St, size: f32) -> RichText {
    let family = st.face.as_ref().map_or_else(|| fam(bold || st.bold, st.italic), |f| typeface::family(f, bold || st.bold, st.italic));
    let mut r = RichText::new(text).size(size).family(family).color(st.color.unwrap_or(pal().text));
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
}

/// Inline Markdown as one widget per word, so lines wrap. Bionic Reading bolds the start of plain words.
fn inline(ui: &mut egui::Ui, text: &str, size: f32, heading: bool, o: &Md, clicked: &mut Option<String>) {
    let p = pal();
    ui.spacing_mut().item_spacing.x = 0.0;
    let pieces = pieces(text, o.icons);
    // Rows as high as the tallest thing in them from the start, so small and large text share a middle line.
    let tall = pieces.iter().map(|p| match p {
        Piece::Text(_, st) => st.size.map_or(0.0, |s| ui.fonts_mut(|f| f.row_height(&egui::FontId::new(s, fam(false, false))))),
        Piece::Math(s) => math::height(ui, s, size),
        _ => 0.0,
    });
    let tall = tall.fold(0.0, f32::max);
    if tall > ui.cursor().height() {
        ui.set_row_height(tall);
    }
    for piece in pieces {
        match piece {
            Piece::Text(s, st) => {
                // Digits have their own small characters; other sub- and superscript text is just drawn smaller.
                let raised = st.sub || st.sup;
                let digits = raised && s.chars().all(|c| c.is_ascii_digit());
                let size = st.size.unwrap_or(size);
                let sz = if raised && !digits { size * 0.75 } else { size };
                let s = if digits { small_digits(&s, st.sup) } else { s };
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
                        styled(&word[..split], true, &st, sz).append_to(&mut job, ui.style(), egui::FontSelection::Default, egui::Align::Center);
                        styled(&word[split..], false, &st, sz).append_to(&mut job, ui.style(), egui::FontSelection::Default, egui::Align::Center);
                        ui.label(job);
                    } else {
                        ui.label(styled(word, heading, &st, sz));
                    }
                }
            }
            Piece::Code(s) => {
                ui.label(RichText::new(s).size(size - 2.0).monospace().color(p.text).background_color(p.panel));
            }
            Piece::Math(s) => {
                math::show(ui, &s, size, false);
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
                        h[1] = ui.scope(|ui| { ui.set_width(700.0); framed(ui, t, 16.0, &mut false, edit) }).response.rect.height();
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
        assert!(ps.iter().any(|p| matches!(p, Piece::Text(s, st) if s == "b" && st.bold)));
        assert!(ps.iter().any(|p| matches!(p, Piece::Link(t, l) if t == "N" && l == "lab")));
        assert!(ps.iter().any(|p| matches!(p, Piece::Text(s, st) if s == "x" && st.color.is_some())));
        assert!(ps.iter().any(|p| matches!(p, Piece::Icon(n) if n == "star")));
        assert!(matches!(&pieces("![[a b.png|300]]", true)[..], [Piece::Image(t, s)] if t == "a b.png" && s == "300"));
        assert!(matches!(&pieces("[[a.png]] ![[Note]]", true)[..], [Piece::Link(..), Piece::Text(..), Piece::Link(..)]));
        assert!(ps.iter().any(|p| matches!(p, Piece::Url(l, u) if l == "t" && u == "http://u")));
        assert!(ps.iter().any(|p| matches!(p, Piece::Text(s, st) if s.contains("2*3") && !st.italic)));
        for (src, target) in [("[a](My%20note.md#part)", "My note.md"), ("[a](<../B c.md>)", "../B c.md"), ("[a](x/B.md \"T\")", "x/B.md"), ("![a](b.pdf)", "b.pdf"), ("[a](50%.md)", "50%.md")] {
            assert!(matches!(&pieces(src, true)[..], [Piece::Link(t, l)] if t == target && l == "a"), "{src}");
        }
        assert!(matches!(&pieces("![x|300](../b%20c.png)", true)[..], [Piece::Image(t, s)] if t == "../b c.png" && s == "300"));
        for web in ["![](https://a.b/c.png)", "[a](mailto:x@y.z)", "[a](obsidian://open)", "[a](www.a.b)"] {
            assert!(matches!(&pieces(web, true)[..], [Piece::Url(..)]), "{web}");
        }
        assert_eq!(small_digits("12", true) + &small_digits("0", false), "¹²₀");
        assert_eq!(align_of("<center>hi</center>").0, "hi");
        assert_eq!(align_of("<p align=\"justify\" dir=\"rtl\">hi</p>"), ("hi", egui::Align::Min, true));
        assert_eq!(align_of("<p dir=\"rtl\">hi</p>").1, egui::Align::Max);
        // Fonts and sizes, one inside the other; money is no equation.
        let ps = pieces("<span style=\"font-family:'Arial', x\">a<span style=\"font-size:12pt; background-color:#ff0000\">b</span>c</span>d $x^2$ or 5$ and 6$ $$y$$", true);
        let looks: Vec<_> = ps.iter().filter_map(|p| if let Piece::Text(s, st) = p { Some((s.as_str(), st.face.as_deref(), st.size, st.bg.is_some())) } else { None }).collect();
        assert_eq!(looks[..4], [("a", Some("Arial"), None, false), ("b", Some("Arial"), Some(16.0), true), ("c", Some("Arial"), None, false), ("d ", None, None, false)]);
        assert_eq!(looks[4].0, " or 5$ and 6$ ");
        assert_eq!(ps.iter().filter(|p| matches!(p, Piece::Math(m) if m == "x^2" || m == "y")).count(), 2);
        assert_eq!((numbered("12) a"), numbered("1. b"), numbered("1.b")), (Some(("12)", "a")), Some(("1.", "b")), None));
    }
}

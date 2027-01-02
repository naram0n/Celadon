//! The open note: its title, the reading view whose lines turn into text when clicked, the Markdown editor and "/" commands.
//!
//! Both views type through `editor`. In editing view it works on the whole note; in reading view on `Live`, the piece of the
//! note being typed in, while the rest stays formatted. Cursor positions are characters from the start of that text.

use crate::*;
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{Key, Modifiers};
use std::hash::{Hash, Hasher};
use std::ops::Range;

/// The piece of the note being typed in while reading.
pub struct Live {
    /// Byte range in the note's text.
    range: Range<usize>,
    /// New for every piece, so each has its own cursor and undo history.
    serial: u64,
    /// Where it was clicked, from its top left corner: the cursor goes there once the text is laid out.
    click: Option<Vec2>,
    /// While the mouse is held after a drag: where the selection started (`usize::MAX` until `click` is placed).
    drag: Option<usize>,
    /// How high on the screen the click was: that text stays there.
    hold: Option<f32>,
    /// `range` is a table cell, and whether it is in the header.
    cell: Option<bool>,
}

/// Where the cursor goes when typing starts in a piece.
enum At {
    End,
    Char(usize),
    Click(Vec2),
    /// Like `Click`, and a selection follows the mouse from there.
    Drag(Vec2),
    All,
}

#[cfg(test)]
pub fn selection(ctx: &egui::Context, eid: egui::Id) -> Option<(usize, usize)> {
    cursor(ctx, eid)
}

fn cursor(ctx: &egui::Context, eid: egui::Id) -> Option<(usize, usize)> {
    let r = TextEditState::load(ctx, eid)?.cursor.char_range()?;
    let (a, b) = (r.primary.index.0, r.secondary.index.0);
    Some((a.min(b), a.max(b)))
}

pub fn set_cursor(ctx: &egui::Context, eid: egui::Id, a: usize, b: usize) {
    let mut st = TextEditState::load(ctx, eid).unwrap_or_default();
    st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
    st.store(ctx, eid);
    ctx.memory_mut(|m| m.request_focus(eid));
}

/// What the buttons at the edges of a table do to it.
#[derive(Clone, Copy)]
enum Resize {
    AddRow,
    AddColumn,
    RemoveColumn(usize),
}

const MAX_COLUMNS: usize = 25;

/// The buttons at the edges of a table while the mouse is at it: "+" at the right and at the bottom, "x" over the column the mouse
/// is in. `area`: all of the table, also what isn't on the screen.
fn table_buttons(ui: &mut egui::Ui, id: egui::Id, area: Rect, cells: &[markdown::Cell]) -> Option<Resize> {
    let pos = pointer_at(ui.ctx())?;
    let right = cells.iter().map(|c| c.rect.right()).fold(area.left(), f32::max).min(area.right());
    let area = area.with_max_x(right);
    let shown = area.intersect(ui.clip_rect());
    let dragging = ui.input(|q| q.pointer.is_decidedly_dragging());
    if dragging || !shown.expand(16.0).contains(pos) || ui.ctx().layer_id_at(pos) != Some(ui.layer_id()) {
        return None;
    }
    let columns = cells.iter().map(|c| c.col + 1).max()?;
    let (p, clip, mut out) = (pal(), ui.clip_rect(), None);
    let mut button = |at: Pos2, icon: &str, label: &str, what: Resize| {
        let b = Rect::from_center_size(at, Vec2::splat(18.0));
        // (Its own ui: the note stays as high as it is.)
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(b).id_salt((id, label)));
        ui.painter().rect(b, 4.0, p.panel, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
        if icons::button(&mut ui, icon, label, 18.0, p.text, p.hover, false).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            out = Some(what);
        }
    };
    if columns < MAX_COLUMNS {
        let x = (right + 6.0).min(clip.right() - 10.0);
        button(Pos2::new(x, shown.center().y), "plus", "Add a column", Resize::AddColumn);
    }
    button(Pos2::new(shown.center().x, area.bottom() + 6.0), "plus", "Add a row", Resize::AddRow);
    if let Some(c) = cells.iter().find(|c| columns > 1 && c.rect.x_range().contains(pos.x)) {
        let x = c.rect.x_range().intersection(shown.x_range()).center();
        button(Pos2::new(x, area.top() - 6.0), "x", "Remove this column", Resize::RemoveColumn(c.col));
    }
    out
}

impl App {
    /// The part of note `i` that typing changes.
    fn span(&self, i: usize) -> Range<usize> {
        let text = &self.vault.notes[i].text;
        self.live.as_ref().map(|l| l.range.clone()).filter(|r| !self.editing && text.get(r.clone()).is_some()).unwrap_or(0..text.len())
    }

    /// Whether a table cell is being typed in, and if it is in the header.
    fn in_cell(&self) -> Option<bool> {
        self.live.as_ref().filter(|_| !self.editing)?.cell
    }

    fn typed(&self, i: usize) -> String {
        let raw = &self.vault.notes[i].text[self.span(i)];
        if self.in_cell().is_some() { markdown::cell_text(raw) } else { raw.to_string() }
    }

    fn set_typed(&mut self, i: usize, new: &str) {
        let r = self.span(i);
        let mut new = std::borrow::Cow::from(new);
        if self.in_cell().is_some() {
            new = markdown::cell_source(&new).into();
            // A "\" right before the "|" that ends the cell would take that away.
            if new.ends_with('\\') && self.vault.notes[i].text[r.end..].starts_with('|') {
                new += " ";
            }
        }
        self.vault.notes[i].text.replace_range(r.clone(), &new);
        if let Some(l) = &mut self.live {
            l.range = r.start..r.start + new.len();
        }
        self.touch(i);
    }

    #[cfg(test)]
    pub fn piece(&self) -> String {
        self.typed(self.current.unwrap())
    }

    pub fn editor_id(&self, i: usize) -> egui::Id {
        match &self.live {
            Some(l) if !self.editing => egui::Id::unique(("live", l.serial)),
            _ => egui::Id::unique(("editor", &self.vault.notes[i].name, self.relinked)),
        }
    }

    /// Start typing in one piece of the reading view.
    fn begin(&mut self, ctx: &egui::Context, i: usize, mut range: Range<usize>, mut at: At) {
        // Each piece only knows its own changes, so Ctrl+Z needs the note as it was when the piece was entered.
        let text = &self.vault.notes[i].text;
        self.block = None;
        if self.undo.last() != Some(text) {
            self.undo.push(text.clone());
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
        // Tables are typed in one cell at a time, so they keep their look.
        let mut cell = None;
        if let Some((_, rows)) = self.table_at(i, range.start).filter(|_| !matches!(at, At::All)) {
            let text = &self.vault.notes[i].text;
            let pos = match at {
                At::End => range.end,
                At::Char(c) => range.start + char_byte(&text[range.clone()], c),
                _ => range.start,
            };
            let all = || rows.iter().enumerate().flat_map(|(k, row)| row.iter().map(move |c| (k, c)));
            if let Some((row, c)) = all().take_while(|(_, c)| c.start <= pos).last().or(all().next()) {
                if let At::Char(n) = &mut at {
                    *n = markdown::cell_text(&text[c.start..pos.clamp(c.start, c.end)]).chars().count();
                }
                (range, cell) = (c.clone(), Some(row == 0));
            }
        }
        let text = &self.vault.notes[i].text;
        let len = if cell.is_some() { markdown::cell_text(&text[range.clone()]) } else { text[range.clone()].to_string() }.chars().count();
        self.serial += 1;
        let (click, drag) = match at {
            At::Click(v) => (Some(v), None),
            At::Drag(v) => (Some(v), Some(usize::MAX)),
            _ => (None, None),
        };
        self.live = Some(Live { range, serial: self.serial, click, drag, hold: click.and_then(|_| ctx.pointer_interact_pos()).map(|p| p.y), cell });
        let (a, b) = match at {
            At::Char(c) => (c, c),
            At::All => (0, len),
            _ => (len, len),
        };
        set_cursor(ctx, self.editor_id(i), a, b);
    }

    /// After Enter or pasting, go on typing in just the piece with the cursor, so the others get their finished look.
    /// `was`: the typed text before that, for Ctrl+Z.
    fn split_live(&mut self, ctx: &egui::Context, i: usize, was: &str) {
        let Some(l) = self.live.as_ref().map(|l| l.range.clone()).filter(|_| !self.editing) else { return };
        let Some((a, b)) = cursor(ctx, self.editor_id(i)) else { return };
        if a != b || was == self.typed(i) || !self.typed(i).contains('\n') {
            return;
        }
        let pos = l.start + char_byte(&self.typed(i), a);
        let r = self.block_at(i, pos);
        if r == l || r.start < l.start || r.end > l.end {
            return;
        }
        let note = &self.vault.notes[i].text;
        self.undo.push(format!("{}{was}{}", &note[..l.start], &note[l.end..]));
        let c = note[r.start..pos].chars().count();
        self.serial += 1;
        self.live = Some(Live { range: r, serial: self.serial, click: None, drag: None, hold: None, cell: None });
        self.slash = None;
        set_cursor(ctx, self.editor_id(i), c, c);
        ctx.request_discard("typing goes on in the next line");
    }

    fn remove(&mut self, ctx: &egui::Context, i: usize, r: Range<usize>) {
        let text = &mut self.vault.notes[i].text;
        self.undo.push(text.clone());
        text.replace_range(r.clone(), "");
        let at = r.start.min(text.len());
        self.touch(i);
        // Typing goes on where it was, so Ctrl+Z works right away.
        let at = self.block_at(i, at);
        self.begin(ctx, i, at, At::Char(0));
        self.status = "Deleted. Ctrl+Z brings it back".into();
    }

    /// Remove the line that starts at byte `start`, and the line break that goes with it.
    fn remove_line(&mut self, ctx: &egui::Context, i: usize, start: usize) {
        let text = &self.vault.notes[i].text;
        let r = match text[start..].find('\n') {
            Some(k) => start..start + k + 1,
            None => start.saturating_sub(1)..text.len(),
        };
        // (The last line of a Windows file.)
        let r = if r.start < start && text[..r.start].ends_with('\r') { r.start - 1..r.end } else { r };
        self.remove(ctx, i, r);
    }

    /// The table at byte `pos`, and the cells of its rows.
    fn table_at(&self, i: usize, pos: usize) -> Option<(Range<usize>, Vec<Vec<Range<usize>>>)> {
        let t = self.block_at(i, pos);
        let src = &self.vault.notes[i].text[t.clone()];
        let rows = markdown::table_cells(src).into_iter().map(|r| r.into_iter().map(|c| c.start + t.start..c.end + t.start).collect()).collect();
        src.trim_start().starts_with('|').then_some((t, rows))
    }

    /// The cell `down` rows and `right` cells from the one being typed in, or None outside the table. `grow`: below the last
    /// row comes a new one.
    fn step(&mut self, i: usize, down: isize, right: isize, grow: bool) -> Option<Range<usize>> {
        let l = self.span(i);
        let (t, rows) = self.table_at(i, l.start)?;
        let cols = rows.iter().map(Vec::len).max()? as isize;
        let (row, col) = rows.iter().enumerate().find_map(|(r, row)| Some((r, row.iter().position(|c| c.start <= l.start && l.end <= c.end)?)))?;
        let at = (row as isize + down) * cols + col as isize + right;
        if at < 0 {
            return None;
        }
        let (row, col) = ((at / cols) as usize, (at % cols) as usize);
        if row >= rows.len() {
            if !grow {
                return None;
            }
            self.undo.push(self.vault.notes[i].text.clone());
            self.vault.notes[i].text.insert_str(t.end, &format!("\n|{}", "  |".repeat(cols as usize)));
            self.touch(i);
        }
        self.cell_at(i, t.start, row, col)
    }

    /// A cell of the table that starts at byte `table`. A row that is too short gets the cells it lacks.
    fn cell_at(&mut self, i: usize, table: usize, row: usize, col: usize) -> Option<Range<usize>> {
        let (_, rows) = self.table_at(i, table)?;
        let cells = rows.get(row)?;
        if let Some(c) = cells.get(col) {
            return Some(c.clone());
        }
        let text = &self.vault.notes[i].text;
        let from = cells.last().map_or(table, |c| c.end);
        let line = text[from..].split('\n').next()?.trim_end();
        let open = !line.ends_with('|') || line.ends_with("\\|");
        let more = format!("{}{}", if open { " |" } else { "" }, "  |".repeat(col + 1 - cells.len()));
        let end = from + line.len();
        self.undo.push(text.clone());
        self.vault.notes[i].text.insert_str(end, &more);
        self.touch(i);
        self.table_at(i, table)?.1.get(row)?.get(col).cloned()
    }

    /// The piece of the reading view that holds byte `pos`.
    fn block_at(&self, i: usize, pos: usize) -> Range<usize> {
        let text = &self.vault.notes[i].text;
        markdown::blocks(text, true, self.set.is(F::Strict)).into_iter().find(|r| r.start <= pos && pos <= r.end).unwrap_or(text.len()..text.len())
    }

    /// Start typing at the end of the note.
    fn begin_last(&mut self, ctx: &egui::Context, i: usize) {
        // Under a table, not in its last cell.
        if self.table_at(i, self.vault.notes[i].text.len()).is_some() {
            self.undo.push(self.vault.notes[i].text.clone());
            self.vault.notes[i].text.push('\n');
            self.touch(i);
        }
        let text = &self.vault.notes[i].text;
        let r = if text.ends_with('\n') { text.len()..text.len() } else { self.block_at(i, text.len()) };
        self.begin(ctx, i, r, At::End);
    }

    /// Apply an edit command to the open note's selection.
    pub fn edit(&mut self, ctx: &egui::Context, id: &str) {
        let Some(i) = self.current else {
            self.status = "Open a note first".into();
            return;
        };
        if !self.editing && self.live.is_none() {
            self.begin_last(ctx, i);
        }
        let eid = self.editor_id(i);
        let len = self.typed(i).chars().count();
        let (mut a, mut b) = cursor(ctx, eid).map_or((len, len), |c| (c.0.min(len), c.1.min(len)));
        if a == b && self.in_cell().is_none() && matches!(id, "sort" | "multilevel" | "multibullet") {
            // These need more than one line: the whole list or paragraph the cursor is in.
            let span = self.span(i);
            let note = &self.vault.notes[i].text;
            let r = editor::run_around(note, note[..span.start].chars().count() + a);
            match &mut self.live {
                Some(l) if !self.editing => {
                    (a, b) = (0, note[r.clone()].chars().count());
                    l.range = r;
                }
                _ => (a, b) = (note[..r.start].chars().count(), note[..r.end].chars().count()),
            }
        }
        let typed = self.typed(i);
        let Some((text, na, nb)) = editor::apply(id, &typed, a, b) else { return };
        if self.in_cell().is_some() && text.matches('\n').count() > typed.matches('\n').count() {
            self.status = "That doesn't fit in a table cell".into();
            return;
        }
        let table = !self.editing && matches!(id, "table" | "list-table");
        if table {
            self.undo.push(self.vault.notes[i].text.clone());
        }
        if editor::is_wrap(id) {
            self.brush = editor::find(id).map(|c| c.id);
        }
        self.set_typed(i, &text);
        set_cursor(ctx, eid, na, nb);
        self.type_on = true;
        // A new table is typed in cell by cell from the start.
        let r = self.span(i);
        let new = markdown::blocks(&self.vault.notes[i].text, true, self.set.is(F::Strict)).into_iter().rfind(|b| b.start >= r.start && b.end <= r.end && self.vault.notes[i].text[b.clone()].starts_with('|'));
        if let Some(t) = new.filter(|_| table) {
            self.begin(ctx, i, t, At::Char(0));
        }
    }

    /// How the text at the cursor is formatted, for the toolbar.
    pub fn look(&self, ctx: &egui::Context) -> editor::Look {
        let Some(i) = self.current.filter(|_| self.editing || self.live.is_some()) else { return Default::default() };
        let (a, b) = cursor(ctx, self.editor_id(i)).unwrap_or((0, 0));
        editor::look(&self.typed(i), a, b)
    }

    /// Move the cursor to the end of its line. Returns whether that line is empty.
    pub fn go_to_line_end(&mut self, ctx: &egui::Context) -> bool {
        let Some(i) = self.current else { return true };
        if !self.editing && self.live.is_none() {
            self.begin_last(ctx, i);
        }
        let eid = self.editor_id(i);
        let text = self.typed(i);
        let at = char_byte(&text, cursor(ctx, eid).map_or(usize::MAX, |c| c.1));
        let end = text[at..].find('\n').map_or(text.len(), |k| at + k);
        let start = text[..end].rfind('\n').map_or(0, |k| k + 1);
        let (empty, c) = (text[start..end].trim().is_empty(), text[..end].chars().count());
        set_cursor(ctx, eid, c, c);
        empty
    }

    // ------------------------------------------------------------ the page

    pub fn note_body(&mut self, ui: &mut egui::Ui, i: usize) {
        let p = pal();
        let avail = ui.available_width() - ui.spacing().scroll.allocated_width();
        let width = if self.narrow {
            avail - 32.0
        } else if !self.set.is(F::Readable) {
            avail - 80.0
        } else if self.on("custom-note-width") {
            (avail * self.note_width() / 100.0).clamp(280.0_f32.min(avail - 40.0), avail - 40.0)
        } else {
            700.0_f32.min(avail - 40.0)
        };
        let pad = ((avail - width) / 2.0).max(0.0);
        if std::mem::take(&mut self.focus_note) {
            if self.editing {
                ui.memory_mut(|m| m.request_focus(self.editor_id(i)));
            } else {
                self.begin_last(ui.ctx(), i);
            }
        }
        // Under everything else on the page, so it only gets the clicks nothing else takes.
        let empty = ui.interact(ui.max_rect(), egui::Id::unique("note-empty"), egui::Sense::click()).clicked();
        let piece = self.serial;
        let mut area = egui::ScrollArea::vertical().id_salt(("note", &self.vault.notes[i].name)).auto_shrink([false, false]);
        if std::mem::take(&mut self.to_top) {
            area = area.vertical_scroll_offset(0.0);
        }
        let mut renamed = false;
        let mut command = None;
        area.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.add_space(24.0);
                    if self.set.is(F::Title) {
                        let title = egui::TextEdit::singleline(&mut self.rename).id(egui::Id::unique("title")).font(bold(26.0)).margin(egui::Margin::ZERO).frame(egui::Frame::NONE).desired_width(width).text_color(p.text);
                        renamed = ui.add(title).lost_focus();
                        if self.set.is(F::Divider) {
                            ui.add_space(16.0);
                            let (r, _) = ui.allocate_exact_size(Vec2::new(width, 2.0), egui::Sense::hover());
                            ui.painter().rect_filled(r, 0.0, p.border);
                            ui.add_space(24.0);
                        } else {
                            ui.add_space(10.0);
                        }
                    }
                    if self.editing {
                        command = self.editor(ui, i, 1);
                        ui.add_space(80.0);
                    } else {
                        command = self.reader(ui, i);
                    }
                });
            });
        });
        // A click on empty space unselects, like the original.
        if empty && self.editing {
            let eid = self.editor_id(i);
            if let Some((_, end)) = cursor(ui.ctx(), eid).filter(|c| c.0 != c.1) {
                set_cursor(ui.ctx(), eid, end, end);
            }
        } else if empty && self.serial == piece {
            self.live = None;
            self.slash = None;
            ui.ctx().request_repaint();
        }
        // Last, because both can change which note `i` is.
        if let Some(k) = command {
            self.accept_slash(ui.ctx(), i, k);
        }
        if renamed {
            self.rename_current();
        }
    }

    fn line_number(&self, ui: &egui::Ui, y: f32, n: usize) {
        if self.set.is(F::Numbers) {
            let x = ui.max_rect().left() - 12.0;
            ui.painter().text(Pos2::new(x, y), egui::Align2::RIGHT_TOP, n, FontId::proportional(self.set.font_size * 0.8), pal().faint);
        }
    }

    // ------------------------------------------------------------ reading view

    /// The formatted note. Returns the "/" command picked, if any.
    fn reader(&mut self, ui: &mut egui::Ui, i: usize) -> Option<usize> {
        let ctx = ui.ctx().clone();
        let text = self.vault.notes[i].text.clone();
        if self.live.as_ref().is_some_and(|l| text.get(l.range.clone()).is_none()) {
            self.live = None;
        }
        let strict = self.set.is(F::Strict);
        let mut parts: Vec<(Range<usize>, bool)> = Vec::new();
        match &self.live {
            Some(l) if l.cell.is_none() => {
                parts.extend(markdown::blocks(&text[..l.range.start], true, strict).into_iter().map(|r| (r, false)));
                parts.push((l.range.clone(), true));
                let rest = &text[l.range.end..];
                let from = l.range.end + if rest.starts_with("\r\n") { 2 } else { rest.starts_with('\n') as usize };
                parts.extend(markdown::blocks(&text[from..], false, strict).into_iter().map(|r| (r.start + from..r.end + from, false)));
            }
            _ => parts.extend(markdown::blocks(&text, true, strict).into_iter().map(|r| (r, false))),
        }
        if text.is_empty() && self.live.is_none() {
            ui.label(RichText::new("This note is empty. Click here to write.").size(self.set.font_size).color(pal().faint));
        }
        let fixation = (self.set.is(F::Bionic)).then_some(0.2 + 0.1 * self.set.fixation as f32);
        let mut opts = markdown::Md { size: self.set.font_size, bionic: fixation, icons: self.on("obsidian-icon-shortcodes"), plugins: true };
        let mut link: Option<String> = None;
        let mut tick: Option<(usize, markdown::Tick)> = None;
        let mut begin: Option<(Range<usize>, At)> = None;
        let mut graph: Option<(Range<usize>, String)> = None;
        let mut delete: Option<Range<usize>> = None;
        if self.player.playing.as_ref().is_some_and(|(_, id)| !text.contains(id)) {
            self.player.playing = None;
        }
        let mut graphs_seen = 0;
        let mut command = None;
        let mut short: Option<(usize, usize, usize)> = None;
        let typed_cell = self.live.as_ref().filter(|l| l.cell.is_some()).map(|l| l.range.clone());
        let mut cell_drawn = false;
        let mut tables = Vec::new();
        let (mut line, mut seen) = (0, 0);
        for (r, is_live) in parts {
            line += text[seen..r.start].matches('\n').count();
            seen = r.start;
            let src = &text[r.clone()];
            let lang = src.trim_start().strip_prefix("```").and_then(|t| t.lines().next()).unwrap_or("").trim().to_lowercase();
            opts.plugins = match lang.as_str() {
                "vid" => true,
                "palette" => self.on("color-palette"),
                "media-tracker" => self.on("media-backlog-tracker"),
                _ => self.on("obsidian-graphs"),
            };
            let is_graph = opts.plugins && blocks::handles(&lang);
            graphs_seen += (is_graph && !is_live) as usize;
            let front = r.start == 0 && src.starts_with("---") && src.contains('\n');
            if front && !is_live && self.set.properties == "hidden" {
                continue;
            }
            // Pieces off the screen only take up the height they had when last drawn, which keeps long notes fast.
            let w = ui.available_width();
            let mut h = std::hash::DefaultHasher::new();
            (src, w.to_bits(), opts.size.to_bits(), fixation.map(f32::to_bits), front, opts.icons, opts.plugins, &self.set.properties).hash(&mut h);
            let key = h.finish();
            let top = ui.cursor().top();
            if is_live {
                command = self.editor(ui, i, line + 1);
                // Rounding to whole pixels can differ a little from the finished text, which would move all lines below.
                let off = self.heights.get(&key).map_or(0.0, |h| top + h + ui.spacing().item_spacing.y - ui.cursor().top());
                if off.abs() < 1.5 {
                    ui.add_space(off);
                }
                continue;
            }
            let clip = ui.clip_rect();
            let is_table = src.trim_start().starts_with('|');
            let cell = typed_cell.clone().filter(|c| is_table && r.start <= c.start && c.end <= r.end);
            if let Some(&height) = self.heights.get(&key).filter(|_| cell.is_none()) {
                if top > clip.bottom() || top + height < clip.top() {
                    ui.allocate_space(Vec2::new(w, height));
                    continue;
                }
            }
            let mut toggled = None;
            let mut cells = Vec::new();
            let id = egui::Id::unique(("block", &self.vault.notes[i].name, r.start));
            let rect = ui
                .scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
                    ui.set_width(w);
                    if is_graph {
                        // Counted instead of named by its place, which moves when text above it changes.
                        let look = blocks::Look { id: egui::Id::unique(("graph", &self.vault.notes[i].name, graphs_seen)), wide: !self.set.is(F::Readable), edit: true, md: opts };
                        match blocks::show(ui, &lang, &blocks::split(src).1, &look, &mut link) {
                            Some(blocks::Edit::Text(new)) => graph = Some((r.clone(), blocks::replace(src, &new))),
                            Some(blocks::Edit::Source) => begin = Some((r.clone(), At::Char(0))),
                            Some(blocks::Edit::Delete) => delete = Some(r.clone()),
                            None => {}
                        }
                    } else if opts.plugins && lang == "palette" {
                        if let Some(new) = graphs::palette(ui, &pal(), &blocks::split(src).1, true) {
                            graph = Some((r.clone(), blocks::replace(src, &new)));
                        }
                    } else if lang == "vid" {
                        graphs::video(ui, &pal(), &blocks::split(src).1, &self.vault.notes[i].name, &mut self.player);
                    } else if is_table {
                        let mut known = std::mem::take(&mut self.heights);
                        let mut edit = |ui: &mut egui::Ui| {
                            cell_drawn = true;
                            command = self.editor(ui, i, 0);
                        };
                        let live = cell.map(|c| (c.start - r.start..c.end - r.start, &mut edit as &mut dyn FnMut(&mut egui::Ui)));
                        cells = markdown::table(ui, src, &opts, &mut link, &mut known, live);
                        self.heights = known;
                    } else if front {
                        properties(ui, src, opts.size, self.set.properties == "source");
                    } else if src.trim().is_empty() {
                        // As tall as a line of text, so it can be clicked and nothing jumps when it is.
                        ui.allocate_space(Vec2::new(w, opts.size * 1.3));
                    } else if strict && !src.starts_with(['|', '>', '`']) {
                        markdown::render(ui, &src.lines().collect::<Vec<_>>().join(" "), &opts, &mut link, &mut toggled);
                    } else {
                        markdown::render(ui, src, &opts, &mut link, &mut toggled);
                    }
                })
                .response
                .rect;
            if self.heights.len() > 100_000 {
                self.heights.clear();
            }
            self.heights.insert(key, rect.height());
            // Headings have space above them.
            let y = if src.starts_with('#') { rect.bottom() - opts.size * 1.5 } else { rect.top() + 2.0 };
            self.line_number(ui, y, line + 1);
            if let Some((n, what)) = toggled {
                tick = Some((line + n, what));
                continue;
            }
            let cells = std::rc::Rc::new(cells);
            if !cells.is_empty() {
                tables.push((id, r.clone(), rect, cells.clone()));
            }
            // Dragging over formatted text selects it, like the original: the piece turns into text with the selection in it.
            let plugin_block = opts.plugins && graphs::LANGS.contains(&lang.as_str());
            // (A finger scrolls instead.) Not while a window above is dragged: it moves off the place where the mouse went down, so that looks free.
            let ours = ctx.dragged_id().and_then(|d| ctx.read_response(d)).is_none_or(|d| d.layer_id == ui.layer_id());
            let drag_origin = ctx.input(|q| q.pointer.press_origin().filter(|_| ours && !q.any_touches() && q.pointer.primary_down() && q.pointer.is_decidedly_dragging()));
            if let Some(o) = drag_origin.filter(|&o| !plugin_block && begin.is_none() && rect.contains(o) && clip.contains(o) && ctx.layer_id_at(o) == Some(ui.layer_id())) {
                if self.live.as_ref().is_none_or(|l| l.drag.is_none()) {
                    if !is_table {
                        begin = Some((r.clone(), At::Drag(o - rect.min)));
                    } else if let Some((c, v)) = self.cell_under(&ctx, i, r.start, &cells, o) {
                        begin = c.map(|c| (c, At::Drag(v)));
                    }
                }
            }
            let Some(pos) = pointer_at(&ctx).filter(|&q| rect.contains(q) && clip.contains(q) && ctx.layer_id_at(q) == Some(ui.layer_id())) else { continue };
            // Plugin blocks have clicks of their own, so they get an edit button (graphs have it in their frame); anything
            // else is edited by clicking it.
            if is_graph {
            } else if plugin_block {
                for (k, icon, label) in [(0.0, "trash", "Delete this block"), (1.0, "code", "Edit this block")] {
                    let b = Rect::from_min_size(rect.right_top() + Vec2::new(-34.0 - 30.0 * k, 8.0), Vec2::splat(26.0));
                    let resp = ui.interact(b, id.with(icon), egui::Sense::click());
                    ui.painter().rect_filled(b, 4.0, if resp.hovered() { pal().hover } else { pal().panel });
                    icons::paint(ui.painter(), b.shrink(5.0), icon, pal().muted);
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                    if resp.clicked() && icon == "trash" {
                        delete = Some(r.clone());
                    } else if resp.clicked() {
                        begin = Some((r.clone(), At::Char(0)));
                    }
                }
            } else if ctx.input(|q| q.pointer.primary_clicked()) && ctx.output(|o| o.cursor_icon) != egui::CursorIcon::PointingHand {
                if !is_table {
                    begin = Some((r, At::Click(pos - rect.min)));
                } else if let Some((c, v)) = self.cell_under(&ctx, i, r.start, &cells, pos) {
                    match c {
                        Some(c) => begin = Some((c, At::Click(v))),
                        None => short = cells.iter().find(|c| c.rect.contains(pos)).map(|c| (r.start, c.row, c.col)),
                    }
                }
            }
        }
        // The note was changed elsewhere and the cell is gone.
        if typed_cell.is_some() && !cell_drawn {
            self.live = None;
        }
        // The empty space under the text starts typing at the end.
        let rest = Vec2::new(ui.available_width(), (ui.clip_rect().bottom() - ui.cursor().top() - 8.0).max(80.0));
        let below = ui.allocate_response(rest, egui::Sense::click()).on_hover_cursor(egui::CursorIcon::Text).clicked();
        // (Last, so they are over the lines beside the table.)
        let mut resize: Option<(Range<usize>, Resize)> = None;
        for (id, r, rect, cells) in tables {
            resize = resize.or(table_buttons(ui, id, rect, &cells).map(|what| (r, what)));
        }
        if let Some((r, what)) = resize.filter(|_| self.vault.notes[i].text == text) {
            let rows = markdown::table_cells(&text[r.clone()]);
            let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
            let (new, row, col) = match what {
                Resize::AddRow => (format!("{}\n|{}", &text[r.clone()], "  |".repeat(columns)), rows.len(), 0),
                Resize::AddColumn => (editor::table_column(&text[r.clone()], None), 0, columns),
                Resize::RemoveColumn(c) => (editor::table_column(&text[r.clone()], Some(c)), 0, c.min(columns.saturating_sub(2))),
            };
            self.undo.push(text.clone());
            self.live = None;
            self.vault.notes[i].text.replace_range(r.clone(), &new);
            self.touch(i);
            // Typing goes on in the new cell, so Ctrl+Z works right away.
            if let Some(c) = self.cell_at(i, r.start, row, col) {
                self.begin(&ctx, i, c, At::End);
            }
        } else if let Some((ln, markdown::Tick::Remove)) = tick.filter(|_| self.vault.notes[i].text == text) {
            let start = text.split_inclusive('\n').take(ln).map(str::len).sum();
            self.remove_line(&ctx, i, start);
        } else if let Some((ln, markdown::Tick::Flip)) = tick {
            let note = &mut self.vault.notes[i];
            let mut lines: Vec<String> = note.text.split('\n').map(String::from).collect();
            if let Some(l) = lines.get_mut(ln) {
                *l = markdown::flip_task(l);
                note.text = lines.join("\n");
                self.touch(i);
            }
        } else if let Some(r) = delete.filter(|_| self.vault.notes[i].text == text) {
            let nl = if text[r.end..].starts_with("\r\n") { 2 } else { text[r.end..].starts_with('\n') as usize };
            self.remove(&ctx, i, r.start..r.end + nl);
        } else if let Some((r, new)) = graph.filter(|_| self.vault.notes[i].text == text) {
            // One step back for Ctrl+Z per round of edits to a block.
            if self.block.replace(r.start) != Some(r.start) {
                self.undo.push(text.clone());
            }
            self.live = None;
            self.vault.notes[i].text.replace_range(r, &new);
            self.touch(i);
        } else if let Some(target) = link {
            let ctrl = ui.input(|i| i.modifiers.command);
            self.open_link(&target, ctrl);
        } else if self.vault.notes[i].text == text {
            // (Ranges are stale if typing changed the note in this same frame.)
            if let Some((r, at)) = begin {
                self.begin(&ctx, i, r, at);
            } else if let Some((table, row, col)) = short {
                if let Some(c) = self.cell_at(i, table, row, col) {
                    self.begin(&ctx, i, c, At::End);
                }
            } else if below {
                self.begin_last(&ctx, i);
            }
        }
        command
    }

    /// The cell of the table at byte `table` that `pos` is in, unless it is over the text being typed in: its range (None if the
    /// row is too short to have it) and where `pos` is from the start of its text.
    fn cell_under(&self, ctx: &egui::Context, i: usize, table: usize, cells: &[markdown::Cell], pos: Pos2) -> Option<(Option<Range<usize>>, Vec2)> {
        if self.in_cell().is_some() && ctx.read_response(self.editor_id(i)).is_some_and(|r| r.rect.contains(pos)) {
            return None;
        }
        let c = cells.iter().find(|c| c.rect.contains(pos))?;
        Some((self.table_at(i, table)?.1.get(c.row)?.get(c.col).cloned(), pos - c.text))
    }

    // ------------------------------------------------------------ typing

    /// Take the typed "/query" out of the note, then run the picked command at that spot.
    fn accept_slash(&mut self, ctx: &egui::Context, i: usize, k: usize) {
        let Some(s) = self.slash.take() else { return };
        let Some(cmd) = find_commands(&s.query).get(k).copied() else { return };
        let mut text = self.typed(i).to_string();
        text.replace_range(char_byte(&text, s.start)..char_byte(&text, s.start + s.query.chars().count() + 1), "");
        self.set_typed(i, &text);
        set_cursor(ctx, self.editor_id(i), s.start, s.start);
        self.run(ctx, cmd.id);
        ctx.request_repaint();
    }

    /// Keys and characters that do more than land in the text: list items, pairs, links pasted over a selection, 4-space tabs.
    fn typing_aids(&mut self, ctx: &egui::Context, i: usize, eid: egui::Id) {
        let Some((a, b)) = cursor(ctx, eid) else { return };
        let text = self.typed(i).to_string();
        let (ba, bb) = (char_byte(&text, a), char_byte(&text, b));
        let none = ctx.input(|q| q.modifiers.is_none());
        let mut new: Option<(String, usize, usize)> = None;
        if a == b && none && ctx.input(|q| q.key_pressed(Key::Enter)) {
            let code = ["```", "$$"].iter().any(|m| text.trim_start().starts_with(m));
            let (t, at, more) = if self.editing || code { (text.clone(), a, 0) } else { editor::split_marks(&text, a) };
            let mut line = Some(self.set.is(F::SmartLists)).filter(|on| *on).and_then(|_| editor::next_item(&t, at));
            if line.is_none() && (at, more) != (a, 0) {
                let k = char_byte(&t, at);
                line = Some((format!("{}\n{}", &t[..k], &t[k..]), at + 1));
            }
            new = line.map(|(t, c)| (t, c + more, c + more));
            if new.is_some() {
                ctx.input_mut(|q| q.consume_key(Modifiers::NONE, Key::Enter));
            }
        }
        if new.is_none() && a == b && none && !self.set.is(F::Tabs) && ctx.input_mut(|q| q.consume_key(Modifiers::NONE, Key::Tab)) {
            new = Some((format!("{}    {}", &text[..ba], &text[ba..]), a + 4, a + 4));
        }
        if new.is_none() {
            let (brackets, marks, urls) = (self.set.is(F::Pair), self.set.is(F::PairMarkdown), self.on("url-into-selection"));
            new = ctx.input_mut(|q| {
                let (k, n) = q.events.iter().enumerate().find_map(|(k, e)| match e {
                    egui::Event::Text(s) if s.chars().count() == 1 => editor::pair(s.chars().next()?, &text, a, b, brackets, marks).map(|n| (k, n)),
                    egui::Event::Paste(s) if urls && a != b && s.trim().starts_with("http") && !s.trim().contains(' ') => {
                        let link = format!("[{}]({})", &text[ba..bb], s.trim());
                        let end = a + link.chars().count();
                        Some((k, (format!("{}{link}{}", &text[..ba], &text[bb..]), end, end)))
                    }
                    _ => None,
                })?;
                q.events.remove(k);
                Some(n)
            });
        }
        if let Some((t, na, nb)) = new {
            self.set_typed(i, &t);
            set_cursor(ctx, eid, na, nb);
        }
    }

    /// Enter and Tab go through a table's cells; Shift+Enter starts a new line in one.
    fn cell_keys(&mut self, ctx: &egui::Context, i: usize, eid: egui::Id) -> Option<(Range<usize>, At)> {
        let pressed = |m, k| ctx.input_mut(|q| q.consume_key(m, k));
        if pressed(Modifiers::SHIFT, Key::Enter) {
            let (a, b) = cursor(ctx, eid)?;
            let text = self.typed(i).to_string();
            let (text, at, more) = if a == b { editor::split_marks(&text, a) } else { (text, a, 0) };
            let (text, a, _) = editor::apply("text:\n", &text, at, at + b - a)?;
            self.set_typed(i, &text);
            set_cursor(ctx, eid, a + more, a + more);
            return None;
        }
        let to = if pressed(Modifiers::SHIFT, Key::Tab) {
            self.step(i, 0, -1, false)
        } else if pressed(Modifiers::NONE, Key::Tab) {
            self.step(i, 0, 1, true)
        } else if pressed(Modifiers::NONE, Key::Enter) {
            self.step(i, 1, 0, true)
        } else {
            None
        };
        to.map(|c| (c, At::End))
    }

    /// Keys that act on the note around the piece being typed in. Returns where to type next.
    fn live_keys(&mut self, ctx: &egui::Context, i: usize, eid: egui::Id) -> Option<(Range<usize>, At)> {
        let r = self.span(i);
        let text = &self.vault.notes[i].text;
        let (a, b) = cursor(ctx, eid)?;
        let len = text[r.clone()].chars().count();
        let pressed = |m, k| ctx.input_mut(|q| q.consume_key(m, k));
        let cell = self.in_cell().is_some();
        let inner = if cell { 0..r.len() } else { markdown::inner(&text[r.clone()]) };
        let first = text[r.start..r.start + inner.start].chars().count();
        // Backspace at the start of a heading, list item or quote makes it plain text.
        if first > 0 && (a, b) == (first, first) && inner.end == r.len() && pressed(Modifiers::NONE, Key::Backspace) {
            self.vault.notes[i].text.replace_range(r.start..r.start + inner.start, "");
            self.touch(i);
            return Some((r.start..r.end - inner.start, At::Char(0)));
        }
        if !cell && pressed(Modifiers::COMMAND, Key::A) {
            return Some((0..text.len(), At::All));
        }
        if !cell && (a, b) == (0, 0) && r.start > 0 && pressed(Modifiers::NONE, Key::Backspace) {
            // Join with the piece before.
            let nl = if text[..r.start].ends_with("\r\n") { 2 } else { 1 };
            let cut = r.start - nl;
            if let Some((t, _)) = self.table_at(i, cut) {
                // Text can't join a table: only an empty line goes.
                if r.is_empty() {
                    self.vault.notes[i].text.replace_range(cut..r.start, "");
                    self.touch(i);
                }
                return Some((t, At::End));
            }
            let start = self.block_at(i, cut).start.min(cut);
            let at = text[start..cut].chars().count();
            self.vault.notes[i].text.replace_range(cut..r.start, "");
            self.touch(i);
            return Some((start..r.end - nl, At::Char(at)));
        }
        if !cell && a == len && b == len && r.end < text.len() && pressed(Modifiers::NONE, Key::Delete) {
            let nl = if text[r.end..].starts_with("\r\n") { 2 } else { 1 };
            if !r.is_empty() && self.table_at(i, r.end + nl).is_some() {
                return None;
            }
            let end = self.block_at(i, r.end + nl).end.max(r.end + nl);
            self.vault.notes[i].text.replace_range(r.end..r.end + nl, "");
            self.touch(i);
            return Some((r.start..end - nl, At::Char(len)));
        }
        // Undo past the start of this piece: back to the note as it was before.
        if ctx.input(|q| q.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Z, pressed: true, modifiers: m, .. } if m.command && !m.shift))) {
            let st = TextEditState::load(ctx, eid)?;
            let now = (st.cursor.char_range()?, self.typed(i));
            if !st.undoer().has_undo(&now) {
                let text = text.clone();
                while let Some(old) = self.undo.pop() {
                    if old != text {
                        pressed(Modifiers::COMMAND, Key::Z);
                        // Where the two first differ is where the undone typing was.
                        let at = old.char_indices().zip(text.chars()).find(|((_, x), y)| x != y).map(|((k, _), _)| k).unwrap_or(old.len().min(text.len()));
                        self.vault.notes[i].text = old;
                        self.touch(i);
                        let r = self.block_at(i, at);
                        let ch = self.vault.notes[i].text[r.start..at.max(r.start)].chars().count();
                        return Some((r, At::Char(ch)));
                    }
                }
            }
        }
        None
    }

    /// The text box: the whole note, or in reading view the piece being typed in. `first` is the number of its first line.
    /// Returns the "/" command picked, if any.
    fn editor(&mut self, ui: &mut egui::Ui, i: usize, first: usize) -> Option<usize> {
        let ctx = ui.ctx().clone();
        let eid = self.editor_id(i);
        let cell = self.in_cell();
        let focused = ctx.memory(|m| m.has_focus(eid));
        let was = if self.editing { String::new() } else { self.typed(i).to_string() };
        let origin = ui.cursor().min;
        // "/" menu keys go to the menu, not the text.
        let mut pick: Option<usize> = None;
        let mut go = None;
        let mut leave = false;
        if let Some(s) = &mut self.slash {
            let [up, down, enter, tab, esc] = ctx.input_mut(|q| [Key::ArrowUp, Key::ArrowDown, Key::Enter, Key::Tab, Key::Escape].map(|k| q.consume_key(Modifiers::NONE, k)));
            let n = find_commands(&s.query).len();
            if down && n > 0 {
                s.sel = (s.sel + 1) % n;
            }
            if up && n > 0 {
                s.sel = (s.sel + n - 1) % n;
            }
            if (enter || tab) && n > 0 {
                pick = Some(s.sel.min(n - 1));
            }
            if esc {
                self.slash_off = self.slash.take().map(|s| s.start);
                ctx.memory_mut(|m| m.request_focus(eid)); // egui takes the keyboard away on Escape
            }
        } else if focused {
            if cell.is_some() {
                go = self.cell_keys(&ctx, i, eid);
            }
            self.typing_aids(&ctx, i, eid);
            if cell.is_none() {
                self.split_live(&ctx, i, &was);
            }
            let eid = self.editor_id(i);
            if !self.editing && go.is_none() {
                go = self.live_keys(&ctx, i, eid);
            }
        } else if !self.editing && ctx.memory(|m| m.focused().is_none()) && self.palette.is_none() && self.board.is_none() && self.picker.is_none() && self.settings.is_none() && self.confirm_delete.is_none() && self.ask.is_none() {
            // (egui has already taken the keyboard away.)
            leave = ctx.input_mut(|q| q.consume_key(Modifiers::NONE, Key::Escape));
        }
        // Hide the pointer while typing.
        if self.set.is(F::HidePointer) {
            let (typing, moved) = ctx.input(|q| (q.events.iter().any(|e| matches!(e, egui::Event::Text(_))), q.pointer.delta() != Vec2::ZERO));
            self.hide_cursor = (self.hide_cursor || (typing && focused)) && !moved;
        }
        // Keys above may have joined pieces: draw the joined one right away, so nothing flickers.
        if let Some((r, at)) = go {
            self.begin(&ctx, i, r, at);
            ctx.request_repaint();
        }
        let eid = self.editor_id(i);
        // The cursor stays between the marks at the ends of the line, which are drawn beside the text.
        let cell = self.in_cell();
        let edge = if self.editing || cell.is_some() { 0..usize::MAX } else {
            let t = self.typed(i);
            let r = markdown::inner(&t);
            t[..r.start].chars().count()..t[..r.end].chars().count()
        };
        if let Some((a, b)) = cursor(&ctx, eid).filter(|c| focused && (c.0 < edge.start || c.1 > edge.end)) {
            set_cursor(&ctx, eid, a.clamp(edge.start, edge.end), b.clamp(edge.start, edge.end));
        }
        let before = cursor(&ctx, eid);
        let selected = TextEditState::load(&ctx, eid).and_then(|s| s.cursor.char_range()).filter(|r| r.primary != r.secondary);
        let mut text = self.typed(i).to_string();
        // Reading view keeps the text formatted while typing (Live Preview). Until a click is placed, no marks show, so the
        // click lands where it was on the formatted text.
        let sel = before.filter(|_| self.live.as_ref().is_none_or(|l| l.click.is_none()));
        let size = self.set.font_size - if cell.is_some() { 1.0 } else { 0.0 };
        let bionic = self.set.is(F::Bionic).then_some(0.2 + 0.1 * self.set.fixation as f32).filter(|_| cell != Some(true));
        // One aligned line stays where it is while typing.
        let (align, justify) = if cell.is_some() { (ui.layout().horizontal_align(), false) } else if self.editing || text.contains('\n') { (egui::Align::Min, false) } else { let a = markdown::align_of(text.trim_start()); (a.1, a.2) };
        let mut live_preview = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
            let mut job = markdown::live_job(buf.as_str(), size, sel, bionic, cell);
            job.wrap.max_width = wrap;
            job.halign = align;
            job.justify = justify;
            let mut galley = ui.fonts_mut(|f| f.layout_job(job));
            // egui only shows the selection while typing goes to the text, not while a menu is open.
            if let Some(s) = selected.filter(|_| !focused) {
                egui::text_selection::visuals::paint_text_selection(&mut galley, ui.visuals(), &s, None);
            }
            galley
        };
        let mut edit = egui::TextEdit::multiline(&mut text).id(eid).font(FontId::proportional(size)).frame(egui::Frame::NONE).margin(egui::Margin::ZERO);
        if !self.editing {
            edit = edit.layouter(&mut live_preview).align(egui::Align2([align, egui::Align::Min]));
        }
        let edit = edit.desired_width(f32::INFINITY).desired_rows(if self.editing { 24 } else { 1 }).lock_focus(true);
        let mut ticked = None;
        let mut out = if self.editing || cell.is_some() { edit.show(ui) } else { markdown::framed(ui, &was, size, &mut ticked, |ui| edit.show(ui)) };
        if out.response.changed() {
            self.set_typed(i, &text);
            // (egui has stored the new cursor already.)
            if cell.is_none() {
                self.split_live(&ctx, i, &was);
            }
            if self.editor_id(i) != eid {
                return None;
            }
        }
        match ticked {
            Some(markdown::Tick::Flip) => self.set_typed(i, &markdown::flip_task(&text)),
            Some(markdown::Tick::Remove) => {
                self.remove_line(&ctx, i, self.span(i).start);
                return None;
            }
            None => {}
        }
        // egui forgets the selection when the keyboard goes elsewhere, but the toolbar's menus are meant for it.
        if selected.is_some() && !ctx.memory(|m| m.has_focus(eid)) {
            out.state.cursor.set_char_range(selected);
            out.state.clone().store(&ctx, eid);
        }
        // After a toolbar button typing goes on here. (Not sooner: a click outside the text just took the keyboard away.)
        if std::mem::take(&mut self.type_on) {
            ctx.memory_mut(|m| m.request_focus(eid));
            ctx.request_repaint();
        }
        // The marks follow the cursor: draw again when it moved.
        if !self.editing && out.cursor_range.map(|r| (r.primary.index.0.min(r.secondary.index.0), r.primary.index.0.max(r.secondary.index.0))) != before {
            ctx.request_repaint();
        }
        if let Some(v) = self.live.as_mut().and_then(|l| l.click.take()) {
            let mut c = out.galley.cursor_from_pos(origin + v - out.galley_pos);
            let at = char_byte(&text, c.index.0);
            let at = if cell.is_some() { at } else { markdown::past_quote(&text, at) };
            c.index = text[..at].chars().count().into();
            // What was clicked stays under the mouse, also when the piece typed in before got higher or lower.
            if let Some(y) = self.live.as_mut().and_then(|l| l.hold.take()) {
                let row = out.galley.pos_from_cursor(c).translate(out.galley_pos.to_vec2());
                let off = (y - row.bottom()).max(0.0) + (y - row.top()).min(0.0);
                if off.abs() > 1.0 {
                    ui.scroll_with_delta_animation(Vec2::new(0.0, off), egui::style::ScrollAnimation::none());
                    ctx.request_discard("the clicked text moved");
                }
            }
            set_cursor(&ctx, eid, c.index.0, c.index.0);
            if let Some(l) = self.live.as_mut().filter(|l| l.drag == Some(usize::MAX)) {
                l.drag = Some(c.index.0);
            }
            ctx.request_repaint();
        }
        if !self.editing {
            self.drag_select(&ctx, i, eid, &out);
        }
        if self.set.is(F::Numbers) && cell.is_none() {
            let mut n = first;
            let mut fresh = true;
            for row in &out.galley.rows {
                let y = out.galley_pos.y + row.pos.y;
                if fresh && ui.clip_rect().y_range().contains(y) {
                    self.line_number(ui, y + 2.0, n);
                }
                fresh = row.ends_with_newline;
                n += fresh as usize;
            }
        }
        // Commander: editor right-click menu. A right-click keeps the selection the menu is meant for.
        let mut menu_cmd: Option<&'static str> = None;
        if self.on("cmdr") {
            if selected.is_some() && ctx.input(|q| q.pointer.button_pressed(egui::PointerButton::Secondary)) {
                out.state.cursor.set_char_range(selected);
                out.state.clone().store(&ctx, eid);
            }
            // A long press is the right-click here, and its touch took the selection away.
            #[cfg(target_os = "android")]
            {
                let held = egui::Id::unique("held selection");
                if ctx.input(|q| q.pointer.any_pressed()) {
                    ctx.data_mut(|d| d.insert_temp(held, selected));
                }
                if let Some(s) = ctx.data(|d| d.get_temp::<Option<egui::text::CCursorRange>>(held)).flatten().filter(|_| out.response.response.secondary_clicked()) {
                    out.state.cursor.set_char_range(Some(s));
                    out.state.clone().store(&ctx, eid);
                }
            }
            out.response.response.context_menu(|ui| {
                #[cfg(target_os = "android")]
                for (label, event) in [("Cut", Some(egui::Event::Cut)), ("Copy", Some(egui::Event::Copy)), ("Paste", None)] {
                    if ui.button(label).clicked() {
                        ctx.memory_mut(|m| m.request_focus(eid)); // in time for the event
                        match event {
                            Some(e) => android::send(e),
                            None => android::paste(),
                        }
                        ui.close();
                    }
                }
                for id in ["list-table", "bold", "italic", "table"] {
                    let c = editor::find(id).unwrap();
                    if ui.button(c.name.trim_start_matches("Editing Toolbar: ")).clicked() {
                        menu_cmd = Some(c.id);
                        ui.close();
                    }
                }
            });
        }
        if let Some(c) = menu_cmd {
            self.edit(&ctx, c);
            return None;
        }
        if leave {
            self.live = None;
            self.slash = None;
            return None;
        }
        // Arrow keys at the edge of the piece go on to the next one.
        if let (false, true, None, Some((a, b))) = (self.editing, focused, &self.slash, before.filter(|c| c.0 == c.1)) {
            let mut r = self.span(i);
            let row = out.galley.layout_from_cursor(CCursor::new(a)).row;
            let last = b >= text.chars().count().min(edge.end);
            let [up, down, left, right] = ctx.input(|q| [Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight].map(|k| q.modifiers.is_none() && q.key_pressed(k)));
            if cell.is_some() {
                let (above, below) = (up && row == 0, down && row + 1 == out.galley.rows.len());
                let (before, after) = (left && a == 0, right && last);
                if above || below || before || after {
                    if let Some(c) = self.step(i, below as isize - above as isize, after as isize - before as isize, false) {
                        self.begin(&ctx, i, c, if before || above { At::End } else { At::Char(0) });
                        return None;
                    }
                    // Out of the table.
                    r = self.block_at(i, r.start);
                }
            }
            let note = &self.vault.notes[i].text;
            if r.start > 0 && ((up && row == 0) || (left && a <= edge.start)) {
                let end = r.start - if note[..r.start].ends_with("\r\n") { 2 } else { 1 };
                let prev = self.block_at(i, end);
                self.begin(&ctx, i, prev, At::End);
                return None;
            }
            if r.end < note.len() && ((down && row + 1 == out.galley.rows.len()) || (right && last)) {
                let start = r.end + if note[r.end..].starts_with("\r\n") { 2 } else { 1 };
                let next = self.block_at(i, start);
                self.begin(&ctx, i, next, At::Char(0));
                return None;
            }
        }
        self.slash_menu(&ctx, i, &out, pick)
    }

    /// While a drag is held in reading view, the selection follows the mouse, and the pieces above and below join the
    /// text being typed in as the mouse reaches them, so a selection can cover several of them.
    fn drag_select(&mut self, ctx: &egui::Context, i: usize, eid: egui::Id, out: &egui::text_edit::TextEditOutput) {
        let (held, origin, p) = ctx.input(|q| (q.pointer.primary_down(), q.pointer.press_origin(), q.pointer.interact_pos()));
        let Some(l) = self.live.as_mut() else { return };
        if !held {
            l.drag = None;
            return;
        }
        // A drag that began inside this text box.
        if l.drag.is_none() && out.response.response.drag_started() {
            l.drag = origin.map(|o| out.galley.cursor_from_pos(o - out.galley_pos).index.0);
        }
        let (Some(anchor), Some(p)) = (l.drag.filter(|&a| a != usize::MAX), p) else { return };
        let c = out.galley.cursor_from_pos(p - out.galley_pos).index.0;
        set_cursor(ctx, eid, anchor, c);
        if l.cell.is_some() {
            return;
        }
        let r = l.range.clone();
        let text = &self.vault.notes[i].text;
        let rect = out.response.response.rect;
        if p.y > rect.bottom() && r.end < text.len() {
            let start = r.end + if text[r.end..].starts_with("\r\n") { 2 } else { 1 };
            let end = self.block_at(i, start).end.max(start);
            self.live.as_mut().unwrap().range = r.start..end;
        } else if p.y < rect.top() && r.start > 0 {
            let end = r.start - if text[..r.start].ends_with("\r\n") { 2 } else { 1 };
            let start = self.block_at(i, end).start.min(end);
            let shift = text[start..r.start].chars().count();
            let l = self.live.as_mut().unwrap();
            l.range = start..r.end;
            l.drag = Some(anchor + shift);
            set_cursor(ctx, eid, anchor + shift, c + shift);
        }
        ctx.request_repaint();
    }

    /// The menu under a "/query" right before the cursor (at the start of a line or after a space).
    fn slash_menu(&mut self, ctx: &egui::Context, i: usize, out: &egui::text_edit::TextEditOutput, pick: Option<usize>) -> Option<usize> {
        if !self.set.is(F::Slash) {
            return None;
        }
        let cursor = out.cursor_range.filter(|r| r.primary == r.secondary).map(|r| r.primary.index.0);
        self.slash = match (cursor, out.response.has_focus()) {
            (Some(c), true) => {
                let before: String = self.typed(i).chars().take(c).collect();
                let line = before.rsplit('\n').next().unwrap_or("");
                line.rfind('/').and_then(|k| {
                    let q = &line[k + 1..];
                    let ok = (k == 0 || line[..k].ends_with(' ') || line[..k].ends_with('\t')) && !q.contains(' ') && q.chars().count() <= 30;
                    ok.then(|| {
                        let start = c - q.chars().count() - 1;
                        let at = out.galley_pos + out.galley.pos_from_cursor(CCursor::new(c)).left_bottom().to_vec2();
                        let old = self.slash.as_ref();
                        let sel = old.filter(|s| s.start == start && s.query == q).map(|s| s.sel).unwrap_or(0);
                        Slash { start, query: q.to_string(), sel, at, rect: old.map(|s| s.rect).unwrap_or(Rect::NOTHING) }
                    })
                })
            }
            // Pressing the mouse on the menu takes the focus off the note; the menu must outlive that to be clicked.
            _ => self.slash.take().filter(|s| ctx.pointer_interact_pos().is_some_and(|q| s.rect.contains(q))),
        };
        if self.slash_off.is_some() && self.slash.as_ref().map(|s| s.start) == self.slash_off {
            self.slash = None;
        } else {
            self.slash_off = None;
        }
        let s = self.slash.as_mut()?;
        let matches = find_commands(&s.query);
        let p = pal();
        let mut clicked = pick;
        let menu = egui::Area::new(egui::Id::unique("slash")).fixed_pos(s.at + Vec2::new(0.0, 4.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(320.0);
                if matches.is_empty() {
                    ui.label(RichText::new("No commands found.").color(p.faint));
                }
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for (k, c) in matches.iter().enumerate() {
                        let r = command_row(ui, c, k == s.sel, &p);
                        if k == s.sel {
                            r.scroll_to_me(None);
                        }
                        if r.clicked() {
                            clicked = Some(k);
                        }
                    }
                });
            });
        });
        s.rect = menu.response.rect;
        clicked
    }
}

/// The properties at the top of a note (YAML between two "---" lines), as a list or as written.
fn properties(ui: &mut egui::Ui, src: &str, size: f32, source: bool) {
    let p = pal();
    if source {
        ui.label(RichText::new(src).monospace().size(size - 2.0).color(p.muted));
        return;
    }
    ui.label(RichText::new("Properties").font(bold(size)).color(p.text));
    let lines: Vec<&str> = src.lines().collect();
    for l in &lines[1..lines.len() - 1] {
        ui.horizontal(|ui| match l.split_once(':').filter(|_| !l.starts_with([' ', '-'])) {
            Some((k, v)) => {
                ui.add_sized([140.0, size * 1.4], egui::Label::new(RichText::new(k).size(size - 2.0).color(p.muted)).halign(egui::Align::Min).truncate());
                ui.label(RichText::new(v.trim()).size(size - 2.0).color(p.text));
            }
            None => {
                ui.add_space(146.0);
                ui.label(RichText::new(l.trim()).size(size - 2.0).color(p.text));
            }
        });
    }
    ui.add_space(8.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Clicking into a line and out of it moves no letter, on any kind of screen.
    #[test]
    fn letters_stay_where_they_are() {
        let long = "words that go on until the **line is full** and must wrap to the [next one](https://a.b/c), twice if that can be managed at all, so more `words` and _more_ words, ";
        let lines = [
            "plain words", "a **bold** and *italic* and ***both*** end", "# Head **x** end", "### Head *x* `code` ==mark== [l](https://a.b)", "- item **b** and `code` end", "    - deep [[N|lab]] end", "- [ ] task ~~s~~ <u>u</u>", "12. num **b**",
            "<span style=\"color:red\">red</span> <span style=\"font-size:28px\">big</span> small", "x<sup>2</sup> H<sub>2</sub>O #tag end", "see https://a.b/c_d and \\*x\\* 😀 end", "<center>mid **b** [l](https://a.b)</center>", "<p align=\"right\">right `c` *i*</p>",
            "> quote **b** `c`", "a <b>half **x**", "half</span> y", "", "> one **b**\n> two `c`\n> three", "", &long.repeat(2), &format!("- {long}"), &format!("<p align=\"justify\">{long}</p>"), "| a | b |\n| --- | --: |\n| x **b** `c` | 12 |\n| y | [l](https://a.b) z |", "after",
        ];
        for scale in [1.0, 1.25, 1.5] {
            let ctx = egui::Context::default();
            fonts(&ctx);
            let mut app = App::new(Some(PathBuf::from("unused.png")));
            app.left_open = false;
            let i = app.vault.create("Still", &lines.join("\n")).unwrap();
            app.select(Some(i), false);
            // The letters of the note (not the hidden marks), and where they are.
            let frame = |app: &mut App, events: Vec<egui::Event>| {
                let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 1200.0)));
                let screen = egui::ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() };
                let viewports = [(egui::ViewportId::ROOT, screen)].into_iter().collect();
                let mut out = ctx.run_ui(egui::RawInput { screen_rect, events, viewports, ..Default::default() }, |ui| app.draw(ui));
                out.textures_delta.clear();
                assert_eq!(out.pixels_per_point, scale);
                let mut all = Vec::new();
                for s in &out.shapes {
                    let egui::Shape::Text(t) = &s.shape else { continue };
                    for r in &t.galley.rows {
                        for g in r.glyphs.iter().filter(|g| g.font_height > 5.0 && !g.chr.is_whitespace()) {
                            let p = t.pos + r.pos.to_vec2() + g.pos.to_vec2();
                            if p.y > 220.0 && p.y < 1130.0 && p.x > 0.0 {
                                all.push((g.chr, p));
                            }
                        }
                    }
                }
                all
            };
            let mut still = Vec::new();
            for _ in 0..6 {
                still = frame(&mut app, vec![]);
            }
            let text = app.vault.notes[i].text.clone();
            let mut worst = Vec::new();
            for r in markdown::blocks(&text, true, false).into_iter().filter(|r| !r.is_empty()) {
                let parts = app.table_at(i, r.start).map_or(vec![r.clone()], |t| t.1.concat());
                for r in parts {
                    app.begin(&ctx, i, r.clone(), At::Char(text[r.clone()].chars().count()));
                    let mut now = Vec::new();
                    for _ in 0..4 {
                        now = frame(&mut app, vec![]);
                    }
                    let off = |(c, p): &(char, Pos2)| now.iter().filter(|n| n.0 == *c).map(|n| (n.1 - *p).length()).fold(99.0, f32::min);
                    let far = still.iter().map(|g| (off(g), g)).fold((0.0, &still[0]), |a, b| if b.0 > a.0 { b } else { a });
                    worst.push((far.0, *far.1, text[r].chars().take(40).collect::<String>()));
                    app.live = None;
                    frame(&mut app, vec![]);
                }
            }
            worst.retain(|w| w.0 > 0.1);
            assert!(worst.is_empty(), "scale {scale}: {worst:#?}");
        }
    }

    /// A to-do's box is level with its words; a done one can be thrown away with the trash can beside it, and only a done one.
    #[test]
    fn done_tasks_can_be_removed() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        app.left_open = false;
        let trash = icons::library().iter().find(|i| i.0 == "trash").unwrap().1.to_string();
        // Where each text is drawn.
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 900.0)));
            let mut out = ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| app.draw(ui));
            out.textures_delta.clear();
            let texts = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect())) } else { None });
            let texts: Vec<(String, Rect)> = texts.collect();
            let boxes: Vec<Rect> = out.shapes.iter().filter_map(|s| if let egui::Shape::Rect(r) = &s.shape { Some(r.rect) } else { None }).collect();
            (texts, boxes)
        };
        for (nl, first, last) in [("\n", "Hxe", "Hxd"), ("\r\n", "Hxe", "Hxd")] {
            let note = [format!("- [ ] {first}"), "- [x] Hxt".into(), "> - [x] Hxq".into(), format!("- [x] {last}")].join(nl);
            let i = app.vault.create(&format!("Tasks{}", nl.len()), &note).unwrap();
            app.select(Some(i), false);
            app.live = None;
            // The box left of a line's words.
            let find = |app: &mut App, word: &str| {
                (0..3).for_each(|_| _ = frame(app, vec![egui::Event::PointerMoved(Pos2::new(990.0, 890.0))]));
                let (texts, boxes) = frame(app, vec![]);
                let t = texts.iter().rfind(|t| t.0.contains(word)).unwrap_or_else(|| panic!("no {word}: {texts:?}")).1;
                let near = |b: &&Rect| b.width() > 12.0 && b.width() < 30.0 && b.y_range().contains(t.center().y) && b.right() < t.right() && b.left() > t.left() - 60.0;
                (*boxes.iter().find(near).unwrap_or_else(|| panic!("no box at {t:?}")), t)
            };
            let has_can = |app: &mut App, at: Pos2| {
                frame(app, vec![egui::Event::PointerMoved(at)]);
                frame(app, vec![]).0.iter().find(|t| t.0 == trash && t.1.y_range().contains(at.y)).map(|t| t.1.center())
            };
            let click = |app: &mut App, pos: Pos2| {
                frame(app, vec![egui::Event::PointerMoved(pos)]);
                for pressed in [true, false] {
                    frame(app, vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
                }
            };
            let (b, t) = find(&mut app, first);
            assert!(b.width() > 16.0 && b.right() < t.left() + 1.0 && (b.center().y - t.center().y).abs() < 2.0, "{b:?} {t:?}");
            assert!(has_can(&mut app, b.center()).is_none(), "not at one that isn't done");
            for word in ["Hxt", "Hxq", last] {
                let (b, _) = find(&mut app, word);
                let can = has_can(&mut app, b.center()).expect("a trash can");
                // It stays while the mouse goes there.
                assert!(can.x < b.left() && has_can(&mut app, b.left_center().lerp(can, 0.5)).is_some());
                click(&mut app, can);
                assert!(!app.vault.notes[i].text.contains(word), "{word}: {}", app.vault.notes[i].text);
                if word == "Hxt" {
                    let was = app.vault.notes[i].text.clone();
                    frame(&mut app, vec![egui::Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND }]);
                    assert_eq!(app.vault.notes[i].text, note);
                    app.vault.notes[i].text = was;
                }
                app.live = None;
            }
            assert_eq!(app.vault.notes[i].text, format!("- [ ] {first}"));
            // Ticking still works, and the can works in the line being typed in too.
            let (b, _) = find(&mut app, first);
            click(&mut app, b.center());
            assert_eq!(app.vault.notes[i].text, format!("- [x] {first}"));
            app.begin_last(&ctx, i);
            let (b, _) = find(&mut app, first);
            let can = has_can(&mut app, b.center()).unwrap();
            click(&mut app, can);
            assert_eq!(app.vault.notes[i].text, "");
        }
    }

    /// No click makes a mark show, Enter leaves no half of one behind, and links work.
    #[test]
    fn clicks_keep_marks_hidden() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        app.left_open = false;
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 900.0)));
            let mut out = ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| app.draw(ui));
            out.textures_delta.clear();
            // Every letter that can be seen, and where.
            let mut all = Vec::new();
            for s in &out.shapes {
                let egui::Shape::Text(t) = &s.shape else { continue };
                for r in &t.galley.rows {
                    all.extend(r.glyphs.iter().filter(|g| g.font_height > 5.0).map(|g| (g.chr, t.pos + r.pos.to_vec2() + g.pos.to_vec2())));
                }
            }
            all
        };
        let click = |app: &mut App, pos: Pos2| {
            frame(app, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(app, vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
            }
            frame(app, vec![]);
            frame(app, vec![])
        };
        // (Older notes have halves of tags, from a line that was split in two.)
        let halves = "Q <span style=\"color:red\">w **r**\nQ w r</span>\n</span>\nQ w r";
        let j = app.vault.create("Halves", halves).unwrap();
        app.select(Some(j), false);
        app.live = None;
        (0..4).for_each(|_| _ = frame(&mut app, vec![]));
        let all = frame(&mut app, vec![]);
        let qs: Vec<Pos2> = all.iter().filter(|g| g.0 == 'Q').map(|g| g.1).collect();
        assert!(qs.len() == 3 && (qs[2].y - qs[1].y - 2.0 * (qs[1].y - qs[0].y)).abs() < 2.0, "{qs:?}");
        for y in [qs[0].y, qs[1].y, (qs[1].y + qs[2].y) / 2.0] {
            for x in 0..30 {
                let seen = click(&mut app, Pos2::new(qs[0].x + x as f32 * 5.0, y - 5.0));
                assert!(app.live.is_some() && !seen.iter().any(|g| g.0 == '<'), "half a tag shows at {x} {y}");
            }
        }
        assert_eq!(app.vault.notes[j].text, halves);
        let line = "Q <span style=\"font-size:18px\">**word**</span> *it* <span style=\"color:red\"><u>red</u></span>";
        app.vault.create("Goal", "x").unwrap();
        let i = app.vault.create("Clicks", &format!("{line}\n{line}\n\nZ [[Goal]]")).unwrap();
        app.select(Some(i), false);
        app.live = None;
        (0..4).for_each(|_| _ = frame(&mut app, vec![]));
        // The hidden tags are right before "word" and "red", and less than half a pixel wide.
        let all = frame(&mut app, vec![]);
        let starts = |c: char| all.iter().filter(|g| g.0 == c && g.1.y > 200.0).map(|g| g.1).collect::<Vec<_>>();
        let (w, r) = (starts('w'), starts('r').into_iter().skip(1).step_by(2).collect::<Vec<_>>());
        // By turns in the one line and the other, then more clicks in the one being typed in.
        for both in [true, false] {
            for k in 0..40 {
                for spot in [&w, &r] {
                    let seen = click(&mut app, spot[if both { k % 2 } else { 0 }] + Vec2::new(k as f32 * 0.03 - 0.9, -5.0));
                    assert!(app.live.is_some() && !seen.iter().any(|g| g.0 == '<'), "a tag shows after click {k}");
                }
            }
        }
        // Enter at the end of the first word and in the middle of the last.
        let enter = || egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        for (after, want) in [("**wo", "Q <span style=\"font-size:18px\">**wo**</span>\n<span style=\"font-size:18px\">**rd**</span> *it*"), ("**word", "Q <span style=\"font-size:18px\">**word**</span>\n *it*")] {
            app.vault.notes[i].text = line.into();
            app.begin(&ctx, i, 0..line.len(), At::Char(line.find(after).unwrap() + after.len()));
            frame(&mut app, vec![]);
            frame(&mut app, vec![enter()]);
            assert!(app.vault.notes[i].text.starts_with(want), "{}", app.vault.notes[i].text);
        }
        app.vault.notes[i].text = "Z [[Goal]]".into();
        app.live = None;
        (0..3).for_each(|_| _ = frame(&mut app, vec![]));
        let z = frame(&mut app, vec![]).iter().find(|g| g.0 == 'Z').unwrap().1;
        click(&mut app, z + Vec2::new(30.0, -5.0));
        assert_eq!(app.current.map(|k| app.vault.notes[k].name.clone()).as_deref(), Some("Goal"));
    }

    /// The toolbar's buttons and windows change the text at the cursor, also while clicking and drawing elsewhere.
    #[test]
    fn toolbar_windows_write_at_the_cursor() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        app.left_open = false;
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 860.0)));
            ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| app.draw(ui)).textures_delta.clear();
        };
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let click = |app: &mut App, pos: Pos2| {
            frame(app, vec![egui::Event::PointerMoved(pos)]);
            frame(app, vec![button(pos, true)]);
            frame(app, vec![button(pos, false)]);
            frame(app, vec![]);
        };
        let i = app.vault.create("Toolbar", "one\nhello world\nend").unwrap();
        app.select(Some(i), false);
        frame(&mut app, vec![]);
        let write = |app: &mut App| {
            // The cursor at the end of "hello".
            app.live.as_mut().unwrap().range = 4..15;
            frame(app, vec![]);
            set_cursor(&ctx, app.editor_id(i), 5, 5);
            frame(app, vec![]);
        };
        app.begin_last(&ctx, i);
        write(&mut app);
        // Bold, on the ribbon itself: the whole word around the cursor.
        set_cursor(&ctx, app.editor_id(i), 3, 3);
        frame(&mut app, vec![]);
        click(&mut app, Pos2::new(23.0, 125.0));
        assert_eq!(app.vault.notes[i].text, "one\n**hello** world\nend");
        click(&mut app, Pos2::new(23.0, 125.0));
        assert_eq!(app.vault.notes[i].text, "one\nhello world\nend");
        set_cursor(&ctx, app.editor_id(i), 5, 5);
        // The arrow folds the ribbon, the note moves up, and typing goes on.
        for (y, folded) in [(149.0, true), (89.0, false)] {
            click(&mut app, Pos2::new(1423.0, y));
            assert_eq!(app.set.folded, folded);
            assert!(ctx.memory(|m| m.has_focus(app.editor_id(i))));
        }
        app.set.folded = true;
        app.select(Some(i), false);
        assert!(app.set.folded, "an opened note leaves the ribbon folded");
        app.set.folded = false;
        app.begin_last(&ctx, i);
        write(&mut app);
        // Two symbols, one after the other.
        app.run(&ctx, "app:symbols");
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        let w = ctx.memory(|m| m.area_rect(egui::Id::unique("picker"))).unwrap();
        // The second row: 13 to a row, so "." first.
        for _ in 0..2 {
            click(&mut app, w.min + Vec2::new(26.0, 134.0));
        }
        let text = app.vault.notes[i].text.clone();
        assert!(text.starts_with("one\nhello") && text.ends_with(" world\nend") && text.len() == "one\nhello world\nend".len() + 2, "{text}");
        app.picker = None;
        // An equation: drawing on the paper must not lose the place in the note.
        app.run(&ctx, "app:equation");
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        let paper = Pos2::new(700.0, 300.0);
        frame(&mut app, vec![egui::Event::PointerMoved(paper)]);
        frame(&mut app, vec![button(paper, true)]);
        for k in 1..6 {
            frame(&mut app, vec![egui::Event::PointerMoved(paper + Vec2::splat(6.0 * k as f32))]);
        }
        frame(&mut app, vec![button(paper + Vec2::splat(30.0), false)]);
        assert_eq!(app.board.as_ref().unwrap().drawn(), [6]);
        // Rubbing out waits for the end of a stroke; undo takes away the one being drawn, and moving on adds to no other.
        frame(&mut app, vec![button(paper, true)]);
        let right = |pressed| egui::Event::PointerButton { pos: paper, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE };
        frame(&mut app, vec![right(true)]);
        frame(&mut app, vec![right(false)]);
        assert_eq!(app.board.as_ref().unwrap().drawn().len(), 2);
        for left in [1, 0] {
            frame(&mut app, vec![egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }]);
            frame(&mut app, vec![egui::Event::PointerMoved(paper + Vec2::splat(50.0 + left as f32))]);
            assert_eq!(app.board.as_ref().unwrap().drawn(), [6][..left]);
        }
        frame(&mut app, vec![button(paper, false)]);
        frame(&mut app, vec![]);
        app.insert_equation(&ctx, "x^2", false);
        let (a, b) = text.split_once(" world").unwrap();
        assert_eq!(app.vault.notes[i].text, format!("{a}$x^2$ world{b}"));
        // On a line of its own: below the line, which stays whole.
        app.vault.notes[i].text = "one\nhello world\nend".into();
        app.begin_last(&ctx, i);
        write(&mut app);
        app.insert_equation(&ctx, "y", true);
        assert_eq!(app.vault.notes[i].text, "one\nhello world\n$$\ny\n$$\nend");
        // Fonts and sizes from their menus, for the selected word.
        for (x, dy, mark) in [(190.0, 80.0, "font-size:"), (76.0, 100.0, "font-family:")] {
            app.vault.notes[i].text = "one two three".into();
            app.live = None;
            app.begin_last(&ctx, i);
            frame(&mut app, vec![]);
            set_cursor(&ctx, app.editor_id(i), 4, 7);
            frame(&mut app, vec![]);
            click(&mut app, Pos2::new(x, 97.0));
            assert!(egui::Popup::is_any_open(&ctx), "{mark} menu stays closed");
            frame(&mut app, vec![]);
            click(&mut app, Pos2::new(x, 97.0 + dy));
            let text = &app.vault.notes[i].text;
            assert!(text.starts_with(&format!("one <span style=\"{mark}")) && text.ends_with(">two</span> three"), "{text}");
            // The word stays selected, and typing goes on there.
            frame(&mut app, vec![egui::Event::Text("X".into())]);
            let text = &app.vault.notes[i].text;
            assert!(text.ends_with(">X</span> three"), "{text}");
        }
        // Every spot of the ribbon can be clicked, and its menus open.
        app.live = None;
        let mut menus = 0;
        for y in [96.0, 125.0] {
            for x in (6..1180).step_by(12) {
                click(&mut app, Pos2::new(x as f32, y));
                menus += egui::Popup::is_any_open(&ctx) as usize;
                egui::Popup::close_all(&ctx);
                (app.editing, app.picker, app.palette, app.left_open, app.ribbon_left) = (false, None, None, false, 0.0);
                app.live = None;
            }
        }
        assert!(menus >= 12, "only {menus} menus opened");
        app.board = None;
        // Sorting from one cursor takes the whole list.
        app.vault.notes[i].text = "b\na\n\nz".into();
        app.begin_last(&ctx, i);
        app.live.as_mut().unwrap().range = 0..1;
        frame(&mut app, vec![]);
        app.edit(&ctx, "sort");
        assert_eq!(app.vault.notes[i].text, "a\nb\n\nz");
    }

    /// A table keeps its look and place while its cells are typed in, whole words fit in its columns and no rows overlap.
    #[test]
    fn tables_are_typed_in_cell_by_cell() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        app.left_open = false;
        let shapes = std::cell::RefCell::new(Vec::new());
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 900.0)));
            let mut out = ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| app.draw(ui));
            out.textures_delta.clear();
            *shapes.borrow_mut() = out.shapes;
        };
        let key = |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        let click = |app: &mut App, pos: Pos2| {
            frame(app, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(app, vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
            }
            frame(app, vec![]);
        };
        // Where the words of the page are drawn.
        let words = || {
            let mut all: Vec<(String, Rect)> = Vec::new();
            for s in shapes.borrow().iter() {
                if let egui::Shape::Text(t) = &s.shape {
                    for r in t.galley.rows.iter().filter(|r| r.visuals.mesh_bounds.is_positive()) {
                        all.push((r.text().trim().to_string(), r.visuals.mesh_bounds.translate(t.pos.to_vec2() + r.pos.to_vec2())));
                    }
                }
            }
            all
        };
        let at = |word: &str| words().into_iter().find(|w| w.0 == word).unwrap_or_else(|| panic!("no {word}")).1;
        let src = "| Name | Phy/Spec/Status | **Damage** | Accuracy | PP | Description |\n| --- | --- | --- | --- | --- | --- |\n\
            | [Aqua Ring](https://pokemondb.net/move/aqua-ring) | Status | **-** | - | 20 | Restores a little HP each turn |\n\
            | [Bouncy Bubble](https://pokemondb.net/move/bouncy-bubble) | Special | **90** | 100 | 15 | User recovers half the HP inflicted on opponent, and here are more words so it must wrap |\n\
            | [Brine](https://pokemondb.net/move/brine) | a<br>b | `x \\| y` | 100 |  | end |\n| short |";
        let i = app.vault.create("Moves", &format!("{src}\n\nafter")).unwrap();
        app.select(Some(i), false);
        app.live = None;
        // (The scroll bar slides in.)
        for _ in 0..10 {
            frame(&mut app, vec![]);
        }
        for (w, _) in words() {
            assert!(!["Accurac", "Damag", "Descript"].contains(&w.as_str()));
        }
        let all = words();
        for (k, a) in all.iter().enumerate() {
            for b in all[k + 1..].iter().filter(|b| b.1.top() > 200.0 && a.1.top() > 200.0) {
                let both = a.1.intersect(b.1);
                assert!(both.width() < 1.0 || both.height() < 1.0, "{a:?} is over {b:?}");
            }
        }
        // Each cell can be typed in, and nothing else moves.
        let below = at("after");
        let head = at("Accuracy");
        let t = app.table_at(i, 0).unwrap();
        for (r, row) in t.1.iter().enumerate() {
            for c in row {
                app.live = None;
                app.begin(&ctx, i, c.clone(), At::End);
                frame(&mut app, vec![]);
                frame(&mut app, vec![]);
                assert_eq!(app.live.as_ref().map(|l| (l.range.clone(), l.cell)), Some((c.clone(), Some(r == 0))));
                assert!((at("after").min - below.min).length() < 1.0 && (at("Accuracy").min - head.min).length() < 1.0, "{} moves the table: {below:?} {:?} {head:?} {:?}", app.piece(), at("after"), at("Accuracy"));
            }
        }
        assert_eq!(app.vault.notes[i].text, format!("{src}\n\nafter"));
        // A click goes into the cell under it. "|" and new lines stay in the cell.
        app.live = None;
        frame(&mut app, vec![]);
        click(&mut app, at("Special").right_center() + Vec2::new(-1.0, 0.0));
        assert_eq!(app.piece(), "Special");
        frame(&mut app, vec![egui::Event::Text("|x".into())]);
        frame(&mut app, vec![key(Key::Enter, Modifiers::SHIFT)]);
        frame(&mut app, vec![egui::Event::Text("y".into())]);
        assert!(app.vault.notes[i].text.contains("bubble) | Special\\|x<br>y | **90** |"), "{}", app.vault.notes[i].text);
        // The buttons at its edges: a new column, a new row, and the column under the mouse goes.
        let kept = app.vault.notes[i].text.clone();
        {
            app.vault.notes[i].text = "| aa | bb |\n| --- | --- |\n| cc | dd |\n\nafter".into();
            app.live = None;
            let settle = |app: &mut App| (0..3).for_each(|_| frame(app, vec![]));
            settle(&mut app);
            settle(&mut app);
            // (The text starts 8 from the cell's edge, and the buttons are 6 outside of the table.)
            let edge = at("bb").left() + 24.0 + 8.0 + 6.0;
            click(&mut app, Pos2::new(edge, at("dd").top() - 8.0));
            settle(&mut app);
            assert_eq!(app.vault.notes[i].text, "| aa | bb |  |\n| --- | --- | --- |\n| cc | dd |  |\n\nafter");
            assert_eq!((app.piece().as_str(), app.live.as_ref().unwrap().range.start), ("", 12));
            // Ctrl+Z takes it back.
            frame(&mut app, vec![key(Key::Z, Modifiers::COMMAND)]);
            assert_eq!(app.vault.notes[i].text, "| aa | bb |\n| --- | --- |\n| cc | dd |\n\nafter");
            app.live = None;
            settle(&mut app);
            let t = Rect::from_min_max(at("aa").min - Vec2::new(8.0, 8.0), at("dd").max + Vec2::new(8.0, 8.0));
            let middle = (at("aa").left() - 8.0 + edge - 6.0) / 2.0;
            click(&mut app, Pos2::new(middle, t.bottom() + 6.0));
            settle(&mut app);
            assert_eq!(app.vault.notes[i].text, "| aa | bb |\n| --- | --- |\n| cc | dd |\n|  |  |\n\nafter");
            app.live = None;
            click(&mut app, Pos2::new(at("aa").center().x, t.top() - 4.0));
            settle(&mut app);
            assert_eq!(app.vault.notes[i].text, "| bb |\n| --- |\n| dd |\n|  |\n\nafter");
            // The last column stays, and there are at most 25.
            app.live = None;
            click(&mut app, Pos2::new(at("bb").center().x, t.top() - 4.0));
            assert!(app.vault.notes[i].text.starts_with("| bb |\n"));
            for (n, more) in [(24, true), (25, false)] {
                app.vault.notes[i].text = format!("|{}|\n|{}\n", ["a"; 24].join("|") + if n == 25 { "|zz" } else { "" }, "-|".repeat(n));
                app.live = None;
                (0..10).for_each(|_| frame(&mut app, vec![]));
                // (Somewhere to the right of what fits on the page.)
                let y = words().into_iter().find(|w| w.1.top() > 200.0 && w.0 == "a").unwrap().1.center().y;
                for x in (700..1000).step_by(10) {
                    click(&mut app, Pos2::new(x as f32, y));
                }
                assert_eq!(markdown::table_cells(&app.vault.notes[i].text)[0].len(), 25, "{more}");
            }
        }
        app.vault.notes[i].text = kept;
        app.live = None;
        frame(&mut app, vec![]);
        let c = app.table_at(i, 0).unwrap().1[2][1].clone();
        app.begin(&ctx, i, c, At::End);
        frame(&mut app, vec![]);
        // Blocks don't fit in a cell; bold does.
        app.edit(&ctx, "ins:vid");
        assert_eq!(app.piece(), "Special|x\ny");
        // Tab goes right, Enter down, and both make a new row at the end. A short row gets the cells it lacks.
        frame(&mut app, vec![key(Key::Tab, Modifiers::NONE)]);
        assert_eq!(app.piece(), "**90**");
        frame(&mut app, vec![]);
        frame(&mut app, vec![key(Key::Tab, Modifiers::SHIFT)]);
        frame(&mut app, vec![]);
        frame(&mut app, vec![key(Key::Enter, Modifiers::NONE)]);
        assert_eq!(app.piece(), "a\nb");
        frame(&mut app, vec![key(Key::Enter, Modifiers::NONE)]);
        frame(&mut app, vec![egui::Event::Text("new".into())]);
        assert!(app.vault.notes[i].text.contains("\n| short | new |\n\nafter"), "{}", app.vault.notes[i].text);
        frame(&mut app, vec![key(Key::Enter, Modifiers::NONE)]);
        frame(&mut app, vec![egui::Event::Text("row".into())]);
        assert!(app.vault.notes[i].text.contains("| new |\n|  | row |  |  |  |  |\n\nafter"), "{}", app.vault.notes[i].text);
        // Ctrl+Z, also past the start of this cell.
        for _ in 0..12 {
            frame(&mut app, vec![key(Key::Z, Modifiers::COMMAND)]);
            frame(&mut app, vec![]);
        }
        assert_eq!(app.vault.notes[i].text, format!("{src}\n\nafter"));
        // Text under a table doesn't fall into it.
        app.vault.notes[i].text = "| a |\n| --- |\n| b |\n\nx".into();
        app.live = None;
        app.begin(&ctx, i, 20..20, At::End);
        frame(&mut app, vec![]);
        frame(&mut app, vec![key(Key::Backspace, Modifiers::NONE)]);
        assert_eq!((app.vault.notes[i].text.as_str(), app.piece().as_str()), ("| a |\n| --- |\n| b |\nx", "b"));
        app.vault.notes[i].text = "| a |".into();
        app.live = None;
        app.begin_last(&ctx, i);
        assert_eq!((app.vault.notes[i].text.as_str(), app.piece().as_str()), ("| a |\n", ""));
        // A new table starts in its first cell, and its empty row is there.
        app.edit(&ctx, "table");
        frame(&mut app, vec![]);
        assert_eq!((app.piece().as_str(), app.table_at(i, app.live.as_ref().unwrap().range.start).unwrap().1.len()), ("Column 1", 2));
        app.vault.notes[i].text = "|a\\|b||\n|-|-|\n| - | c".into();
        let cells: Vec<Vec<&str>> = markdown::table_cells(&app.vault.notes[i].text).into_iter().map(|r| r.into_iter().map(|c| &app.vault.notes[i].text[c]).collect()).collect();
        assert_eq!(cells, [vec!["a\\|b", ""], vec!["-", "c"]]);
    }
}

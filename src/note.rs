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

impl App {
    /// The part of note `i` that typing changes.
    fn span(&self, i: usize) -> Range<usize> {
        let text = &self.vault.notes[i].text;
        self.live.as_ref().map(|l| l.range.clone()).filter(|r| !self.editing && text.get(r.clone()).is_some()).unwrap_or(0..text.len())
    }

    fn typed(&self, i: usize) -> &str {
        &self.vault.notes[i].text[self.span(i)]
    }

    fn set_typed(&mut self, i: usize, new: &str) {
        let r = self.span(i);
        self.vault.notes[i].text.replace_range(r.clone(), new);
        if let Some(l) = &mut self.live {
            l.range = r.start..r.start + new.len();
        }
        self.touch(i);
    }

    #[cfg(test)]
    pub fn piece(&self) -> &str {
        self.typed(self.current.unwrap())
    }

    pub fn editor_id(&self, i: usize) -> egui::Id {
        match &self.live {
            Some(l) if !self.editing => egui::Id::unique(("live", l.serial)),
            _ => egui::Id::unique(("editor", &self.vault.notes[i].name)),
        }
    }

    /// Start typing in one piece of the reading view.
    fn begin(&mut self, ctx: &egui::Context, i: usize, range: Range<usize>, at: At) {
        // Each piece only knows its own changes, so Ctrl+Z needs the note as it was when the piece was entered.
        let text = &self.vault.notes[i].text;
        self.block = None;
        if self.undo.last() != Some(text) {
            self.undo.push(text.clone());
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
        let len = text[range.clone()].chars().count();
        self.serial += 1;
        let (click, drag) = match at {
            At::Click(v) => (Some(v), None),
            At::Drag(v) => (Some(v), Some(usize::MAX)),
            _ => (None, None),
        };
        self.live = Some(Live { range, serial: self.serial, click, drag });
        let (a, b) = match at {
            At::Char(c) => (c, c),
            At::All => (0, len),
            _ => (len, len),
        };
        set_cursor(ctx, self.editor_id(i), a, b);
    }

    /// The piece of the reading view that holds byte `pos`.
    fn block_at(&self, i: usize, pos: usize) -> Range<usize> {
        let text = &self.vault.notes[i].text;
        markdown::blocks(text, true, self.set.is(F::Strict)).into_iter().find(|r| r.start <= pos && pos <= r.end).unwrap_or(text.len()..text.len())
    }

    /// Start typing at the end of the note.
    fn begin_last(&mut self, ctx: &egui::Context, i: usize) {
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
        let (a, b) = cursor(ctx, eid).unwrap_or((len, len));
        let Some((text, na, nb)) = editor::apply(id, self.typed(i), a.min(len), b.min(len)) else { return };
        if editor::is_wrap(id) {
            self.brush = editor::find(id).map(|c| c.id);
        }
        self.set_typed(i, &text);
        set_cursor(ctx, eid, na, nb);
    }

    // ------------------------------------------------------------ the page

    pub fn note_body(&mut self, ui: &mut egui::Ui, i: usize) {
        let p = pal();
        let avail = ui.available_width() - ui.spacing().scroll.allocated_width();
        let width = if !self.set.is(F::Readable) {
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
            Some(l) => {
                parts.extend(markdown::blocks(&text[..l.range.start], true, strict).into_iter().map(|r| (r, false)));
                parts.push((l.range.clone(), true));
                let rest = &text[l.range.end..];
                let from = l.range.end + if rest.starts_with("\r\n") { 2 } else { rest.starts_with('\n') as usize };
                parts.extend(markdown::blocks(&text[from..], false, strict).into_iter().map(|r| (r.start + from..r.end + from, false)));
            }
            None => parts.extend(markdown::blocks(&text, true, strict).into_iter().map(|r| (r, false))),
        }
        if text.is_empty() && self.live.is_none() {
            ui.label(RichText::new("This note is empty. Click here to write.").size(self.set.font_size).color(pal().faint));
        }
        let fixation = (self.set.is(F::Bionic)).then_some(0.2 + 0.1 * self.set.fixation as f32);
        let mut opts = markdown::Md { size: self.set.font_size, bionic: fixation, icons: self.on("obsidian-icon-shortcodes"), plugins: true };
        let mut link: Option<String> = None;
        let mut tick: Option<usize> = None;
        let mut begin: Option<(Range<usize>, At)> = None;
        let mut graph: Option<(Range<usize>, String)> = None;
        let mut graphs_seen = 0;
        let mut command = None;
        let (mut line, mut seen) = (0, 0);
        for (r, is_live) in parts {
            line += text[seen..r.start].matches('\n').count();
            seen = r.start;
            if is_live {
                command = self.editor(ui, i, line + 1);
                continue;
            }
            let src = &text[r.clone()];
            let lang = src.trim_start().strip_prefix("```").and_then(|t| t.lines().next()).unwrap_or("").trim().to_lowercase();
            opts.plugins = match lang.as_str() {
                "vid" => true,
                "palette" => self.on("color-palette"),
                _ => self.on("obsidian-graphs"),
            };
            let is_graph = opts.plugins && blocks::handles(&lang);
            graphs_seen += is_graph as usize;
            let front = r.start == 0 && src.starts_with("---") && src.contains('\n');
            if front && self.set.properties == "hidden" {
                continue;
            }
            // Pieces off the screen only take up the height they had when last drawn, which keeps long notes fast.
            let w = ui.available_width();
            let mut h = std::hash::DefaultHasher::new();
            (src, w.to_bits(), opts.size.to_bits(), fixation.map(f32::to_bits), front, opts.icons, opts.plugins, &self.set.properties).hash(&mut h);
            let key = h.finish();
            let top = ui.cursor().top();
            let clip = ui.clip_rect();
            if let Some(&height) = self.heights.get(&key) {
                if top > clip.bottom() || top + height < clip.top() {
                    ui.allocate_space(Vec2::new(w, height));
                    continue;
                }
            }
            let mut toggled = None;
            let id = egui::Id::unique(("block", &self.vault.notes[i].name, r.start));
            let rect = ui
                .scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
                    ui.set_width(w);
                    if is_graph {
                        // Counted instead of named by its place, which moves when text above it changes.
                        let look = blocks::Look { id: egui::Id::unique(("graph", &self.vault.notes[i].name, graphs_seen)), wide: !self.set.is(F::Readable), edit: true, md: opts };
                        if let Some(new) = blocks::show(ui, &lang, &blocks::split(src).1, &look, &mut link) {
                            graph = Some((r.clone(), blocks::replace(src, &new)));
                        }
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
            if self.heights.len() > 20_000 {
                self.heights.clear();
            }
            self.heights.insert(key, rect.height());
            // Headings have space above them.
            let y = if src.starts_with('#') { rect.bottom() - opts.size * 1.5 } else { rect.top() + 2.0 };
            self.line_number(ui, y, line + 1);
            if toggled.is_some() {
                tick = Some(line);
                continue;
            }
            // Dragging over formatted text selects it, like the original: the piece turns into text with the selection in it.
            let plugin_block = opts.plugins && graphs::LANGS.contains(&lang.as_str());
            // Not while a window above is dragged: it moves off the place where the mouse went down, so that looks free.
            let ours = ctx.dragged_id().and_then(|d| ctx.read_response(d)).is_none_or(|d| d.layer_id == ui.layer_id());
            let drag_origin = ctx.input(|q| q.pointer.press_origin().filter(|_| ours && q.pointer.primary_down() && q.pointer.is_decidedly_dragging()));
            if let Some(o) = drag_origin.filter(|&o| !plugin_block && begin.is_none() && rect.contains(o) && clip.contains(o) && ctx.layer_id_at(o) == Some(ui.layer_id())) {
                if self.live.as_ref().is_none_or(|l| l.drag.is_none()) {
                    begin = Some((r.clone(), At::Drag(o - rect.min)));
                }
            }
            let Some(pos) = ctx.pointer_latest_pos().filter(|&q| rect.contains(q) && clip.contains(q) && ctx.layer_id_at(q) == Some(ui.layer_id())) else { continue };
            // Plugin blocks have clicks of their own, so they get an edit button; anything else is edited by clicking it.
            if plugin_block {
                let b = Rect::from_min_size(rect.right_top() + Vec2::new(-34.0, 8.0), Vec2::splat(26.0));
                let resp = ui.interact(b, id.with("edit"), egui::Sense::click());
                ui.painter().rect_filled(b, 4.0, if resp.hovered() { pal().hover } else { pal().panel });
                icons::paint(ui.painter(), b.shrink(5.0), "code", pal().muted);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Edit this block"));
                if resp.clicked() {
                    begin = Some((r, At::Char(0)));
                }
            } else if ctx.input(|q| q.pointer.primary_clicked()) && ctx.output(|o| o.cursor_icon) != egui::CursorIcon::PointingHand {
                begin = Some((r, At::Click(pos - rect.min)));
            }
        }
        // The empty space under the text starts typing at the end.
        let rest = Vec2::new(ui.available_width(), (ui.clip_rect().bottom() - ui.cursor().top() - 8.0).max(80.0));
        let below = ui.allocate_response(rest, egui::Sense::click()).on_hover_cursor(egui::CursorIcon::Text).clicked();
        if let Some(ln) = tick {
            let note = &mut self.vault.notes[i];
            let mut lines: Vec<String> = note.text.split('\n').map(String::from).collect();
            if let Some(l) = lines.get_mut(ln) {
                *l = if l.contains("- [ ] ") { l.replacen("- [ ] ", "- [x] ", 1) } else { l.replacen("- [x] ", "- [ ] ", 1).replacen("- [X] ", "- [ ] ", 1) };
                note.text = lines.join("\n");
                self.touch(i);
            }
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
            } else if below {
                self.begin_last(&ctx, i);
            }
        }
        command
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
        if a == b && none && self.set.is(F::SmartLists) && ctx.input(|q| q.key_pressed(Key::Enter)) {
            new = editor::next_item(&text, a).map(|(t, c)| (t, c, c));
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

    /// Keys that act on the note around the piece being typed in. Returns where to type next.
    fn live_keys(&mut self, ctx: &egui::Context, i: usize, eid: egui::Id) -> Option<(Range<usize>, At)> {
        let r = self.span(i);
        let text = &self.vault.notes[i].text;
        let (a, b) = cursor(ctx, eid)?;
        let len = text[r.clone()].chars().count();
        let pressed = |m, k| ctx.input_mut(|q| q.consume_key(m, k));
        if pressed(Modifiers::COMMAND, Key::A) {
            return Some((0..text.len(), At::All));
        }
        if (a, b) == (0, 0) && r.start > 0 && pressed(Modifiers::NONE, Key::Backspace) {
            // Join with the piece before.
            let nl = if text[..r.start].ends_with("\r\n") { 2 } else { 1 };
            let cut = r.start - nl;
            let start = self.block_at(i, cut).start.min(cut);
            let at = text[start..cut].chars().count();
            self.vault.notes[i].text.replace_range(cut..r.start, "");
            self.touch(i);
            return Some((start..r.end - nl, At::Char(at)));
        }
        if a == len && b == len && r.end < text.len() && pressed(Modifiers::NONE, Key::Delete) {
            let nl = if text[r.end..].starts_with("\r\n") { 2 } else { 1 };
            let end = self.block_at(i, r.end + nl).end.max(r.end + nl);
            self.vault.notes[i].text.replace_range(r.end..r.end + nl, "");
            self.touch(i);
            return Some((r.start..end - nl, At::Char(len)));
        }
        // Undo past the start of this piece: back to the note as it was before.
        if ctx.input(|q| q.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Z, pressed: true, modifiers: m, .. } if m.command && !m.shift))) {
            let st = TextEditState::load(ctx, eid)?;
            let now = (st.cursor.char_range()?, text[r].to_string());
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
        let focused = ctx.memory(|m| m.has_focus(eid));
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
            self.typing_aids(&ctx, i, eid);
            if !self.editing {
                go = self.live_keys(&ctx, i, eid);
            }
        } else if !self.editing && ctx.memory(|m| m.focused().is_none()) && self.palette.is_none() && self.settings.is_none() && self.confirm_delete.is_none() && self.ask.is_none() {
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
        let before = cursor(&ctx, eid);
        let selected = TextEditState::load(&ctx, eid).and_then(|s| s.cursor.char_range()).filter(|r| r.primary != r.secondary);
        let mut text = self.typed(i).to_string();
        // Reading view keeps the text formatted while typing (Live Preview). Until a click is placed, no marks show, so the
        // click lands where it was on the formatted text.
        let sel = before.filter(|_| self.live.as_ref().is_none_or(|l| l.click.is_none()));
        let size = self.set.font_size;
        let bionic = self.set.is(F::Bionic).then_some(0.2 + 0.1 * self.set.fixation as f32);
        let mut live_preview = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
            let mut job = markdown::live_job(buf.as_str(), size, sel, bionic);
            job.wrap.max_width = wrap;
            ui.fonts_mut(|f| f.layout_job(job))
        };
        let mut edit = egui::TextEdit::multiline(&mut text).id(eid).font(FontId::proportional(size)).frame(egui::Frame::NONE).margin(egui::Margin::ZERO);
        if !self.editing {
            edit = edit.layouter(&mut live_preview);
        }
        let mut out = edit.desired_width(f32::INFINITY).desired_rows(if self.editing { 24 } else { 1 }).lock_focus(true).show(ui);
        if out.response.changed() {
            self.set_typed(i, &text);
        }
        // The marks follow the cursor: draw again when it moved.
        if !self.editing && out.cursor_range.map(|r| (r.primary.index.0.min(r.secondary.index.0), r.primary.index.0.max(r.secondary.index.0))) != before {
            ctx.request_repaint();
        }
        if let Some(v) = self.live.as_mut().and_then(|l| l.click.take()) {
            let c = out.galley.cursor_from_pos(v);
            set_cursor(&ctx, eid, c.index.0, c.index.0);
            if let Some(l) = self.live.as_mut().filter(|l| l.drag == Some(usize::MAX)) {
                l.drag = Some(c.index.0);
            }
            ctx.request_repaint();
        }
        if !self.editing {
            self.drag_select(&ctx, i, eid, &out);
        }
        if self.set.is(F::Numbers) {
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
            out.response.response.context_menu(|ui| {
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
            let r = self.span(i);
            let row = out.galley.layout_from_cursor(CCursor::new(a)).row;
            let last = b == text.chars().count();
            let [up, down, left, right] = ctx.input(|q| [Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight].map(|k| q.modifiers.is_none() && q.key_pressed(k)));
            let note = &self.vault.notes[i].text;
            if r.start > 0 && ((up && row == 0) || (left && a == 0)) {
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
        let (held, origin, p) = ctx.input(|q| (q.pointer.primary_down(), q.pointer.press_origin(), q.pointer.latest_pos()));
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
            _ => self.slash.take().filter(|s| ctx.pointer_latest_pos().is_some_and(|q| s.rect.contains(q))),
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

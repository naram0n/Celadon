//! Commands: the list the command palette and "/" menu show, and the text edits behind the Editing Toolbar
//! buttons (bold, headings, lists, text tools...). Edits work on character positions of the selection.

use crate::marks::{self, Mark, What};
use std::ops::Range;

pub struct Cmd {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
}

const fn c(id: &'static str, name: &'static str, icon: &'static str) -> Cmd {
    Cmd { id, name, icon }
}

/// Every command, in the order the palette lists them. "app:" ones are run by the app, the rest edit the text.
pub const COMMANDS: &[Cmd] = &[
    c("app:new-note", "Create new note", "square-pen"),
    c("app:new-board", "Create new image board", "image-plus"),
    c("app:toggle-mode", "Toggle reading view", "book-open"),
    c("app:palette", "Command palette: Open command palette", "terminal"),
    c("app:bookmark", "Bookmarks: Bookmark or unbookmark current file", "bookmark"),
    c("app:bookmarks", "Bookmarks: Show bookmarks", "bookmark"),
    c("app:random", "Open random note", "dice"),
    c("app:readable", "Toggle readable line length", "ruler"),
    c("app:theme", "Toggle light and dark mode", "sun"),
    c("app:bionic", "Toggle bionic reading", "eye-off"),
    c("app:blur", "Blur the screen", "eye-closed"),
    c("app:sidebar", "Toggle left sidebar", "sidebar"),
    c("app:reveal", "Reveal active file in navigation", "crosshair"),
    c("app:home", "Open new Home tab", "house"),
    c("app:settings", "Open settings", "settings"),
    c("app:backup-note", "Back up this note to the desktop", "archive"),
    c("app:backup-vault", "Back up the whole vault to the desktop", "archive"),
    c("app:delete", "Delete current file", "x"),
    c("app:close", "Close current tab", "x"),
    c("app:equation", "Draw an equation", "pi"),
    c("app:symbols", "Insert a symbol", "omega"),
    c("app:emoji", "Insert an emoji", "smile"),
    c("app:width-reset", "Custom Note Width: Reset width for this note", "ruler"),
    c("bold", "Editing Toolbar: Toggle bold", "bold"),
    c("italic", "Editing Toolbar: Toggle italics", "italic"),
    c("brush", "Editing Toolbar: Format Brush", "paintbrush"),
    c("strike", "Editing Toolbar: Toggle strikethrough", "strikethrough"),
    c("underline", "Editing Toolbar: Toggle underline", "underline"),
    c("highlight", "Editing Toolbar: Toggle highlight", "highlighter"),
    c("font-color", "Editing Toolbar: Change font color", "letter"),
    c("bg-color", "Editing Toolbar: Change background color", "highlighter"),
    c("clear", "Editing Toolbar: Clear text formatting", "eraser"),
    c("h1", "Editing Toolbar: Header 1", "heading"),
    c("h2", "Editing Toolbar: Header 2", "heading"),
    c("h3", "Editing Toolbar: Header 3", "heading"),
    c("h4", "Editing Toolbar: Header 4", "heading"),
    c("h5", "Editing Toolbar: Header 5", "heading"),
    c("h6", "Editing Toolbar: Header 6", "heading"),
    c("attach", "Editing Toolbar: Insert link to a note", "paperclip"),
    c("table", "Editing Toolbar: Insert table", "table"),
    c("plain", "Editing Toolbar: Get Plain Text", "type"),
    c("full-half", "Editing Toolbar: Full Half Converter", "type"),
    c("blank-insert", "Editing Toolbar: Insert Blank Lines", "align-justify"),
    c("blank-remove", "Editing Toolbar: Remove Blank Lines", "align-justify"),
    c("split", "Editing Toolbar: Split Lines", "align-left"),
    c("merge", "Editing Toolbar: Merge Lines", "align-left"),
    c("dedupe", "Editing Toolbar: Dedupe Lines", "list"),
    c("number", "Editing Toolbar: Number Lines", "list-ordered"),
    c("trim", "Editing Toolbar: Trim Line Ends", "align-left"),
    c("shrink", "Editing Toolbar: Shrink Extra Spaces", "align-left"),
    c("nospace", "Editing Toolbar: Remove All Whitespace", "align-left"),
    c("list-table", "Editing Toolbar: List to Table", "table"),
    c("table-list", "Editing Toolbar: Table to List", "list"),
    c("sub", "Editing Toolbar: Toggle subscript", "subscript"),
    c("sup", "Editing Toolbar: Toggle superscript", "superscript"),
    c("code", "Editing Toolbar: Inline code", "code"),
    c("codeblock", "Editing Toolbar: Toggle codeblock", "square-code"),
    c("embed", "Editing Toolbar: Insert embed ![[]]", "link"),
    c("hr", "Editing Toolbar: Horizontal divider", "minus"),
    c("math", "Editing Toolbar: Toggle inline math", "sigma"),
    c("mathblock", "Editing Toolbar: Toggle MathBlock", "sigma"),
    c("check", "Editing Toolbar: To-do list", "square-check"),
    c("ol", "Editing Toolbar: Numbered list", "list-ordered"),
    c("ul", "Editing Toolbar: Bullet list", "list"),
    c("ol-paren", "Editing Toolbar: Numbered list 1) 2) 3)", "list-ordered"),
    c("multilevel", "Editing Toolbar: Multilevel numbered list", "list-tree"),
    c("multibullet", "Editing Toolbar: Multilevel list, numbers then bullets", "list-tree"),
    c("sort", "Editing Toolbar: Sort", "arrow-down-a-z"),
    c("outdent", "Editing Toolbar: Unindent list", "outdent"),
    c("indent", "Editing Toolbar: Indent list", "indent"),
    c("justify", "Editing Toolbar: Justify", "align-justify"),
    c("left", "Editing Toolbar: Align left", "align-left"),
    c("center", "Editing Toolbar: Center", "align-center"),
    c("right", "Editing Toolbar: Align right", "align-right"),
    c("ltr", "Editing Toolbar: Left-to-right text", "text-ltr"),
    c("rtl", "Editing Toolbar: Right-to-left text", "text-rtl"),
    c("case:sentence", "Change case: Sentence case.", "case-sensitive"),
    c("case:lower", "Change case: lowercase", "case-sensitive"),
    c("case:upper", "Change case: UPPERCASE", "case-sensitive"),
    c("case:title", "Change case: Capitalize Each Word", "case-sensitive"),
    c("case:toggle", "Change case: tOGGLE cASE", "case-sensitive"),
    c("ins:graph-pie", "Obsidian Graphs: Insert pie chart", "palette"),
    c("ins:graph-scale", "Obsidian Graphs: Insert scale", "palette"),
    c("ins:graph-grid", "Obsidian Graphs: Insert grid", "table"),
    c("ins:graph-venn", "Obsidian Graphs: Insert Venn diagram", "palette"),
    c("ins:graph-nested", "Obsidian Graphs: Insert nested circles", "palette"),
    c("ins:graph-radar", "Obsidian Graphs: Insert radar chart", "palette"),
    c("ins:sankey", "Sankey Flow: Insert Sankey diagram", "palette"),
    c("ins:warframe-build", "Warframe Build Grid: Insert build", "table"),
    c("ins:media-tracker", "Media Backlog Tracker: Insert backlog", "clapperboard"),
    c("ins:palette", "Color Palette: Insert palette", "palette"),
    c("ins:vid", "Insert video thumbnail", "play"),
    c("ins:callout", "Insert callout", "align-left"),
];

pub fn find(id: &str) -> Option<&'static Cmd> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// The toolbar's buttons as the settings list them: what the settings file calls one, and its name.
pub const TOOLBAR: &[(&str, &str)] = &[
    ("font", "Font"),
    ("size", "Font size"),
    ("case", "Change case"),
    ("clear", "Clear formatting"),
    ("bold", "Bold"),
    ("italic", "Italic"),
    ("underline", "Underline"),
    ("strike", "Strikethrough"),
    ("sub", "Subscript"),
    ("sup", "Superscript"),
    ("bg-color", "Highlight color"),
    ("font-color", "Font color"),
    ("heading-n", "Headings"),
    ("ul", "Bullets"),
    ("ol", "Numbering"),
    ("multilevel", "Multilevel list"),
    ("sort", "Sort"),
    ("left", "Align left"),
    ("center", "Center"),
    ("right", "Align right"),
    ("justify", "Justify"),
    ("ltr", "Left-to-right text"),
    ("rtl", "Right-to-left text"),
    ("equation", "Equation"),
    ("symbol", "Symbols & Emoji"),
    ("graphs", "Graphs"),
    ("special", "Specialty graphs"),
    ("table", "Table"),
    ("attach", "Link to a note"),
    ("app:sidebar", "File explorer"),
    ("app:palette", "Command palette"),
    ("app:bionic", "Bionic reading"),
    ("app:readable", "Readable line length"),
    ("app:theme", "Light and dark mode"),
    ("app:toggle-mode", "Toggle reading view"),
    ("app:blur", "Blur the screen"),
    ("backup", "Quick backup"),
];

/// Colors from the person's toolbar settings (cMenuFontColor, cMenuBackgroundColor).
pub const FONT_COLOR: &str = "#c0504d";
pub const BG_COLOR: &str = "#ff4d4f";

fn wrap_of(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "code" => ("`", "`"),
        "math" => ("$", "$"),
        "codeblock" => ("```\n", "\n```"),
        "mathblock" => ("$$\n", "\n$$"),
        "embed" => ("![[", "]]"),
        "attach" => ("[[", "]]"),
        _ => return None,
    })
}

/// Formatting that goes around words: (opening mark, closing mark, how opening marks of this kind start). "size:18" and the
/// like carry a value; without one they take that kind of formatting away (no opening mark).
fn inline_of(id: &str) -> Option<(String, &'static str, &'static str)> {
    let mark = |m: &'static str| Some((m.to_string(), m, m));
    let (kind, value) = id.split_once(':').unwrap_or((id, ""));
    let (close, family, end) = match kind {
        "bold" => return mark("**"),
        "italic" => return mark("*"),
        "strike" => return mark("~~"),
        "highlight" => return mark("=="),
        "underline" => return Some(("<u>".into(), "</u>", "<u")),
        "sub" => return Some(("<sub>".into(), "</sub>", "<sub")),
        "sup" => return Some(("<sup>".into(), "</sup>", "<sup")),
        "font-color" => return inline_of(&format!("color:{FONT_COLOR}")),
        "bg-color" => return inline_of(&format!("mark:{BG_COLOR}")),
        "font" => ("</span>", "<span style=\"font-family:", ""),
        "size" => ("</span>", "<span style=\"font-size:", ""),
        "mark" => ("</span>", "<span style=\"background:", ""),
        "color" => ("</font>", "<font color=\"", ""),
        _ => return None,
    };
    let unit = if kind == "size" { "px" } else { "" };
    let pre = if value.is_empty() { String::new() } else { format!("{family}{end}{value}{unit}\">") };
    Some((pre, close, family))
}

/// True for commands the Format Brush can repeat.
pub fn is_wrap(id: &str) -> bool {
    wrap_of(id).is_some() || inline_of(id).is_some()
}

fn byte(s: &str, ch: usize) -> usize {
    s.char_indices().nth(ch).map(|(b, _)| b).unwrap_or(s.len())
}

fn chars(s: &str) -> usize {
    s.chars().count()
}

type Marks<'a> = Vec<Mark<'a>>;

/// The marks in the line that byte `at` is in.
fn line_marks(text: &str, at: usize) -> Marks<'_> {
    let ls = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let le = text[at..].find('\n').map_or(text.len(), |i| at + i);
    marks::scan(text, ls + lead(&text[ls..le])..le, false)
}

/// Bold, a font and the like: not a link, and not something that holds no other marks.
fn is_format(m: &Mark) -> bool {
    use What::*;
    matches!(m.what, Bold | Italic | Strike | Highlight | Under | Sub | Sup | Key | Look(_))
}

/// Has it one look only? (The others come in kinds: a font, a size, a wavy underline.)
fn is_toggle(m: &Mark) -> bool {
    matches!(m.what, What::Bold | What::Italic | What::Strike | What::Highlight | What::Sub | What::Sup)
}

/// Is `m` formatting of the kind whose opening marks start with `family`?
fn of_family(text: &str, m: &Mark, family: &str) -> bool {
    match family {
        "**" => m.what == What::Bold,
        "*" => m.what == What::Italic,
        "~~" => m.what == What::Strike,
        "==" => m.what == What::Highlight,
        "<u" => m.what == What::Under,
        "<sub" => m.what == What::Sub,
        "<sup" => m.what == What::Sup,
        _ => text[m.open.clone()].starts_with(family),
    }
}

fn covers(m: &Mark, s: usize, e: usize) -> bool {
    m.open.end <= s && e <= m.close.start
}

/// Length of what a line starts with that isn't its text: indentation, "> ", list mark, "## ".
fn lead(line: &str) -> usize {
    let t = line.trim_start_matches(|c: char| c == '>' || c.is_whitespace());
    let bare = strip_list(t);
    let text = bare.trim_start_matches('#');
    let bare = if text.len() < bare.len() && text.starts_with(' ') { text.trim_start() } else { bare };
    line.len() - bare.len()
}

/// `r` of `text` with changes: where, how many bytes go, what comes instead.
fn edited(text: &str, r: Range<usize>, mut edits: Vec<(usize, usize, String)>) -> String {
    edits.sort_by_key(|e| e.0);
    let (mut out, mut at) = (String::new(), r.start);
    for (pos, gone, new) in edits {
        out += &text[at..pos];
        out += &new;
        at = pos + gone;
    }
    out + &text[at..r.end]
}

/// Take the marks `same` picks off `s..e` (bytes, on one line). Where one goes on before or after these words it ends there and
/// starts again, with what is inside it. Returns the text and where the words are now.
fn unwrap(text: &str, s: usize, e: usize, same: &dyn Fn(&str, &Mark) -> bool) -> (String, usize, usize) {
    let (mut text, mut s, mut e) = (text.to_string(), s, e);
    // (Each round takes one off, so this ends; the limit is for lines nobody writes.)
    for _ in 0..100 {
        let marks = line_marks(&text, s);
        let Some(k) = marks.iter().rposition(|m| is_format(m) && covers(m, s, e) && same(&text, m)) else { break };
        let outer = &marks[k];
        let between: Vec<&Mark> = marks[k + 1..].iter().filter(|m| (is_format(m) || matches!(m.what, What::Link(_))) && covers(m, s, e)).collect();
        let open = |v: &[&Mark]| v.iter().map(|m| &text[m.open.clone()]).collect::<String>();
        let close = |v: &[&Mark]| v.iter().rev().map(|m| close_of(&text, m)).collect::<String>();
        // The marks that start right before the words needn't end first; nor those that end right after them start again.
        let (mut l, mut left) = (s, between.clone());
        while let Some(m) = left.pop_if(|m| m.open.end == l) {
            l = m.open.start;
        }
        let (mut r, mut right) = (e, between);
        while let Some(m) = right.pop_if(|m| m.close.start == r) {
            r = m.close.end;
        }
        let l0 = text[..l].trim_end_matches(' ').len();
        let r1 = r + text[r..].len() - text[r..].trim_start_matches(' ').len();
        let before = if l0 <= outer.open.end { vec![(outer.open.start, outer.open.len(), String::new())] } else { vec![(l0, 0, close(&left) + &close_of(&text, outer)), (l, 0, open(&left))] };
        let after = if r1 >= outer.close.start { vec![(outer.close.start, outer.close.len(), String::new())] } else { vec![(r, 0, close(&right)), (r1, 0, text[outer.open.clone()].to_string() + &open(&right))] };
        let head = edited(&text, 0..s, before);
        let tail = edited(&text, e..text.len(), after);
        let new = format!("{head}{}{tail}", &text[s..e]);
        (s, e) = (head.len(), head.len() + e - s);
        text = new;
    }
    let inside = drop_marks(&text, s, e, same);
    (format!("{}{inside}{}", &text[..s], &text[e..]), s, s + inside.len())
}

/// `s..e` without the marks inside it that `same` picks.
fn drop_marks(text: &str, s: usize, e: usize, same: &dyn Fn(&str, &Mark) -> bool) -> String {
    let marks = line_marks(text, s);
    let gone = marks.iter().filter(|m| s <= m.open.start && m.close.end <= e && same(text, m));
    edited(text, s..e, gone.flat_map(|m| [m.open.clone(), m.close.clone()]).map(|r| (r.start, r.len(), String::new())).collect())
}

/// The mark that ends `m`, also when it isn't there yet.
fn close_of(text: &str, m: &Mark) -> String {
    if m.close.is_empty() { format!("</{}>", text[m.open.clone()].trim_matches(['<', '>']).split(' ').next().unwrap()) } else { text[m.close.clone()].into() }
}

/// Put `pre`…`close` around `s..e` (bytes, on one line). Another value of the same kind right around it is replaced.
fn wrap(text: &str, s: usize, e: usize, (pre, close, family): (&str, &str, &str)) -> (String, usize, usize) {
    let marks = line_marks(text, s);
    let inside = drop_marks(text, s, e, &|t, m| of_family(t, m, family));
    let (mut a, mut b) = (s, e);
    while let Some(m) = marks.iter().rfind(|m| is_format(m) && m.inner() == (a..b)) {
        if of_family(text, m, family) {
            let head = format!("{}{pre}{}", &text[..m.open.start], &text[m.open.end..s]);
            let at = head.len();
            return (format!("{head}{inside}{}{close}{}", &text[e..m.close.start], &text[m.close.end..]), at, at + inside.len());
        }
        (a, b) = (m.open.start, m.close.end);
    }
    let at = s + pre.len();
    (format!("{}{pre}{inside}{close}{}", &text[..s], &text[e..]), at, at + inside.len())
}

/// Get `text` ready for a new line at character `at`: formatting ends before it and starts again after it, so no half of a mark
/// is left on either line. Returns the text, where the new line goes, and how many characters after it typing goes on.
pub fn split_marks(text: &str, at: usize) -> (String, usize, usize) {
    let s = byte(text, at);
    let marks = line_marks(text, s);
    let mut left: Vec<&Mark> = marks.iter().filter(|m| is_format(m) && !m.close.is_empty() && covers(m, s, s)).collect();
    let mut right = left.clone();
    // At the start or end of the formatted words the line breaks outside of it.
    let (mut l, mut r) = (s, s);
    while let Some(m) = left.pop_if(|m| m.open.end == l) {
        l = m.open.start;
    }
    if left.is_empty() {
        return (text.into(), chars(&text[..l]), 0);
    }
    while let Some(m) = right.pop_if(|m| m.close.start == r) {
        r = m.close.end;
    }
    if right.is_empty() {
        return (text.into(), chars(&text[..r]), 0);
    }
    let open: String = right.iter().map(|m| &text[m.open.clone()]).collect();
    let close: String = right.iter().rev().map(|m| &text[m.close.clone()]).collect();
    let head = format!("{}{close}", text[..r].trim_end_matches(' '));
    (format!("{head}{open}{}", text[r..].trim_start_matches(' ')), chars(&head), chars(&open))
}

/// The table `src` with an empty column at its end, or without column `remove`.
pub fn table_column(src: &str, remove: Option<usize>) -> String {
    use crate::markdown::{bars, is_table_rule, table_cells};
    let n = table_cells(src).iter().map(Vec::len).max().unwrap_or(0);
    let line = |(k, line): (usize, &str)| {
        let l = line.trim_end();
        let bars = bars(l);
        let Some(&first) = bars.first() else { return line.to_string() };
        let ends = bars[1..].iter().copied().chain(Some(l.len()).filter(|e| bars.last().unwrap() + 1 < *e));
        let mut from = first + 1;
        let mut cells: Vec<&str> = ends.map(|e| &l[std::mem::replace(&mut from, e + 1)..e]).collect();
        match remove {
            Some(c) if c < cells.len() => _ = cells.remove(c),
            Some(_) => {}
            None => cells.resize(n + 1, if is_table_rule(k, l) { " --- " } else { "  " }),
        }
        format!("{}|{}|{}", &l[..first], cells.join("|"), &line[l.len()..])
    };
    src.split('\n').enumerate().map(line).collect::<Vec<_>>().join("\n")
}

/// The word byte `a` is in, or just `a`.
fn word_at(text: &str, a: usize) -> (usize, usize) {
    let word = |c: &char| c.is_alphanumeric();
    let len = |n: usize, c: char| n + c.len_utf8();
    let (l, r) = (text[..a].chars().rev().take_while(word).fold(0, len), text[a..].chars().take_while(word).fold(0, len));
    if l > 0 && r > 0 { (a - l, a + r) } else { (a, a) }
}

/// The parts of `a..b` (bytes) that inline formatting goes around: the words of each line, or the word the cursor is in. No part
/// has only one end of a mark in it.
fn spans(text: &str, a: usize, b: usize) -> Vec<(usize, usize)> {
    // Links, code and the like only as a whole.
    let whole = |marks: &Marks, mut s: usize, mut e: usize| {
        for m in marks.iter().filter(|m| !is_format(m)) {
            let label = matches!(m.what, What::Link(_)) && covers(m, s, e);
            if !label && m.open.start < e && s < m.close.end {
                (s, e) = (s.min(m.open.start), e.max(m.close.end));
            }
        }
        (s, e)
    };
    if a == b {
        let marks = line_marks(text, a);
        let (s, e) = word_at(text, a);
        // Not between the two stars of a "**".
        let edge = marks.iter().flat_map(|m| [&m.open, &m.close]).find(|r| r.start < s && s < r.end && s == e);
        return vec![edge.filter(|_| marks.iter().any(is_format)).map_or(whole(&marks, s, e), |r| (r.end, r.end))];
    }
    let many = text[a..b].contains('\n');
    let mut out = Vec::new();
    let mut at = a;
    for l in text[a..b].split('\n') {
        let ls = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let line = text[ls..].split('\n').next().unwrap();
        let (s, e) = (at.max(ls + lead(line)), at + l.len());
        at = e + 1;
        // Tables and code would break.
        if s < e && !(many && (line.trim_start().starts_with('|') || line.trim_start().starts_with("```"))) {
            let marks = line_marks(text, s);
            let (s, e) = whole(&marks, s, e);
            cut(text, &marks, s, e, &mut out);
        }
    }
    out
}

/// Split `s..e` where only one end of a mark is in it, and leave out the spaces and marks around the parts.
fn cut(text: &str, marks: &Marks, s: usize, e: usize, out: &mut Vec<(usize, usize)>) {
    let (mut s, mut e) = (s, e);
    loop {
        let was = (s, e);
        s += text[s..e].len() - text[s..e].trim_start().len();
        e = s + text[s..e].trim_end().len();
        for m in marks.iter().filter(|m| is_format(m)) {
            if s >= e {
                return;
            }
            let (o, c) = (&m.open, &m.close);
            if (s, e) == (o.start, c.end) && !m.inner().is_empty() {
                (s, e) = (o.end, c.start);
                continue;
            }
            // An end in the middle of a mark, or with only the mark on its side.
            if o.start < s && s < o.end {
                s = o.end;
            } else if c.start <= s && s < c.end {
                s = c.end;
            }
            if o.start < e && e <= o.end {
                e = o.start;
            } else if c.start < e && e < c.end {
                e = c.start;
            }
        }
        if s >= e {
            return;
        }
        if (s, e) == was {
            break;
        }
    }
    for m in marks.iter().filter(|m| is_format(m)) {
        let split = if m.open.end <= s && s < m.close.start && e > m.close.start {
            (m.close.start, m.close.end)
        } else if s <= m.open.start && m.open.end <= e && e < m.close.end {
            (m.open.start, m.open.end)
        } else {
            continue;
        };
        cut(text, marks, s, split.0, out);
        cut(text, marks, split.1, e, out);
        return;
    }
    out.push((s, e));
}

/// Do `to` to every part of the selection (bytes).
fn each(text: &str, a: usize, b: usize, parts: &[(usize, usize)], to: impl Fn(&str, usize, usize) -> (String, usize, usize)) -> (String, usize, usize) {
    if parts.is_empty() {
        return (text.into(), a, b);
    }
    let mut out = text.to_string();
    let (mut start, mut end) = (0, 0);
    for (k, &(s, e)) in parts.iter().enumerate().rev() {
        let len = out.len();
        let (t, s, e) = to(&out, s, e);
        end = if k + 1 == parts.len() { e } else { (end + t.len()) - len };
        start = s;
        out = t;
    }
    if a == b {
        let c = (start + a.saturating_sub(parts[0].0)).min(end);
        return (out, c, c);
    }
    (out, start, end)
}

/// Inline formatting `id` on every part of the selection (bytes). `off`: only take it away.
fn format(id: &str, text: &str, a: usize, b: usize, off: bool) -> Option<(String, usize, usize)> {
    let (pre, close, family) = inline_of(id)?;
    let same = |t: &str, m: &Mark| of_family(t, m, family);
    // Nothing was typed between the marks a button just made.
    let bold = pre == "*" && text[..a].ends_with("**") && !text[..a].ends_with("***");
    if a == b && !pre.is_empty() && !bold && text[..a].ends_with(&pre) && text[a..].starts_with(close) {
        let s = a - pre.len();
        return Some((format!("{}{}", &text[..s], &text[a + close.len()..]), s, s));
    }
    let mut parts = spans(text, a, b);
    let on = |&(s, e): &(usize, usize)| {
        let marks = line_marks(text, s);
        let has = |m: &Mark| text[m.open.clone()] == pre || is_toggle(m);
        marks.iter().rfind(|m| covers(m, s, e) && same(text, m)).is_some_and(has) && marks.iter().filter(|m| s <= m.open.start && m.close.end <= e && same(text, m)).all(has)
    };
    // As in Word: all of it has the format, so it goes; else what lacks it gets it.
    let off = off || pre.is_empty() || parts.iter().all(on);
    if !off {
        parts.retain(|p| !on(p));
    }
    Some(each(text, a, b, &parts, |t, s, e| if off { unwrap(t, s, e, &same) } else { wrap(t, s, e, (&pre, close, family)) }))
}

/// Take a line's alignment and direction off it: (align, right-to-left, text).
fn paragraph(line: &str) -> (&str, bool, &str) {
    let t = line.trim();
    if let Some(r) = t.strip_prefix("<center>") {
        return ("center", false, r.strip_suffix("</center>").unwrap_or(r));
    }
    let Some((tag, r)) = t.strip_prefix("<p ").and_then(|r| r.split_once('>')) else { return ("left", false, line) };
    let align = tag.split("align=\"").nth(1).and_then(|a| a.split('"').next()).unwrap_or("left");
    (align, tag.contains("dir=\"rtl\""), r.strip_suffix("</p>").unwrap_or(r))
}

/// What the toolbar shows about the text at the cursor.
#[derive(Default, Debug, PartialEq)]
pub struct Look {
    /// Ids of the buttons that are on.
    pub on: Vec<&'static str>,
    pub font: String,
    pub size: String,
}

pub fn look(text: &str, a: usize, b: usize) -> Look {
    let (ba, bb) = (byte(text, a.min(b)), byte(text, a.max(b)));
    let (s, e) = spans(text, ba, bb).first().copied().unwrap_or((ba, ba));
    let mut out = Look::default();
    for m in line_marks(text, s).iter().filter(|m| covers(m, s, e)) {
        let o = &text[m.open.clone()];
        let value = |family: &str| o.strip_prefix(family).map(|v| v.trim_end_matches("\">").to_string());
        match m.what {
            What::Bold => out.on.push("bold"),
            What::Italic => out.on.push("italic"),
            What::Strike => out.on.push("strike"),
            What::Sub => out.on.push("sub"),
            What::Sup => out.on.push("sup"),
            What::Under => out.on.push("underline"),
            _ => {}
        }
        out.font = value("<span style=\"font-family:").unwrap_or(out.font);
        out.size = value("<span style=\"font-size:").map(|v| v.trim_end_matches("px").to_string()).unwrap_or(out.size);
    }
    let ls = text[..ba].rfind('\n').map_or(0, |i| i + 1);
    let line = text[ls..].split('\n').next().unwrap_or("");
    let (align, rtl, _) = paragraph(line);
    out.on.extend(["left", "center", "right", "justify"].into_iter().find(|x| *x == align));
    out.on.push(if rtl { "rtl" } else { "ltr" });
    let t = line.trim_start();
    if strip_list(t).len() < t.len() {
        out.on.push(if t.starts_with(|c: char| c.is_ascii_digit()) { "ol" } else { "ul" });
    }
    out
}

/// The lines around character `at` that belong together: up to an empty line on both sides.
pub fn run_around(text: &str, at: usize) -> std::ops::Range<usize> {
    let b = byte(text, at);
    let (mut s, mut e) = (text[..b].rfind('\n').map_or(0, |i| i + 1), text[b..].find('\n').map_or(text.len(), |i| b + i));
    if text[s..e].trim().is_empty() {
        return s..e;
    }
    while s > 0 {
        let p = text[..s - 1].rfind('\n').map_or(0, |i| i + 1);
        if text[p..s - 1].trim().is_empty() {
            break;
        }
        s = p;
    }
    while e < text.len() {
        let n = text[e + 1..].find('\n').map_or(text.len(), |i| e + 1 + i);
        if text[e + 1..n].trim().is_empty() {
            break;
        }
        e = n;
    }
    s..e
}

/// Change upper and lower case, but not inside tags and web addresses.
fn change_case(mode: &str, s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let (mut start, mut word, mut skip) = (true, false, None);
    for (i, c) in s.char_indices() {
        if skip.is_none() && c == '<' && s[i + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/') && s[i..].contains('>') {
            skip = Some('>');
        } else if skip.is_none() && c == '(' && s[..i].ends_with(']') {
            skip = Some(')');
        }
        if let Some(end) = skip {
            out.push(c);
            skip = skip.filter(|_| c != end);
            continue;
        }
        let up = match mode {
            "upper" => true,
            "lower" => false,
            "title" => !word,
            "toggle" => c.is_lowercase(),
            _ => start,
        };
        if up { out.extend(c.to_uppercase()) } else { out.extend(c.to_lowercase()) }
        if c.is_alphanumeric() {
            start = false;
        } else if matches!(c, '.' | '!' | '?' | '\n') {
            start = true;
        }
        word = c.is_alphanumeric() || (word && matches!(c, '\'' | '’'));
    }
    out
}

/// Lines in order A to Z, or Z to A when they already were. Indented lines stay with the line above them, numbers start again
/// at 1, and a table keeps its header.
fn sort(lines: &[&str]) -> String {
    let head = if lines.len() > 2 && lines[1].trim_start().starts_with('|') && lines[1].contains("--") { 2 } else { 0 };
    let depth = |l: &str| l.len() - l.trim_start().len();
    let least = lines[head..].iter().filter(|l| !l.trim().is_empty()).map(|l| depth(l)).min().unwrap_or(0);
    let mut items: Vec<Vec<&str>> = Vec::new();
    for l in &lines[head..] {
        match items.last_mut() {
            Some(i) if depth(l) > least || l.trim().is_empty() => i.push(l),
            _ => items.push(vec![l]),
        }
    }
    let key = |i: &Vec<&str>| strip_format(&i[0][lead(i[0])..], true).to_lowercase();
    let order = |a: &Vec<&str>, b: &Vec<&str>| {
        let (a, b) = (key(a), key(b));
        match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
            (Ok(x), Ok(y)) => x.total_cmp(&y),
            _ => a.cmp(&b),
        }
    };
    if items.is_sorted_by(|a, b| order(a, b).is_le()) {
        items.sort_by(|a, b| order(b, a));
    } else {
        items.sort_by(order);
    }
    let mut n = 0;
    let mut out: Vec<String> = lines[..head].iter().map(|l| l.to_string()).collect();
    for i in items {
        let t = i[0].trim_start();
        let digits = t.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && strip_list(t).len() < t.len() {
            n += 1;
            out.push(format!("{}{n}{}", &i[0][..depth(i[0])], &t[digits..]));
        } else {
            out.push(i[0].into());
        }
        out.extend(i[1..].iter().map(|l| l.to_string()));
    }
    out.join("\n")
}

/// Number every level of indented lines on its own; with `bullets` only the first level.
fn multilevel(lines: &[&str], bullets: bool) -> String {
    let mut levels: Vec<(usize, usize)> = Vec::new();
    let mut out = Vec::new();
    for l in lines {
        let t = l.trim_start();
        if t.is_empty() {
            out.push(l.to_string());
            continue;
        }
        let depth = l.len() - t.len();
        levels.retain(|x| x.0 <= depth);
        match levels.last_mut() {
            Some(x) if x.0 == depth => x.1 += 1,
            _ => levels.push((depth, 1)),
        }
        let mark = if bullets && levels.len() > 1 { "- ".into() } else { format!("{}. ", levels.last().unwrap().1) };
        out.push(format!("{}{mark}{}", &l[..depth], strip_list(t)));
    }
    out.join("\n")
}

/// Run edit command `id` on `text` with the selection `a..b` (characters). Returns the new text and selection.
pub fn apply(id: &str, text: &str, a: usize, b: usize) -> Option<(String, usize, usize)> {
    let (a, b) = (a.min(b), a.max(b));
    let (ba, bb) = (byte(text, a), byte(text, b));
    if let Some(new) = id.strip_prefix("text:") {
        let at = a + chars(new);
        return Some((format!("{}{new}{}", &text[..ba], &text[bb..]), at, at));
    }
    if inline_of(id).is_some() {
        // Two that can't both be: one highlight color, and not above and below the line at once.
        let other = match id.split(':').next().unwrap() {
            "highlight" => "mark:",
            "mark" | "bg-color" => "highlight",
            "sub" => "sup",
            "sup" => "sub",
            _ => "",
        };
        let (mut t, mut x, mut y) = (text.to_string(), ba, bb);
        if !other.is_empty() {
            (t, x, y) = format(other, &t, x, y, true)?;
        }
        let (t, x, y) = format(id, &t, x, y, false)?;
        let (x, y) = (chars(&t[..x]), chars(&t[..y]));
        return Some((t, x, y));
    }
    if let Some(mode) = id.strip_prefix("case:") {
        let (s, e) = if ba == bb { word_at(text, ba) } else { (ba, bb) };
        let new = change_case(mode, &text[s..e]);
        let (from, to) = (chars(&text[..s]), chars(&text[..s]) + chars(&new));
        let out = format!("{}{new}{}", &text[..s], &text[e..]);
        return Some(if a == b { (out, a, a) } else { (out, from, to) });
    }
    if id == "clear" && ba != bb {
        let (t, s, e) = each(text, ba, bb, &spans(text, ba, bb), |t, s, e| unwrap(t, s, e, &|_, m| is_format(m) || m.what == What::Code));
        let new = strip_format(&t[s..e], false);
        let from = chars(&t[..s]);
        return Some((format!("{}{new}{}", &t[..s], &t[e..]), from, from + chars(&new)));
    }
    if let Some((pre, post)) = wrap_of(id) {
        let pc = chars(pre);
        // Toggle off when the selection is already wrapped.
        if text[..ba].ends_with(pre) && text[bb..].starts_with(post) {
            let out = format!("{}{}{}", &text[..ba - pre.len()], &text[ba..bb], &text[bb + post.len()..]);
            return Some((out, a - pc, b - pc));
        }
        let out = format!("{}{pre}{}{post}{}", &text[..ba], &text[ba..bb], &text[bb..]);
        return Some((out, a + pc, b + pc));
    }
    if let Some(ins) = insertion(id) {
        let out = format!("{}{ins}{}", &text[..bb], &text[bb..]);
        let at = b + chars(ins);
        return Some((out, at, at));
    }
    // Line-based edits: work on whole lines touched by the selection.
    let ls = text[..ba].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let le = text[bb..].find('\n').map(|i| bb + i).unwrap_or(text.len());
    let block = &text[ls..le];
    let lines: Vec<&str> = block.split('\n').collect();
    let new_block: String = match id {
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            let n: usize = id[1..].parse().unwrap();
            let mark = format!("{} ", "#".repeat(n));
            lines
                .iter()
                .map(|l| {
                    let bare = l.trim_start_matches('#').trim_start();
                    if l.starts_with(&mark) && !l[n..].starts_with('#') { bare.to_string() } else { format!("{mark}{bare}") }
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        "ul" => toggle_prefix(&lines, |_| "- ".to_string()),
        "ol" | "number" => toggle_prefix(&lines, |i| format!("{}. ", i + 1)),
        "ol-paren" => toggle_prefix(&lines, |i| format!("{}) ", i + 1)),
        "multilevel" | "multibullet" => multilevel(&lines, id == "multibullet"),
        "sort" => sort(&lines),
        "left" | "center" | "right" | "justify" | "ltr" | "rtl" => {
            let set = |l: &&str| {
                let (align, rtl, inner) = paragraph(l);
                if inner.trim().is_empty() && lines.len() > 1 {
                    return l.to_string();
                }
                let (align, rtl) = if matches!(id, "ltr" | "rtl") { (align, id == "rtl") } else { (id, rtl) };
                match (align, rtl) {
                    ("left", false) => inner.to_string(),
                    ("center", false) => format!("<center>{inner}</center>"),
                    ("left", true) => format!("<p dir=\"rtl\">{inner}</p>"),
                    (_, true) => format!("<p align=\"{align}\" dir=\"rtl\">{inner}</p>"),
                    _ => format!("<p align=\"{align}\">{inner}</p>"),
                }
            };
            lines.iter().map(set).collect::<Vec<_>>().join("\n")
        }
        "check" => toggle_prefix(&lines, |_| "- [ ] ".to_string()),
        "indent" => lines.iter().map(|l| format!("\t{l}")).collect::<Vec<_>>().join("\n"),
        "outdent" => lines.iter().map(|l| l.strip_prefix('\t').or_else(|| l.strip_prefix("    ")).unwrap_or(l).to_string()).collect::<Vec<_>>().join("\n"),
        "clear" => strip_format(block, false),
        "plain" => strip_format(block, true),
        "full-half" => block.chars().map(|c| match c as u32 { 0xFF01..=0xFF5E => char::from_u32(c as u32 - 0xFEE0).unwrap(), 0x3000 => ' ', _ => c }).collect(),
        "blank-insert" => lines.iter().filter(|l| !l.trim().is_empty()).copied().collect::<Vec<_>>().join("\n\n"),
        "blank-remove" => lines.iter().filter(|l| !l.trim().is_empty()).copied().collect::<Vec<_>>().join("\n"),
        "split" => block.replace(". ", ".\n").replace("? ", "?\n").replace("! ", "!\n"),
        "merge" => lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" "),
        "dedupe" => {
            let mut seen = std::collections::HashSet::new();
            lines.iter().filter(|l| l.trim().is_empty() || seen.insert(l.trim().to_string())).copied().collect::<Vec<_>>().join("\n")
        }
        "trim" => lines.iter().map(|l| l.trim_end()).collect::<Vec<_>>().join("\n"),
        "shrink" => lines.iter().map(|l| l.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n"),
        "nospace" => block.chars().filter(|c| !c.is_whitespace() || *c == '\n').collect(),
        "list-table" => list_to_table(&lines),
        "table-list" => table_to_list(&lines),
        _ => return None,
    };
    let out = format!("{}{new_block}{}", &text[..ls], &text[le..]);
    let start = chars(&text[..ls]);
    if a == b && lines.len() == 1 {
        // The cursor stays at the same letter.
        let tail = |s: &str| ["</center>", "</p>"].iter().find(|t| s.ends_with(**t)).map_or(0, |t| t.len());
        let after = chars(&text[bb..le]).saturating_sub(tail(block)) + tail(&new_block);
        let at = start + chars(&new_block).saturating_sub(after);
        return Some((out, at, at));
    }
    Some((out, start, start + chars(&new_block)))
}

fn insertion(id: &str) -> Option<&'static str> {
    Some(match id {
        "table" => "\n| Column 1 | Column 2 | Column 3 |\n| --- | --- | --- |\n|  |  |  |\n",
        "hr" => "\n\n---\n",
        "ins:graph-pie" => "\n```graph-pie\ntitle: Pie chart\nsegments:\n  - name: Value 1\n    value: 25\n  - name: Value 2\n    value: 25\n  - name: Value 3\n    value: 25\n  - name: Value 4\n    value: 25\n```\n",
        "ins:graph-scale" => "\n```graph-scale\ntitle: Scale\nsteps: 8\nlines:\n  - left: Value A\n    right: Value B\n    value: 6\n  - left: Value A\n    right: Value B\n    value: 2\n```\n",
        "ins:graph-grid" => "\n```graph-grid\ntitle: Grid\ncolumns: [Value A1, Value B1]\nrows: [Value A2, Value B2]\ncells:\n  - [Edit Text, {icon: check}]\n  - [{icon: cross}, \"\"]\n```\n",
        "ins:graph-venn" => "\n```graph-venn\ntitle: Venn diagram\ncircles:\n  - label: Value A\n  - label: Value B\noverlaps:\n  - sets: [1, 2]\n    label: Value C\n```\n",
        "ins:graph-nested" => "\n```graph-nested\ntitle: Nested circles\ncircles:\n  - label: Value A\n  - label: Value B\n```\n",
        "ins:graph-radar" => "\n```graph-radar\ntitle: Radar chart\nsteps: 5\naxes: [Var 1, Var 2, Var 3, Var 4, Var 5]\nshapes:\n  - values: [3, 4, 2, 5, 3]\n```\n",
        "ins:sankey" => "\n```sankey\n// title: Monthly budget\nWages [1500] Budget\nBudget [500] Rent #f28e2b\nBudget [*] Savings #59a14f\n```\n",
        "ins:warframe-build" => "\n```warframe-build\nwarframe: Excalibur\naura: Steel Charge\nexilus: Power Drift\nmods:\n  - Intensify\n  - Streamline\n  - Vitality\n  - Redirection\narcanes:\n  - Arcane Energize\nabilities:\n  - Slash Dash\n  - Radial Blind\n  - Radial Javelin\n  - Exalted Blade\n```\n",
        "ins:media-tracker" => "\n```media-tracker\n- [ ] Dune (2021) #movie\n- [ ] Project Hail Mary #book\n```\n",
        "ins:palette" => "\n```palette\n#264653, #2a9d8f, #e9c46a, #f4a261, #e76f51\n```\n",
        "ins:vid" => "\n```vid\nhttps://www.youtube.com/watch?v=\n```\n",
        "ins:callout" => "\n> [!note] Title\n> Callout text\n",
        _ => return None,
    })
}

fn toggle_prefix(lines: &[&str], mark: impl Fn(usize) -> String) -> String {
    // Empty lines between the others stay empty and don't count.
    let skip = |l: &str| lines.len() > 1 && l.trim().is_empty();
    let full = || lines.iter().filter(|l| !skip(l)).enumerate();
    let all_have = full().all(|(i, l)| l.trim_start().starts_with(mark(i).trim_end()));
    let mut new = full().map(|(i, l)| {
        let indent = &l[..l.len() - l.trim_start().len()];
        let bare = strip_list(l.trim_start());
        if all_have { format!("{indent}{bare}") } else { format!("{indent}{}{bare}", mark(i)) }
    });
    lines.iter().map(|l| if skip(l) { l.to_string() } else { new.next().unwrap() }).collect::<Vec<_>>().join("\n")
}

fn strip_list(t: &str) -> &str {
    if let Some(r) = t.strip_prefix(['-', '*', '+']).and_then(|r| r.strip_prefix(' ')) {
        return ["[ ] ", "[x] ", "[X] "].iter().find_map(|b| r.strip_prefix(b)).unwrap_or(r);
    }
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    let r = &t[digits..];
    r.strip_prefix(". ").or(r.strip_prefix(") ")).filter(|_| digits > 0).unwrap_or(t)
}

/// Remove inline formatting marks (and with `plain`, links and headings too).
pub fn strip_format(s: &str, plain: bool) -> String {
    let line = |l: &str| {
        let gone = |_: &str, m: &Mark| is_format(m) || matches!(m.what, What::Code | What::Stray) || plain && matches!(m.what, What::Wiki(_) | What::Embed(_) | What::Link(_));
        let l = drop_marks(l, 0, l.len(), &gone);
        if plain { l.trim_start_matches('#').trim_start().to_string() } else { l }
    };
    s.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

fn list_to_table(lines: &[&str]) -> String {
    // Each top-level item is a row; its indented items are the row's other cells.
    let mut rows: Vec<Vec<String>> = Vec::new();
    for l in lines {
        if l.trim().is_empty() {
            continue;
        }
        let nested = l.starts_with('\t') || l.starts_with("  ");
        let cell = crate::markdown::cell_source(strip_list(l.trim()));
        match rows.last_mut() {
            Some(r) if nested => r.push(cell),
            _ => rows.push(vec![cell]),
        }
    }
    let n = rows.iter().map(|r| r.len()).max().unwrap_or(1);
    let row = |r: &Vec<String>| format!("| {} |", (0..n).map(|i| r.get(i).map(String::as_str).unwrap_or("")).collect::<Vec<_>>().join(" | "));
    let mut out = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        out.push(row(r));
        if i == 0 {
            out.push(format!("|{}", " --- |".repeat(n)));
        }
    }
    out.join("\n")
}

fn table_to_list(lines: &[&str]) -> String {
    let mut out = Vec::new();
    let table = lines.iter().map(|l| l.trim()).filter(|l| l.starts_with('|')).collect::<Vec<_>>().join("\n");
    for row in crate::markdown::table_cells(&table) {
        let cells: Vec<String> = row.into_iter().map(|c| table[c].replace("\\|", "|")).collect();
        if let Some((first, rest)) = cells.split_first() {
            out.push(format!("- {first}"));
            for c in rest.iter().filter(|c| !c.is_empty()) {
                out.push(format!("\t- {c}"));
            }
        }
    }
    out.join("\n")
}

/// Smart lists: what Enter does at character `at` of a list line. Returns the new text and cursor, or None for a plain Enter.
pub fn next_item(text: &str, at: usize) -> Option<(String, usize)> {
    let b = byte(text, at);
    let ls = text[..b].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let le = text[b..].find('\n').map(|i| b + i).unwrap_or(text.len());
    let line = &text[ls..le];
    let t = line.trim_start();
    let rest = strip_list(t);
    let mark = &t[..t.len() - rest.len()];
    let indent = &line[..line.len() - t.len()];
    if mark.is_empty() || b < ls + indent.len() + mark.len() {
        return None;
    }
    if rest.trim().is_empty() {
        // Enter on an empty item ends the list.
        return Some((format!("{}{}", &text[..ls], &text[le..]), chars(&text[..ls])));
    }
    let next = match mark.trim_end().trim_end_matches(['.', ')']).parse::<u64>() {
        Ok(n) => format!("{}{} ", n.saturating_add(1), if mark.contains(')') { ')' } else { '.' }),
        Err(_) => mark.replace("[x]", "[ ]").replace("[X]", "[ ]"),
    };
    let ins = format!("\n{indent}{next}");
    Some((format!("{}{ins}{}", &text[..b], &text[b..]), at + chars(&ins)))
}

/// Auto-pairing: what typing `c` over the selection `a..b` does. Returns the new text and selection, or None to type it as usual.
pub fn pair(c: char, text: &str, a: usize, b: usize, brackets: bool, markdown: bool) -> Option<(String, usize, usize)> {
    let (ba, bb) = (byte(text, a), byte(text, b));
    let (before, after) = (&text[..ba], &text[bb..]);
    let (prev, next) = (before.chars().next_back(), after.chars().next());
    let is_md = matches!(c, '*' | '_' | '`' | '~' | '=');
    if (is_md && !markdown) || (!is_md && !brackets) {
        return None;
    }
    // Typing a closing mark that is already there steps over it.
    if a == b && next == Some(c) && matches!(c, ')' | ']' | '}' | '"' | '\'' | '*' | '_' | '`') {
        return Some((text.to_string(), a + 1, a + 1));
    }
    let close = match c {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '"' | '\'' | '*' | '_' | '`' | '~' | '=' => c,
        _ => return None,
    };
    if a == b {
        let room = next.is_none_or(|n| n.is_whitespace() || matches!(n, ')' | ']' | '}'));
        let word = prev.is_some_and(char::is_alphanumeric);
        let line_start = before.rsplit('\n').next().unwrap_or("").trim().is_empty();
        // "don't", "* item" and "```" are not pairs; "~" and "=" only wrap selections.
        if !room || matches!(c, '~' | '=') || (c == close && (word || prev == Some(c))) || (is_md && line_start) {
            return None;
        }
    }
    Some((format!("{before}{c}{}{close}{after}", &text[ba..bb]), a + 1, b + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_continue_and_marks_pair() {
        assert_eq!(next_item("- a", 3), Some(("- a\n- ".into(), 6)));
        assert_eq!(next_item("  9. é", 6), Some(("  9. é\n  10. ".into(), 13)));
        assert_eq!(next_item("- [x] a", 7).unwrap().0, "- [x] a\n- [ ] ");
        assert_eq!(next_item("- a\n- ", 6), Some(("- a\n".into(), 4)));
        assert_eq!(next_item("plain", 5), None);
        assert_eq!(next_item("- a", 0), None);
        let p = |c, t, a, b| pair(c, t, a, b, true, true);
        assert_eq!(p('(', "", 0, 0), Some(("()".into(), 1, 1)));
        assert_eq!(p(')', "()", 1, 1), Some(("()".into(), 2, 2)));
        assert_eq!(p('*', "a word", 2, 6), Some(("a *word*".into(), 3, 7)));
        assert_eq!(p('\'', "don", 3, 3), None);
        assert_eq!(p('*', "", 0, 0), None);
        assert_eq!(p('(', "word", 0, 0), None);
        assert_eq!(pair('(', "", 0, 0, false, true), None);
    }

    #[test]
    fn wraps_and_unwraps() {
        let (t, a, b) = apply("bold", "say hi now", 4, 6).unwrap();
        assert_eq!((t.as_str(), a, b), ("say **hi** now", 6, 8));
        let (t, a, b) = apply("bold", &t, a, b).unwrap();
        assert_eq!((t.as_str(), a, b), ("say hi now", 4, 6));
    }

    #[test]
    fn formatting_works_like_in_a_word_processor() {
        // `|` marks the selection or cursor, before and after.
        let run = |id: &str, t: &str| {
            let at: Vec<usize> = t.chars().enumerate().filter(|c| c.1 == '|').map(|c| c.0).collect();
            let (a, b) = (at[0], at.get(1).map_or(at[0], |b| b - 1));
            let (t, a, b) = apply(id, &t.replace('|', ""), a, b).unwrap();
            let c: Vec<char> = t.chars().collect();
            let part = |r: std::ops::Range<usize>| c[r].iter().collect::<String>();
            if a == b { format!("{}|{}", part(0..a), part(a..c.len())) } else { format!("{}|{}|{}", part(0..a), part(a..b), part(b..c.len())) }
        };
        assert_eq!(run("bold", "a wo|rd"), "a **wo|rd**");
        assert_eq!(run("bold", "|word |x"), "**|word|** x");
        assert_eq!(run("bold", "|**word**|"), "|word|");
        assert_eq!(run("italic", "**|word|**"), "***|word|***");
        assert_eq!(run("bold", "***|word|***"), "*|word|*");
        assert_eq!(run("bold", "**one |two| three**"), "**one** |two| **three**");
        assert_eq!(run("bold", "- |a\n\n1. b|"), "- **|a**\n\n1. **b|**");
        assert_eq!(run("bold", "**|a**\nb|"), "**a**\n**|b|**");
        assert_eq!(run("size:18", "|é|"), "<span style=\"font-size:18px\">|é|</span>");
        assert_eq!(run("size:20", "<span style=\"font-size:18px\">**|é|**</span>"), "<span style=\"font-size:20px\">**|é|**</span>");
        assert_eq!(run("size:", "<span style=\"font-size:18px\">**|é|**</span>"), "**|é|**");
        assert_eq!(run("font:Arial", "<span style=\"font-size:18px\">|x|</span>"), "<span style=\"font-size:18px\"><span style=\"font-family:Arial\">|x|</span></span>");
        assert_eq!(run("underline", "<u style=\"text-decoration-style:wavy\">a |b| c</u>"), "<u style=\"text-decoration-style:wavy\">a <u>|b|</u> c</u>");
        assert_eq!(run("mark:#ff0000", "==|b|=="), "<span style=\"background:#ff0000\">|b|</span>");
        assert_eq!(run("sup", "<sub>|2|</sub>"), "<sup>|2|</sup>");
        assert_eq!(run("text:Ω", "a|b|c"), "aΩ|c");
        assert_eq!(run("clear", "a **<u>|b|</u>** *c*"), "a |b| *c*");
        // The whole selection gets it, or loses it, also when only a part has it or it crosses other marks.
        assert_eq!(run("bold", "|**a** b|"), "**|a b|**".replace("a b", "a b"));
        assert_eq!(run("bold", "a |b **c** d| e"), "a **|b c d|** e");
        assert_eq!(run("bold", "*a |b* c| d"), "*a **|b*** **c|** d");
        assert_eq!(run("bold", "**a *b |c| d* e**"), "**a *b*** *|c|* ***d* e**");
        assert_eq!(run("italic", "**one |two|**"), "**one *|two|***");
        assert_eq!(run("bold", "|# Title|"), "# **|Title|**");
        assert_eq!(run("bold", "|> - a|"), "> - **|a|**");
        assert_eq!(run("bold", "see https://a.b/x|y ok"), "see **https://a.b/x|y** ok");
        assert_eq!(run("bold", "[[No|te]] x"), "**[[No|te]]** x");
        assert_eq!(run("bold", "a |b"), "a **|**b");
        assert_eq!(run("bold", "a **|**b"), "a |b");
        assert_eq!(run("bold", "**a|**"), "**a**|");
        assert_eq!(run("clear", "**a *b |c| d***"), "**a *b*** |c| ***d***");
        assert_eq!(run("clear", "|<b>x</b> [**l**](u)|"), "|x [l](u)|");
        assert_eq!(run("size:20", "|a <span style=\"font-size:9px\">b</span>|"), "<span style=\"font-size:20px\">|a b|</span>");
        assert_eq!(run("center", "a|b"), "<center>a|b</center>");
        assert_eq!(run("rtl", "<center>a|b</center>"), "<p align=\"center\" dir=\"rtl\">a|b</p>");
        assert_eq!(run("left", "<p align=\"right\" dir=\"rtl\">a|b</p>"), "<p dir=\"rtl\">a|b</p>");
        assert_eq!(run("ltr", "<p dir=\"rtl\">a|b</p>"), "a|b");
        assert_eq!(run("case:title", "|don't STOP <u>me</u> [x](http://a.b)|"), "|Don't Stop <u>Me</u> [X](http://a.b)|");
        assert_eq!(run("case:sentence", "|HI YOU. yes|"), "|Hi you. Yes|");
        assert_eq!(run("case:upper", "a wo|rd"), "a WO|RD");
        assert_eq!(run("sort", "|2. b\n\tb1\n1. a|"), "|1. a\n2. b\n\tb1|");
        assert_eq!(run("sort", "|a\nb|"), "|b\na|");
        assert_eq!(run("sort", "|10\n9|"), "|9\n10|");
        assert_eq!(run("sort", "|| n ||"), run("sort", "|| n ||"));
        assert_eq!(run("multilevel", "|a\n\tb\n\tc\nd|"), "|1. a\n\t1. b\n\t2. c\n2. d|");
        assert_eq!(run("multibullet", "|a\n\tb|"), "|1. a\n\t- b|");
        assert_eq!(run("ol-paren", "|a\n\nb|"), "|1) a\n\n2) b|");
        let l = look("- **a <span style=\"font-size:18px\">b</span>**", 35, 35);
        assert_eq!((l.on, l.size.as_str()), (vec!["bold", "left", "ltr", "ul"], "18"));
        assert_eq!(run_around("a\n\nb\nc\n\nd", 3), 3..6);
    }

    #[test]
    fn line_tools() {
        assert_eq!(apply("h2", "title\nx", 0, 0).unwrap().0, "## title\nx");
        assert_eq!(apply("ul", "a\nb", 0, 3).unwrap().0, "- a\n- b");
        assert_eq!(apply("ul", "- a\n- b", 0, 7).unwrap().0, "a\nb");
        assert_eq!(apply("dedupe", "a\nb\na", 0, 5).unwrap().0, "a\nb");
        assert_eq!(apply("list-table", "- A\n\t- 1\n- B\n\t- 2", 0, 16).unwrap().0, "| A | 1 |\n| --- | --- |\n| B | 2 |");
        assert_eq!(apply("table-list", "| A | 1 |\n| --- | --- |", 0, 20).unwrap().0, "- A\n\t- 1");
        assert_eq!(strip_format("<u>**hi**</u> ==x==", false), "hi x");
        assert_eq!(strip_format("***a** b* `c` 2 * 3 == 6\n* item", false), "a b c 2 * 3 == 6\n* item");
        // Enter inside formatted words leaves whole marks on both lines.
        let enter = |t: &str| {
            let (t, a, more) = split_marks(&t.replace('^', ""), t.chars().position(|c| c == '^').unwrap());
            let t: Vec<char> = t.chars().collect();
            let part = |r: &[char]| r.iter().collect::<String>();
            format!("{}⏎{}^{}", part(&t[..a]), part(&t[a..a + more]), part(&t[a + more..]))
        };
        assert_eq!(enter("<u>one^</u>"), "<u>one</u>⏎^");
        assert_eq!(enter("**^one**"), "⏎^**one**");
        assert_eq!(enter("**a *one^ two* b**"), "**a *one***⏎***^two* b**");
        assert_eq!(enter("pl^ain"), "pl⏎^ain");
        // Columns, also with short rows and a missing "|".
        let t = "| a | b |\n| --- | :-: |\n| x \\| y |\r\n| 1 | 2";
        let more = table_column(t, None);
        assert_eq!(more, "| a | b |  |\n| --- | :-: | --- |\n| x \\| y |  |  |\r\n| 1 | 2|  |");
        assert_eq!(table_column(&more, Some(0)), "| b |  |\n| :-: | --- |\n|  |  |\r\n| 2|  |");
        // A "|" in a cell stays in its cell, both ways.
        let table = "| a \\| b | c |\n| --- | --- |";
        assert_eq!(apply("table-list", table, 0, chars(table)).unwrap().0, "- a | b\n\t- c");
        assert_eq!(apply("list-table", "- a | b\n\t- c", 0, 11).unwrap().0, table);
    }
}

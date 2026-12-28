//! Commands: the list the command palette and "/" menu show, and the text edits behind the Editing Toolbar
//! buttons (bold, headings, lists, text tools...). Edits work on character positions of the selection.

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
    c("app:toggle-mode", "Toggle reading view", "book-open"),
    c("app:palette", "Command palette: Open command palette", "terminal"),
    c("app:bookmark", "Bookmarks: Bookmark or unbookmark current file", "bookmark"),
    c("app:bookmarks", "Bookmarks: Show bookmarks", "bookmark"),
    c("app:random", "Open random note", "dice"),
    c("app:readable", "Toggle readable line length", "ruler"),
    c("app:theme", "Toggle light and dark mode", "sun"),
    c("app:bionic", "Toggle bionic reading", "eye-off"),
    c("app:sidebar", "Toggle left sidebar", "sidebar"),
    c("app:reveal", "Reveal active file in navigation", "crosshair"),
    c("app:home", "Open new Home tab", "house"),
    c("app:settings", "Open settings", "settings"),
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
    c("check", "Editing Toolbar: Checklist", "square-check"),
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
    ("app:palette", "Command palette"),
    ("app:bionic", "Bionic reading"),
    ("app:readable", "Readable line length"),
    ("app:theme", "Light and dark mode"),
    ("app:toggle-mode", "Toggle reading view"),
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

const MARKS: [&str; 4] = ["**", "~~", "==", "*"];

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

/// The closing mark of an opening one.
fn close_of(open: &str) -> Option<String> {
    if MARKS.contains(&open) {
        return Some(open.into());
    }
    let name = open.strip_prefix('<')?.split([' ', '>']).next()?;
    ["u", "font", "span", "sub", "sup", "b", "i", "mark"].contains(&name).then(|| format!("</{name}>"))
}

/// The tag that ends, or the mark that stands, right before `at`, when its closing mark is right after `end`.
fn around(text: &str, at: usize, end: usize) -> Option<&str> {
    let before = &text[..at];
    let open = match MARKS.iter().find(|m| before.ends_with(**m)) {
        Some(m) => &before[at - m.len()..],
        None if before.ends_with('>') => &before[before.rfind('<')?..],
        None => return None,
    };
    text[end..].starts_with(&close_of(open)?).then_some(open)
}

/// The mark or tag `s` starts with, when all of `s` is inside it.
fn inside(s: &str) -> Option<&str> {
    let open = match MARKS.iter().find(|m| s.starts_with(**m)) {
        Some(m) => &s[..m.len()],
        None if s.starts_with('<') => &s[..=s.find('>')?],
        None => return None,
    };
    let close = close_of(open)?;
    let inner = s[open.len()..].strip_suffix(&close)?;
    (!inner.is_empty() && !inner.contains(&close)).then_some(open)
}

/// The marks open at byte `at`, outermost first, looking at its line only.
fn open_at(text: &str, at: usize) -> Vec<&str> {
    let ls = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let le = text[at..].find('\n').map_or(text.len(), |i| at + i);
    let mut out: Vec<&str> = Vec::new();
    let mut i = ls + lead(&text[ls..le]).min(at - ls);
    while i < at {
        let r = &text[i..le];
        if let Some(e) = r.find('>').filter(|&e| r.starts_with('<') && i + e < at) {
            let tag = &r[..=e];
            if let Some(k) = out.iter().rposition(|o| close_of(o).as_deref() == Some(tag)) {
                out.remove(k);
            } else if close_of(tag).is_some() {
                out.push(tag);
            }
            i += e + 1;
        } else if let Some(m) = MARKS.iter().find(|m| r.starts_with(**m) && i + m.len() <= at) {
            if let Some(k) = out.iter().rposition(|o| o == m) {
                out.remove(k);
            } else if r[m.len()..].contains(m) && !r[m.len()..].starts_with(' ') {
                out.push(&r[..m.len()]);
            }
            i += m.len();
        } else {
            i += r.chars().next().map_or(1, char::len_utf8);
        }
    }
    out
}

/// Length of what a line starts with that isn't its text: indentation, list mark, "## ".
fn lead(line: &str) -> usize {
    let t = line.trim_start();
    let bare = strip_list(t);
    let text = bare.trim_start_matches('#');
    let bare = if text.len() < bare.len() && text.starts_with(' ') { text.trim_start() } else { bare };
    line.len() - bare.len()
}

/// Is a mark of this family on: `open` is the one found around the text.
fn of_family(open: &str, close: &str, family: &str) -> bool {
    close_of(open).as_deref() == Some(close) && open.starts_with(family)
}

/// Put `pre`…`close` around `a..b` (bytes, on one line), or take it away when `pre` is empty or `off`. Another value of the same
/// kind right around it is replaced. Returns the text and where the same words are now.
fn inline(text: &str, a: usize, b: usize, (pre, close, family): (&str, &str, &str), off: bool) -> (String, usize, usize) {
    let (mut s, mut e) = (a, b);
    loop {
        let Some(open) = around(text, s, e) else { break };
        let (s0, e1) = (s - open.len(), e + close_of(open).unwrap().len());
        if of_family(open, close, family) {
            let (new, end) = if off || pre.is_empty() { ("", "") } else { (pre, close) };
            let shift = |p: usize| p - open.len() + new.len();
            return (format!("{}{new}{}{end}{}", &text[..s0], &text[s..e], &text[e1..]), shift(a), shift(b));
        }
        (s, e) = (s0, e1);
    }
    let outer = open_at(text, a).into_iter().rev().find(|o| of_family(o, close, family));
    match outer {
        // Part of a longer formatted text: that ends before these words and goes on after them, spaces left outside.
        Some(open) if off || pre.is_empty() => {
            let before = text[..a].trim_end_matches(' ').len();
            let after = b + (text[b..].len() - text[b..].trim_start_matches(' ').len());
            let out = format!("{}{close}{}{}{}{open}{}", &text[..before], &text[before..a], &text[a..b], &text[b..after], &text[after..]);
            (out, a + close.len(), b + close.len())
        }
        None if off || pre.is_empty() => (text.into(), a, b),
        _ => (format!("{}{pre}{}{close}{}", &text[..a], &text[a..b], &text[b..]), a + pre.len(), b + pre.len()),
    }
}

/// The parts of `a..b` (bytes) that inline formatting goes around: the words of each line, or the word the cursor is in.
fn spans(text: &str, a: usize, b: usize) -> Vec<(usize, usize)> {
    let word = |c: &char| c.is_alphanumeric();
    if a == b {
        let (before, after) = (&text[..a], &text[a..]);
        let len = |n: usize, c: char| n + c.len_utf8();
        let (l, r) = (before.chars().rev().take_while(word).fold(0, len), after.chars().take_while(word).fold(0, len));
        return vec![if l > 0 && r > 0 { (a - l, a + r) } else { (a, a) }];
    }
    let many = text[a..b].contains('\n');
    let mut out = Vec::new();
    let mut at = a;
    for l in text[a..b].split('\n') {
        let start = at + if many && (at == 0 || text[..at].ends_with('\n')) { lead(l) } else { 0 };
        let part = &text[start..at + l.len()];
        at += l.len() + 1;
        let (s, e) = (start + part.len() - part.trim_start().len(), start + part.trim_end().len());
        // Tables and code would break.
        if s < e && !(many && (part.starts_with('|') || part.starts_with("```"))) {
            let (mut s, mut e) = (s, e);
            while let Some(open) = inside(&text[s..e]) {
                (s, e) = (s + open.len(), e - close_of(open).unwrap().len());
            }
            out.push((s, e));
        }
    }
    out
}

/// Inline formatting `id` on every part of the selection (bytes). `off`: only take it away.
fn format(id: &str, text: &str, a: usize, b: usize, off: bool) -> Option<(String, usize, usize)> {
    let (pre, close, family) = inline_of(id)?;
    let mut parts = spans(text, a, b);
    let caret = (a == b).then(|| a - parts[0].0);
    if parts.is_empty() {
        return Some((text.into(), a, b));
    }
    let on = |p: &(usize, usize)| {
        let mut opens = open_at(text, p.0).into_iter().rev();
        opens.find(|o| of_family(o, close, family)).is_some_and(|o| o == pre)
    };
    // As in Word: all of it has the format, so it goes; else what lacks it gets it.
    let off = off || parts.iter().all(on);
    if !off {
        parts.retain(|p| !on(p));
    }
    let mut out = text.to_string();
    let (mut start, mut end) = (0, 0);
    for (k, &(s, e)) in parts.iter().enumerate().rev() {
        let len = out.len();
        let (t, s, e) = inline(&out, s, e, (&pre, close, family), off);
        end = if k + 1 == parts.len() { e } else { (end + t.len()) - len };
        start = s;
        out = t;
    }
    Some(match caret {
        Some(c) => (out, start + c, start + c),
        None => (out, start, end),
    })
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
    let at = spans(text, ba, bb).first().map_or(ba, |s| s.0);
    let mut out = Look::default();
    for o in open_at(text, at) {
        let value = |family: &str| o.strip_prefix(family).map(|v| v.trim_end_matches("\">").to_string());
        match o {
            "**" => out.on.push("bold"),
            "*" => out.on.push("italic"),
            "~~" => out.on.push("strike"),
            "<sub>" => out.on.push("sub"),
            "<sup>" => out.on.push("sup"),
            o if o.starts_with("<u") => out.on.push("underline"),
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
        let (s, e) = if ba == bb { spans(text, ba, bb)[0] } else { (ba, bb) };
        let new = change_case(mode, &text[s..e]);
        let (from, to) = (chars(&text[..s]), chars(&text[..s]) + chars(&new));
        let out = format!("{}{new}{}", &text[..s], &text[e..]);
        return Some(if a == b { (out, a, a) } else { (out, from, to) });
    }
    if id == "clear" && ba != bb {
        let (mut s, mut e) = (ba, bb);
        while let Some(open) = around(text, s, e) {
            (s, e) = (s - open.len(), e + close_of(open).unwrap().len());
        }
        let new = strip_format(&text[s..e], false);
        let from = chars(&text[..s]);
        return Some((format!("{}{new}{}", &text[..s], &text[e..]), from, from + chars(&new)));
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
    for p in ["- [ ] ", "- [x] ", "- [X] ", "- ", "* ", "+ "] {
        if let Some(r) = t.strip_prefix(p) {
            return r;
        }
    }
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    let r = &t[digits..];
    r.strip_prefix(". ").or(r.strip_prefix(") ")).filter(|_| digits > 0).unwrap_or(t)
}

/// Remove inline formatting marks (and with `plain`, links and headings too).
pub fn strip_format(s: &str, plain: bool) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        match rest[i..].find('>') {
            Some(j) if rest[i + 1..i + j].chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '/') => rest = &rest[i + j + 1..],
            _ => {
                out.push('<');
                rest = &rest[i + 1..];
            }
        }
    }
    out.push_str(rest);
    let mut out = out.replace("**", "").replace("~~", "").replace("==", "").replace('`', "");
    out = out.replace('*', "");
    if plain {
        out = out.replace("![[", "").replace("[[", "").replace("]]", "");
        out = out.lines().map(|l| l.trim_start_matches('#').trim_start()).collect::<Vec<_>>().join("\n");
    }
    out
}

fn list_to_table(lines: &[&str]) -> String {
    // Each top-level item is a row; its indented items are the row's other cells.
    let mut rows: Vec<Vec<String>> = Vec::new();
    for l in lines {
        if l.trim().is_empty() {
            continue;
        }
        let nested = l.starts_with('\t') || l.starts_with("  ");
        let cell = strip_list(l.trim()).to_string();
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
    for l in lines {
        let t = l.trim();
        if !t.starts_with('|') || t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
            continue;
        }
        let cells: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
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
    }
}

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
    c("app:random", "Improved Random Note: Open improved random note", "dice"),
    c("app:readable", "Toggle readable line length", "ruler"),
    c("app:theme", "Toggle light and dark mode", "sun"),
    c("app:bionic", "Toggle bionic reading", "eye-off"),
    c("app:sidebar", "Toggle left sidebar", "sidebar"),
    c("app:reveal", "Reveal active file in navigation", "crosshair"),
    c("app:home", "Home tab: Open new Home tab", "martini"),
    c("app:settings", "Open settings", "settings"),
    c("app:delete", "Delete current file", "x"),
    c("app:close", "Close current tab", "x"),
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
    c("outdent", "Editing Toolbar: Unindent list", "outdent"),
    c("indent", "Editing Toolbar: Indent list", "indent"),
    c("justify", "Editing Toolbar: Justify", "align-justify"),
    c("left", "Editing Toolbar: Align left", "align-left"),
    c("center", "Editing Toolbar: Center", "align-center"),
    c("right", "Editing Toolbar: Align right", "align-right"),
    c("ins:graph-pie", "Obsidian Graphs: Insert pie chart", "palette"),
    c("ins:graph-scale", "Obsidian Graphs: Insert scale", "palette"),
    c("ins:graph-grid", "Obsidian Graphs: Insert grid", "table"),
    c("ins:graph-venn", "Obsidian Graphs: Insert Venn diagram", "palette"),
    c("ins:graph-nested", "Obsidian Graphs: Insert nested circles", "palette"),
    c("ins:graph-radar", "Obsidian Graphs: Insert radar chart", "palette"),
    c("ins:sankey", "Sankey Flow: Insert Sankey diagram", "palette"),
    c("ins:warframe-build", "Warframe Build Grid: Insert build", "table"),
    c("ins:palette", "Color Palette: Insert palette", "palette"),
    c("ins:vid", "Insert video thumbnail", "play"),
    c("ins:callout", "Insert callout", "align-left"),
];

pub fn find(id: &str) -> Option<&'static Cmd> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// The top toolbar from the person's Editing Toolbar settings: a button, or a submenu of command ids.
pub enum Tool {
    One(&'static str),
    Menu(&'static str, &'static str, &'static [&'static str]),
}

impl Tool {
    /// What the settings file calls this button.
    pub fn id(&self) -> &'static str {
        match self {
            Tool::One(id) => id,
            Tool::Menu(icon, ..) => icon,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Tool::One(id) => find(id).unwrap().name.trim_start_matches("Editing Toolbar: "),
            Tool::Menu(_, label, _) => label,
        }
    }
}

pub const TOOLBAR: &[Tool] = &[
    Tool::One("bold"),
    Tool::One("italic"),
    Tool::One("brush"),
    Tool::One("strike"),
    Tool::One("underline"),
    Tool::One("font-color"),
    Tool::One("bg-color"),
    Tool::One("clear"),
    Tool::Menu("heading-n", "Headings", &["h1", "h2", "h3", "h4", "h5", "h6"]),
    Tool::One("attach"),
    Tool::One("table"),
    Tool::Menu("box", "Text Tools", &["plain", "full-half", "-Line Operations", "blank-insert", "blank-remove", "split", "merge", "dedupe", "-Text Processing", "number", "trim", "shrink", "nospace", "-Advanced Tools", "list-table", "table-list"]),
    Tool::Menu("text-code", "Markdown", &["sub", "sup", "code", "codeblock", "embed", "hr", "math", "mathblock"]),
    Tool::Menu("list", "Lists", &["check", "ol", "ul", "outdent", "indent"]),
    Tool::Menu("align-center", "Alignment", &["justify", "left", "center", "right"]),
    Tool::One("app:toggle-mode"),
];

/// Colors from the person's toolbar settings (cMenuFontColor, cMenuBackgroundColor).
pub const FONT_COLOR: &str = "#c0504d";
pub const BG_COLOR: &str = "#ff4d4f";

fn wrap_of(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "bold" => ("**", "**"),
        "italic" => ("*", "*"),
        "strike" => ("~~", "~~"),
        "underline" => ("<u>", "</u>"),
        "highlight" => ("==", "=="),
        "font-color" => ("<font color=\"#c0504d\">", "</font>"),
        "bg-color" => ("<span style=\"background:#ff4d4f\">", "</span>"),
        "sub" => ("<sub>", "</sub>"),
        "sup" => ("<sup>", "</sup>"),
        "code" => ("`", "`"),
        "math" => ("$", "$"),
        "codeblock" => ("```\n", "\n```"),
        "mathblock" => ("$$\n", "\n$$"),
        "embed" => ("![[", "]]"),
        "attach" => ("[[", "]]"),
        "justify" => ("<p align=\"justify\">", "</p>"),
        "left" => ("<p align=\"left\">", "</p>"),
        "center" => ("<center>", "</center>"),
        "right" => ("<p align=\"right\">", "</p>"),
        _ => return None,
    })
}

/// True for commands the Format Brush can repeat.
pub fn is_wrap(id: &str) -> bool {
    wrap_of(id).is_some()
}

fn byte(s: &str, ch: usize) -> usize {
    s.char_indices().nth(ch).map(|(b, _)| b).unwrap_or(s.len())
}

fn chars(s: &str) -> usize {
    s.chars().count()
}

/// Run edit command `id` on `text` with the selection `a..b` (characters). Returns the new text and selection.
pub fn apply(id: &str, text: &str, a: usize, b: usize) -> Option<(String, usize, usize)> {
    let (a, b) = (a.min(b), a.max(b));
    let (ba, bb) = (byte(text, a), byte(text, b));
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
        "ins:palette" => "\n```palette\n#264653, #2a9d8f, #e9c46a, #f4a261, #e76f51\n```\n",
        "ins:vid" => "\n```vid\nhttps://www.youtube.com/watch?v=\n```\n",
        "ins:callout" => "\n> [!note] Title\n> Callout text\n",
        _ => return None,
    })
}

fn toggle_prefix(lines: &[&str], mark: impl Fn(usize) -> String) -> String {
    let all_have = lines.iter().enumerate().all(|(i, l)| l.trim_start().starts_with(mark(i).trim_end()));
    lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let indent = &l[..l.len() - l.trim_start().len()];
            let bare = strip_list(l.trim_start());
            if all_have { format!("{indent}{bare}") } else { format!("{indent}{}{bare}", mark(i)) }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn strip_list(t: &str) -> &str {
    for p in ["- [ ] ", "- [x] ", "- [X] ", "- ", "* ", "+ "] {
        if let Some(r) = t.strip_prefix(p) {
            return r;
        }
    }
    match t.split_once(". ") {
        Some((n, r)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => r,
        _ => t,
    }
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
    let next = match mark.trim_end().trim_end_matches('.').parse::<u64>() {
        Ok(n) => format!("{}. ", n.saturating_add(1)),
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

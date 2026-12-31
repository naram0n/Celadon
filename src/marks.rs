//! What the marks in a line of Markdown mean. The finished text, the text being typed in and the toolbar all go by this.

use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What<'a> {
    Bold,
    Italic,
    Strike,
    Highlight,
    Under,
    Sub,
    Sup,
    /// `<kbd>` and `<code>`.
    Key,
    /// `<font …>`, `<span …>` and `<mark …>`, by what stands after the name; also tags that change nothing here.
    Look(&'a str),
    /// `[label](address)`: the label has marks of its own.
    Link(&'a str),
    // These hold no other marks:
    /// `[[note|label]]`, by the note.
    Wiki(&'a str),
    /// `![[file|size]]`
    Embed(&'a str),
    /// `![label](address)`
    Picture(&'a str),
    /// An address on its own.
    Web,
    Code,
    Math,
    Tag,
    Icon,
    /// A backslash and the character it keeps from being a mark.
    Escape,
    Break,
    Comment,
    /// A closing tag without an opening one.
    Stray,
}

/// The text it is about is between `open` and `close` (byte ranges; `close` is empty for a tag that isn't closed).
#[derive(Clone, PartialEq, Debug)]
pub struct Mark<'a> {
    pub open: Range<usize>,
    pub close: Range<usize>,
    pub what: What<'a>,
}

impl Mark<'_> {
    pub fn inner(&self) -> Range<usize> {
        self.open.end..self.close.start
    }
}

/// Every mark in `r`, which is on one line of `text`; outer ones come before those inside them.
pub fn scan(text: &str, r: Range<usize>, icons: bool) -> Vec<Mark<'_>> {
    let mut out = Vec::new();
    let atoms = atoms(text, r.clone(), icons, false);
    pairs(text, r, &atoms, icons, 0, &mut out);
    out
}

/// Links, code and the like: marks inside them don't count.
fn atoms(text: &str, r: Range<usize>, icons: bool, label: bool) -> Vec<Mark<'_>> {
    let mut out = Vec::new();
    let mut i = r.start;
    while i < r.end {
        match atom(text, i, &r, icons, label) {
            Some(m) => {
                i = m.close.end;
                out.push(m);
            }
            None => i += text[i..].chars().next().map_or(1, char::len_utf8),
        }
    }
    out
}

fn atom<'a>(text: &'a str, i: usize, r: &Range<usize>, icons: bool, label: bool) -> Option<Mark<'a>> {
    let s = &text[i..r.end];
    // `open` and `close` as lengths, `inner` what is between them.
    let mark = |open: usize, inner: usize, close: usize, what| Some(Mark { open: i..i + open, close: i + open + inner..i + open + inner + close, what });
    let before = text[r.start..i].chars().next_back();
    match s.as_bytes()[0] {
        b'\\' => s[1..].starts_with(|c: char| c.is_ascii_punctuation()).then(|| mark(1, 1, 0, What::Escape))?,
        b'`' => s[1..].find('`').filter(|&e| e > 0).and_then(|e| mark(1, e, 1, What::Code)),
        b'$' if s.starts_with("$$") => s[2..].find("$$").filter(|&e| e > 0).and_then(|e| mark(2, e, 2, What::Math)),
        b'$' => equation(&s[1..]).and_then(|e| mark(1, e, 1, What::Math)),
        b'%' if s.starts_with("%%") => s[2..].find("%%").and_then(|e| mark(2, e, 2, What::Comment)),
        b'!' if !label && s.starts_with("![[") => wiki(&s[1..]).and_then(|(open, inner, to)| mark(open + 1, inner, 2, What::Embed(to))),
        b'!' if s.starts_with("![") => link(&s[1..]).and_then(|(inner, to)| mark(2, inner, to.len() + 3, What::Picture(to))),
        b'[' if label => None,
        b'[' => match wiki(s) {
            Some((open, inner, to)) => mark(open, inner, 2, What::Wiki(to)),
            None => link(s).and_then(|(inner, to)| mark(1, inner, to.len() + 3, What::Link(to))),
        },
        b'<' => {
            if let Some(n) = s[1..].find('>').filter(|&n| !label && address(&s[1..]) == n && n > 0) {
                return mark(1, n, 1, What::Web);
            }
            let t = tag(s)?;
            match t.name {
                "br" => mark(t.len, 0, 0, What::Break),
                _ => None,
            }
        }
        b'h' if !label && !before.is_some_and(char::is_alphanumeric) => Some(address(s)).filter(|&n| n > 0).and_then(|n| mark(0, n, 0, What::Web)),
        b'#' if !label && before.is_none_or(|c| c.is_whitespace() || "*_~=>".contains(c)) => {
            let n = s[1..].find(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '/'))).unwrap_or(s.len() - 1);
            s[1..1 + n].contains(|c: char| !c.is_ascii_digit()).then(|| mark(0, 1 + n, 0, What::Tag))?
        }
        b':' if icons => {
            let e = s[1..].find(':')?;
            let name = s[1..1 + e].strip_prefix("lucide-")?;
            (!name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '-')).then(|| mark(8, name.len(), 1, What::Icon))?
        }
        _ => None,
    }
}

/// `[[note#part|label]]`: the lengths before and of the label, and the note.
fn wiki(s: &str) -> Option<(usize, usize, &str)> {
    let inner = s.strip_prefix("[[")?;
    let inner = &inner[..inner.find("]]")?];
    let skip = inner.find('|').map_or(0, |k| k + 1);
    Some((2 + skip, inner.len() - skip, inner.split(['|', '#']).next()?.trim()))
}

/// `[label](address)`: the label's length, and the address. Brackets in either come in pairs.
fn link(s: &str) -> Option<(usize, &str)> {
    let end = |s: &str, open: char, close: char| {
        let (mut depth, mut skip) = (0, 0);
        for (k, c) in s.char_indices() {
            if k < skip {
                continue;
            }
            match c {
                '\\' => skip = k + 1 + s[k + 1..].chars().next().map_or(0, char::len_utf8),
                '`' if open == '[' => skip = s[k + 1..].find('`').map_or(0, |e| k + e + 2),
                c if c == open => depth += 1,
                c if c == close => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(k);
                    }
                }
                _ => {}
            }
        }
        None
    };
    let label = end(s, '[', ']')?;
    let rest = s[label + 1..].strip_prefix('(')?;
    let to = end(&s[label + 1..], '(', ')').map(|e| e - 1).or_else(|| rest.find(')'))?;
    Some((label - 1, &rest[..to]))
}

/// Length of the web address `s` starts with (0: none), without the punctuation after it.
fn address(s: &str) -> usize {
    let Some(host) = ["https://", "http://"].iter().find(|p| s.starts_with(**p)).map(|p| p.len()) else { return 0 };
    let mut n = s.find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`')).unwrap_or(s.len());
    loop {
        let a = &s[..n];
        let more = |open: char, close: char| a.ends_with(close) && a.matches(close).count() > a.matches(open).count();
        let cut = if a.ends_with(['.', ',', ';', ':', '!', '?', '\'', '*']) || more('(', ')') || more('[', ']') {
            1
        } else if a.ends_with("==") || a.ends_with("~~") {
            2
        } else {
            return if n > host { n } else { 0 };
        };
        n -= cut;
    }
}

/// Length of the equation `s` starts with, which ends at a "$". "5$ or 6$" and the like are money.
fn equation(s: &str) -> Option<usize> {
    let e = s.match_indices('$').map(|m| m.0).find(|&e| !s[..e].ends_with('\\'))?;
    let ok = e > 0 && !s.starts_with(' ') && !s[..e].ends_with(' ') && !s[e + 1..].starts_with(|c: char| c.is_ascii_digit());
    ok.then_some(e)
}

struct Html<'a> {
    name: &'static str,
    rest: &'a str,
    closing: bool,
    len: usize,
}

/// The tag `s` starts with, if it is one that means something here. "a <b and c> d" is none.
fn tag(s: &str) -> Option<Html<'_>> {
    const KNOWN: [&str; 18] = ["u", "font", "span", "sub", "sup", "b", "strong", "i", "em", "s", "del", "strike", "mark", "center", "p", "kbd", "code", "br"];
    let e = s.strip_prefix('<')?.find('>')?;
    let body = &s[1..1 + e];
    let closing = body.starts_with('/');
    let body = body.trim_start_matches('/').trim_end_matches('/');
    let (name, rest) = body.split_once(' ').unwrap_or((body, ""));
    let name = KNOWN.into_iter().find(|k| k.eq_ignore_ascii_case(name))?;
    (rest.trim().is_empty() || rest.contains('=')).then_some(Html { name, rest, closing, len: e + 2 })
}

fn pairs<'a>(text: &'a str, r: Range<usize>, atoms: &[Mark<'a>], icons: bool, depth: usize, out: &mut Vec<Mark<'a>>) {
    let atom = |i: usize| atoms.binary_search_by_key(&i, |m| m.open.start).ok().map(|k| &atoms[k]);
    let mut i = r.start;
    while i < r.end {
        if let Some(m) = atom(i) {
            out.push(m.clone());
            if let What::Link(_) = m.what {
                let label = m.inner();
                let inside = self::atoms(text, label.clone(), icons, true);
                pairs(text, label, &inside, icons, depth + 1, out);
            }
            i = m.close.end;
            continue;
        }
        let s = &text[i..r.end];
        let c = s.chars().next().unwrap();
        let found = match c {
            // shortcut: 40 marks inside each other, the rest shows as text; raise it if someone writes such a line.
            _ if depth > 40 => None,
            '<' => match tag(s) {
                Some(t) if t.closing => Some(Mark { open: i..i + t.len, close: i + t.len..i + t.len, what: What::Stray }),
                Some(t) => {
                    let close = closing(text, i + t.len..r.end, t.name, &atom).unwrap_or(r.end..r.end);
                    let what = match t.name {
                        "u" => What::Under,
                        "sub" => What::Sub,
                        "sup" => What::Sup,
                        "b" | "strong" => What::Bold,
                        "i" | "em" => What::Italic,
                        "s" | "del" | "strike" => What::Strike,
                        "mark" if !t.rest.contains('=') => What::Highlight,
                        "kbd" | "code" => What::Key,
                        _ => What::Look(t.rest),
                    };
                    Some(Mark { open: i..i + t.len, close, what })
                }
                None => None,
            },
            '*' | '_' | '~' | '=' => emphasis(text, i..r.end, c, r.start, &atom),
            _ => None,
        };
        match found {
            Some(m) => {
                i = m.close.end;
                let inner = m.inner();
                out.push(m);
                pairs(text, inner, atoms, icons, depth + 1, out);
            }
            None => i += if matches!(c, '*' | '_' | '~' | '=') { run(s, c) } else { c.len_utf8() },
        }
    }
}

/// How many `c` (one byte) `s` starts with.
fn run(s: &str, c: char) -> usize {
    s.bytes().take_while(|b| *b == c as u8).count()
}

/// Where the closing tag of an already open `name` is.
fn closing<'a, 'b>(text: &'a str, r: Range<usize>, name: &str, atom: &impl Fn(usize) -> Option<&'b Mark<'a>>) -> Option<Range<usize>>
where
    'a: 'b,
{
    let (mut open, mut i) = (1, r.start);
    while i < r.end {
        let s = &text[i..r.end];
        if let Some(m) = atom(i) {
            i = m.close.end;
        } else if let Some(t) = tag(s) {
            if t.name == name {
                open = if t.closing { open - 1 } else { open + 1 };
            }
            if open == 0 {
                return Some(i..i + t.len);
            }
            i += t.len;
        } else {
            i += s.chars().next().unwrap().len_utf8();
        }
    }
    None
}

/// The formatting that starts with the `c`s at the start of `r`. They have text right after them, and the closing ones right
/// before; "_" also stands at the ends of words. So "2 * 3 * 4", "a == b" and snake_case_names are just text.
fn emphasis<'a, 'b>(text: &'a str, r: Range<usize>, c: char, line: usize, atom: &impl Fn(usize) -> Option<&'b Mark<'a>>) -> Option<Mark<'a>>
where
    'a: 'b,
{
    let i = r.start;
    let first = run(&text[r.clone()], c);
    let from = i + first;
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let opens = text[from..r.end].chars().next().is_some_and(|c| !c.is_whitespace()) && !(c == '_' && word(text[line..i].chars().next_back()));
    if !opens || (first < 2 && matches!(c, '~' | '=')) {
        return None;
    }
    // The runs of `c` that can close it: start and length.
    let mut ends = Vec::new();
    let mut k = from;
    while k < r.end {
        let s = &text[k..r.end];
        if let Some(m) = atom(k) {
            k = m.close.end;
        } else if let Some(t) = tag(s) {
            k += t.len;
        } else if s.starts_with(c) {
            let n = run(s, c);
            if !text[..k].ends_with(char::is_whitespace) && !(c == '_' && word(s[n..].chars().next())) {
                ends.push((k, n));
            }
            k += n;
        } else {
            k += s.chars().next().unwrap().len_utf8();
        }
    }
    let end = |size: usize| ends.iter().find(|e| if size == 2 { e.1 >= 2 } else { e.1 != 2 }).map(|e| e.0 + e.1 - size);
    // "***a** b*": the outer one is the one that closes last.
    let sizes: &[usize] = match first {
        1 => &[1],
        2 => &[2],
        _ if matches!(c, '~' | '=') => &[2],
        _ if ends.first().is_some_and(|e| e.1 == 2) => &[1, 2],
        _ => &[2, 1],
    };
    let (size, close) = sizes.iter().find_map(|&n| Some((n, end(n)?)))?;
    let what = match (c, size) {
        ('~', _) => What::Strike,
        ('=', _) => What::Highlight,
        (_, 2) => What::Bold,
        _ => What::Italic,
    };
    Some(Mark { open: i..i + size, close: close..close + size, what })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_told_from_text() {
        // Each mark as "kind(text it is about)".
        let get = |t: &str| scan(t, 0..t.len(), true).iter().map(|m| format!("{}({})", format!("{:?}", m.what).split('(').next().unwrap(), &t[m.inner()])).collect::<Vec<_>>().join(" ");
        for (t, want) in [
            ("***x***", "Bold(*x*) Italic(x)"),
            ("***a** b*", "Italic(**a** b) Bold(a)"),
            ("***a* b**", "Bold(*a* b) Italic(a)"),
            ("**a *b***", "Bold(a *b*) Italic(b)"),
            ("*a **b***", "Italic(a **b**) Bold(b)"),
            ("_i_ __b__ snake_case_word _a_b_", "Italic(i) Bold(b) Italic(a_b)"),
            ("2 * 3 * 4 == 24 == x ~~ y ~~", ""),
            ("a*b*c **x", "Italic(b)"),
            ("\\*x\\* \\$5 C:\\dir", "Escape(*) Escape(*) Escape($)"),
            ("**a `x**y` b**", "Bold(a `x**y` b) Code(x**y)"),
            ("a <b and c> d <3", ""),
            ("<u>a <u>b</u> c</u>", "Under(a <u>b</u> c) Under(b)"),
            ("<strong>a</strong><em>b</em><del>c</del><kbd>d</kbd></u>", "Bold(a) Italic(b) Strike(c) Key(d) Stray()"),
            ("<b>open **x**", "Bold(open **x**) Bold(x)"),
            ("a<br>b<br/>", "Break() Break()"),
            ("[**l**](https://e.org/X_(film)) end", "Link(**l**) Bold(l)"),
            ("[n] and [l](u) [a [b]](u) [x](y_(z) w", "Link(l) Link(a [b]) Link(x)"),
            ("[![p](q)](u)", "Link(![p](q)) Picture(p)"),
            ("**[a](x_y)** [[N#p|l]] ![[p.png|30]] ![q](r.png)", "Bold([a](x_y)) Link(a) Wiki(l) Embed(30) Picture(q)"),
            ("see https://a.b/x_y_z?v=a**b, (http://c.d/e_(f)). xhttp://no **https://g.h**", "Web(https://a.b/x_y_z?v=a**b) Web(http://c.d/e_(f)) Bold(https://g.h) Web(https://g.h)"),
            ("<https://a.b> https://", "Web(https://a.b)"),
            ("$x_1$ and 5$ or 6$ $a\\$b$ $$y$$", "Math(x_1) Math(a\\$b) Math(y)"),
            ("#tag a#b #12 #a/b %%no%% :lucide-star:", "Tag(#tag) Tag(#a/b) Comment(no) Icon(star)"),
        ] {
            assert_eq!(get(t), want, "{t}");
        }
        // Odd and endless ones end and don't crash.
        for t in ["*", "**", "****", "`", "[", "[](", "![", "<", "<>", "\\", "é*é*", "=====", "$$", "%%", "[[|]]", ":lucide-:"] {
            get(t);
        }
        for t in ["<u>", "**a ", "[", "*a", "> "] {
            get(&t.repeat(2000));
        }
    }
}

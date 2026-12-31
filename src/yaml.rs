//! The part of YAML the plugin's code blocks use: read (`parse`), changed in place while editing, and written back like the plugin does.

#[derive(Debug, Clone, PartialEq)]
pub enum Y {
    S(String),
    L(Vec<Y>),
    M(Vec<(String, Y)>),
}

impl Default for Y {
    fn default() -> Self {
        Y::M(Vec::new())
    }
}

/// A map with these text fields.
pub fn map(fields: &[(&str, &str)]) -> Y {
    Y::M(fields.iter().map(|(k, v)| (k.to_string(), Y::S(v.to_string()))).collect())
}

impl Y {
    pub fn get(&self, key: &str) -> Option<&Y> {
        match self {
            Y::M(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Y::text)
    }
    pub fn text(&self) -> Option<&str> {
        match self {
            Y::S(s) if !s.trim().is_empty() => Some(s.trim()),
            _ => None,
        }
    }
    pub fn num(&self, key: &str) -> Option<f32> {
        self.str(key).and_then(number)
    }
    pub fn list(&self, key: &str) -> Vec<Y> {
        match self.get(key) {
            Some(Y::L(l)) => l.clone(),
            Some(Y::S(s)) if !s.trim().is_empty() => vec![Y::S(s.clone())],
            _ => Vec::new(),
        }
    }
    /// Name of a list item: a plain string, or its `name` / `label`.
    pub fn name(&self) -> Option<&str> {
        self.text().or_else(|| self.str("name")).or_else(|| self.str("label"))
    }
    pub fn label(&self) -> Option<&str> {
        self.text().or_else(|| self.str("label")).or_else(|| self.str("name"))
    }

    // For editing: a missing or differently shaped value is made first.
    fn slot(&mut self, key: &str) -> &mut Y {
        if !matches!(self, Y::M(_)) {
            *self = Y::default();
        }
        let Y::M(m) = self else { unreachable!() };
        let k = m.iter().position(|(k, _)| k == key).unwrap_or_else(|| {
            m.push((key.to_string(), Y::S(String::new())));
            m.len() - 1
        });
        &mut m[k].1
    }
    pub fn set(&mut self, key: &str, v: Y) {
        *self.slot(key) = v;
    }
    /// This value as text.
    pub fn own(&mut self) -> &mut String {
        if !matches!(self, Y::S(_)) {
            *self = Y::S(String::new());
        }
        let Y::S(s) = self else { unreachable!() };
        s
    }
    pub fn field(&mut self, key: &str) -> &mut String {
        self.slot(key).own()
    }
    pub fn items(&mut self, key: &str) -> &mut Vec<Y> {
        let v = self.slot(key);
        if !matches!(v, Y::L(_)) {
            *v = Y::L(Vec::new());
        }
        let Y::L(l) = v else { unreachable!() };
        l
    }
}

pub fn number(s: &str) -> Option<f32> {
    s.trim().replace(',', ".").parse().ok().filter(|n: &f32| n.is_finite())
}

// ---------------------------------------------------------------- reading

struct Line {
    ind: usize,
    text: String,
    /// The text of a "key: |" value.
    block: Option<String>,
}

struct Reader {
    lines: Vec<Line>,
    i: usize,
    ok: bool,
    depth: usize,
}

/// Lists and maps inside each other beyond this are not read: they would use up the stack.
const DEEPEST: usize = 40;

/// The block's values, and whether all of it was understood: only then can it be written back without losing text.
pub fn parse(src: &str) -> (Y, bool) {
    let (lines, comment) = split_lines(src);
    let ind = lines.first().map(|l| l.ind).unwrap_or(0);
    let mut r = Reader { lines, i: 0, ok: true, depth: 0 };
    let y = r.block(ind);
    let ok = r.ok && !comment && r.i == r.lines.len() && matches!(y, Y::M(_));
    (y, ok)
}

/// The lines with values, and whether there were comments between them.
fn split_lines(src: &str) -> (Vec<Line>, bool) {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let raw: Vec<&str> = src.lines().collect();
    let mut out = Vec::new();
    let mut comment = false;
    let mut k = 0;
    while k < raw.len() {
        let l = raw[k];
        k += 1;
        let t = l.trim();
        if t.is_empty() || t.starts_with('#') {
            comment |= !t.is_empty();
            continue;
        }
        let ind = indent(l);
        let mut block = None;
        if let Some((_, v)) = key_value(t).filter(|(_, v)| v.starts_with(['|', '>']) && v[1..].chars().all(|c| "+-0123456789".contains(c))) {
            let from = k;
            while k < raw.len() && (raw[k].trim().is_empty() || indent(raw[k]) > ind) {
                k += 1;
            }
            let body = &raw[from..k];
            let given = v.chars().find_map(|c| c.to_digit(10)).map(|n| ind + n as usize);
            let cut = given.or_else(|| body.iter().find(|b| !b.trim().is_empty()).map(|b| indent(b))).unwrap_or(0);
            let text = body.iter().map(|b| &b[b.floor_char_boundary(indent(b).min(cut))..]).collect::<Vec<_>>().join(if v.starts_with('>') { " " } else { "\n" });
            block = Some(text.trim_end().to_string());
        }
        out.push(Line { ind, text: t.to_string(), block });
    }
    (out, comment)
}

impl Reader {
    fn at(&self, ind: usize, item: bool) -> bool {
        self.lines.get(self.i).is_some_and(|l| l.ind == ind && is_item(&l.text) == item)
    }

    fn deeper(&mut self, read: impl FnOnce(&mut Self) -> Y) -> Y {
        if self.depth == DEEPEST {
            self.ok = false;
            return Y::default();
        }
        self.depth += 1;
        let y = read(self);
        self.depth -= 1;
        y
    }

    fn block(&mut self, ind: usize) -> Y {
        if self.at(ind, true) {
            let mut out = Vec::new();
            while self.at(ind, true) {
                let rest = self.lines[self.i].text[1..].trim().to_string();
                if rest.is_empty() {
                    self.i += 1;
                    out.push(match self.lines.get(self.i).map(|l| l.ind) {
                        Some(child) if child > ind => self.deeper(|r| r.block(child)),
                        _ => Y::S(String::new()),
                    });
                } else if key_value(&rest).is_some() {
                    // "- key: v" starts a map whose keys sit two columns further in.
                    self.lines[self.i].ind = ind + 2;
                    self.lines[self.i].text = rest;
                    out.push(self.deeper(|r| r.block(ind + 2)));
                } else {
                    self.i += 1;
                    out.push(self.scalar(&rest));
                }
            }
            return Y::L(out);
        }
        let mut map = Vec::new();
        while self.at(ind, false) {
            let line = self.lines[self.i].text.clone();
            let text = self.lines[self.i].block.take();
            self.i += 1;
            let Some((k, v)) = key_value(&line) else {
                self.ok = false;
                continue;
            };
            let next = self.lines.get(self.i).map(|l| (l.ind, is_item(&l.text)));
            let val = match (text, next) {
                (Some(t), _) => Y::S(t),
                _ if !v.is_empty() => self.scalar(v),
                (_, Some((child, item))) if child > ind || (child == ind && item) => self.deeper(|r| r.block(child)),
                _ => Y::S(String::new()),
            };
            map.push((k.to_string(), val));
        }
        Y::M(map)
    }

    fn scalar(&mut self, v: &str) -> Y {
        let v = v.trim();
        let inside = |a, b| v.strip_prefix(a).and_then(|r: &str| r.strip_suffix(b));
        if let Some(inner) = inside('[', ']') {
            return Y::L(split_flow(inner).into_iter().map(|s| self.deeper(|r| r.scalar(s))).collect());
        }
        if let Some(inner) = inside('{', '}') {
            let mut m = Vec::new();
            for kv in split_flow(inner) {
                // A quoted key ends at its closing quote.
                let from = kv.strip_prefix('"').and_then(|r| r.find('"')).map(|q| q + 2).unwrap_or(0);
                match kv[from..].find(':') {
                    Some(c) => m.push((unquote(&kv[..from + c]), self.deeper(|r| r.scalar(&kv[from + c + 1..])))),
                    None => self.ok = false,
                }
            }
            return Y::M(m);
        }
        // A list or map that goes on in the next line, a comment, a link to another value: not read here.
        let plain = !v.starts_with(['"', '\'']);
        if v.starts_with(['[', '{', '&', '*', '!']) || (plain && v.contains(" #")) {
            self.ok = false;
        }
        Y::S(unquote(v))
    }
}

fn is_item(t: &str) -> bool {
    t == "-" || t.starts_with("- ")
}

fn key_value(line: &str) -> Option<(&str, &str)> {
    if line.starts_with(['"', '[', '{']) {
        return None;
    }
    // Keys in these blocks are single words; "Amber: +50%" in a list stays text.
    let (k, v) = match line.strip_suffix(':') {
        Some(k) if !k.contains(": ") => (k, ""),
        _ => line.split_once(": ")?,
    };
    (!k.trim().contains(' ')).then_some((k.trim(), v.trim()))
}

/// Split at the commas that are not inside quotes or brackets.
fn split_flow(s: &str) -> Vec<&str> {
    let (mut out, mut from, mut depth, mut quote, mut skip) = (Vec::new(), 0, 0i32, None, false);
    for (i, c) in s.char_indices() {
        if std::mem::take(&mut skip) {
            continue;
        }
        match (quote, c) {
            (Some('"'), '\\') => skip = true,
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            // An apostrophe inside a word is not a quote.
            (None, '"' | '\'') if s[from..i].trim_start_matches(['[', '{', ' ']).is_empty() || s[..i].ends_with([' ', '[', '{', ':', ',']) => quote = Some(c),
            (None, '[' | '{') => depth += 1,
            (None, ']' | '}') => depth -= 1,
            (None, ',') if depth == 0 => {
                out.push(s[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(s[from..].trim());
    out.retain(|x| !x.is_empty());
    out
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
        return serde_json::from_str(v).unwrap_or_else(|_| v[1..v.len() - 1].replace("\\\"", "\""));
    }
    if v.len() >= 2 && v.starts_with('\'') && v.ends_with('\'') {
        return v[1..v.len() - 1].replace("''", "'");
    }
    v.to_string()
}

// ---------------------------------------------------------------- writing (the plugin's `q`, `kv` and `notesOut`)

pub fn quoted(s: &str) -> String {
    Y::S(s.to_string()).text().map(|s| serde_json::Value::from(s).to_string()).unwrap_or_else(|| "\"\"".into())
}

/// Text as a YAML value: bare when that is safe.
pub fn q(s: &str) -> String {
    let s = s.trim();
    let safe = s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || " .'&()-/+".contains(c));
    let word = ["true", "false", "null", "yes", "no", "on", "off", "y", "n"].iter().any(|w| s.eq_ignore_ascii_case(w));
    if s.is_empty() || (safe && !word) { s.to_string() } else { quoted(s) }
}

pub fn kv(out: &mut Vec<String>, lead: &str, key: &str, v: &str) {
    out.push(format!("{lead}{key}: {v}").trim_end().to_string());
}

pub fn notes(out: &mut Vec<String>, y: &Y) {
    let Some(Y::S(n)) = y.get("notes") else { return };
    let n = n.trim_end();
    if n.is_empty() {
        return;
    }
    let spaced = n.lines().find(|l| !l.trim().is_empty()).is_some_and(|l| l.starts_with([' ', '\t']));
    out.push(if spaced { "notes: |2-" } else { "notes: |-" }.into());
    out.extend(n.lines().map(|l| if l.trim().is_empty() { String::new() } else { format!("  {l}") }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odd_text_is_no_crash() {
        // A non-breaking space is two bytes long, more than the line before is indented.
        let (y, _) = parse("notes: |\n x\n\u{a0}y");
        assert_eq!(y.str("notes"), Some("x\n\u{a0}y"));
        let deep = "[".repeat(20000) + &"]".repeat(20000);
        let steps: String = (0..3000).map(|k| format!("{}-\n", " ".repeat(k))).collect();
        assert!(!parse(&format!("a: {deep}")).1 && !parse(&format!("a:\n{steps}")).1);
        assert!(parse("a:\n  - b: [1, [2, 3]]\n    c: {d: 4}").1);
    }
}

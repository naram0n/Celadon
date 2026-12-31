//! Equations: MathML (what the handwriting recogniser answers) to LaTeX, and LaTeX drawn as mathematics.

use crate::typeface;
use eframe::egui::{self, Color32, FontId, Galley, Pos2, Stroke, Vec2};
use std::sync::Arc;

/// LaTeX names and their characters. The first name of a character is the one that gets written.
const NAMES: &str = "alpha α beta β gamma γ delta δ epsilon ϵ varepsilon ε zeta ζ eta η theta θ vartheta ϑ iota ι kappa κ lambda λ mu μ nu ν xi ξ pi π varpi ϖ rho ρ varrho ϱ sigma σ varsigma ς tau τ upsilon υ phi ϕ varphi φ chi χ psi ψ omega ω \
Gamma Γ Delta Δ Delta ∆ Theta Θ Lambda Λ Xi Ξ Pi Π Sigma Σ Upsilon Υ Phi Φ Psi Ψ Omega Ω Omega Ω mu µ \
pm ± mp ∓ times × div ÷ cdot ⋅ cdot · ast ∗ star ⋆ circ ∘ bullet ∙ oplus ⊕ ominus ⊖ otimes ⊗ odot ⊙ cup ∪ cap ∩ setminus ∖ wedge ∧ land ∧ vee ∨ lor ∨ \
leq ≤ le ≤ leqslant ⩽ geq ≥ ge ≥ geqslant ⩾ neq ≠ ne ≠ approx ≈ equiv ≡ sim ∼ simeq ≃ cong ≅ propto ∝ ll ≪ gg ≫ in ∈ notin ∉ ni ∋ subset ⊂ supset ⊃ subseteq ⊆ supseteq ⊇ nsubseteq ⊈ mid ∣ parallel ∥ perp ⊥ vdash ⊢ models ⊨ \
to → rightarrow → leftarrow ← gets ← leftrightarrow ↔ Rightarrow ⇒ implies ⟹ Leftarrow ⇐ Leftrightarrow ⇔ iff ⟺ mapsto ↦ uparrow ↑ downarrow ↓ rightleftharpoons ⇌ longrightarrow ⟶ \
sum ∑ prod ∏ coprod ∐ int ∫ iint ∬ iiint ∭ oint ∮ bigcup ⋃ bigcap ⋂ bigoplus ⨁ bigotimes ⨂ \
infty ∞ partial ∂ nabla ∇ forall ∀ exists ∃ nexists ∄ neg ¬ lnot ¬ emptyset ∅ varnothing ∅ angle ∠ triangle △ square □ prime ′ dots … ldots … cdots ⋯ vdots ⋮ ddots ⋱ therefore ∴ because ∵ \
hbar ℏ ell ℓ Re ℜ Im ℑ aleph ℵ degree ° dagger † checkmark ✓ langle ⟨ rangle ⟩ lfloor ⌊ rfloor ⌋ lceil ⌈ rceil ⌉ lbrace { rbrace } vert | Vert ‖ backslash \\ euro € pounds £ lvert | rvert | lVert ‖ rVert ‖ prec ≺ succ ≻ Longrightarrow ⟹ Longleftrightarrow ⟺ longleftarrow ⟵ hookrightarrow ↪ nearrow ↗ searrow ↘";

const FUNCTIONS: [&str; 30] = ["sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "coth", "log", "ln", "lg", "exp", "lim", "max", "min", "sup", "inf", "det", "dim", "ker", "gcd", "arg", "deg", "hom", "Pr"];
/// Functions whose subscript goes underneath.
const UNDER: [&str; 7] = ["lim", "max", "min", "sup", "inf", "det", "gcd"];
const BIG: &str = "∑∏∐∫∬∭∮⋃⋂⨁⨂";
const INTEGRALS: &str = "∫∬∭∮";
/// Accent commands, the character drawn for each (empty: a line or arrow), and the ones MathML puts above or below.
const ACCENTS: [(&str, &str); 12] = [("hat", "^"), ("widehat", "^"), ("tilde", "~"), ("widetilde", "~"), ("dot", "˙"), ("ddot", "¨"), ("bar", ""), ("overline", ""), ("underline", ""), ("vec", ""), ("overrightarrow", ""), ("check", "ˇ")];

fn names() -> impl Iterator<Item = (&'static str, char)> {
    let mut words = NAMES.split_whitespace();
    std::iter::from_fn(move || Some((words.next()?, words.next()?.chars().next()?)))
}

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Ord,
    /// Big operators and functions like sin.
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    /// Fractions, matrices and tall brackets.
    Inner,
}

fn class(c: char) -> Class {
    match c {
        '+' | '-' | '−' | '±' | '∓' | '×' | '÷' | '⋅' | '·' | '∗' | '*' | '⋆' | '∘' | '∙' | '⊕' | '⊖' | '⊗' | '⊙' | '∪' | '∩' | '∖' | '∧' | '∨' => Class::Bin,
        '=' | '<' | '>' | ':' | '∈'..='∍' | '∝' | '∣' | '∥' | '∼'..='⊋' | '⊢' | '⊥' | '⊨' | '←'..='⇿' | '⟵'..='⟿' | '⩽' | '⩾' => Class::Rel,
        '(' | '[' | '{' | '⟨' | '⌊' | '⌈' => Class::Open,
        ')' | ']' | '}' | '⟩' | '⌋' | '⌉' => Class::Close,
        ',' | ';' => Class::Punct,
        c if BIG.contains(c) => Class::Op,
        _ => Class::Ord,
    }
}

// ---------------------------------------------------------------- MathML to LaTeX

#[derive(Debug, Default)]
struct El {
    tag: String,
    attrs: String,
    text: String,
    kids: Vec<El>,
}

impl El {
    fn attr(&self, name: &str) -> Option<String> {
        let rest = self.attrs.split(&format!("{name}=")).nth(1)?;
        let q = rest.chars().next()?;
        Some(unescape(rest[1..].split(q).next()?))
    }

    /// The single thing inside nested rows.
    fn core(&self) -> &El {
        if matches!(self.tag.as_str(), "mrow" | "mstyle") && self.kids.len() == 1 { self.kids[0].core() } else { self }
    }
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut parts = s.split('&');
    out.push_str(parts.next().unwrap_or(""));
    for p in parts {
        let Some((e, rest)) = p.split_once(';') else {
            out.push('&');
            out.push_str(p);
            continue;
        };
        let code = match e.strip_prefix("#x") {
            Some(h) => u32::from_str_radix(h, 16).ok(),
            None => e.strip_prefix('#').and_then(|d| d.parse().ok()),
        };
        match e {
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "amp" => out.push('&'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => out.extend(code.and_then(char::from_u32)),
        }
        out.push_str(rest);
    }
    out
}

/// Just enough XML for the recogniser's MathML.
fn parse_xml(s: &str) -> El {
    let mut stack = vec![El::default()];
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        stack.last_mut().unwrap().text += unescape(&rest[..i]).trim();
        let Some(e) = rest[i..].find('>') else { break };
        let tag = &rest[i + 1..i + e];
        rest = &rest[i + e + 1..];
        if tag.starts_with(['?', '!']) {
            continue;
        }
        if !tag.starts_with('/') {
            let (name, attrs) = tag.trim_end_matches('/').split_once(char::is_whitespace).unwrap_or((tag.trim_end_matches('/'), ""));
            stack.push(El { tag: name.rsplit(':').next().unwrap().into(), attrs: attrs.into(), ..Default::default() });
        }
        if tag.starts_with('/') || tag.ends_with('/') {
            if stack.len() > 1 {
                let el = stack.pop().unwrap();
                stack.last_mut().unwrap().kids.push(el);
            }
        }
    }
    while stack.len() > 1 {
        let el = stack.pop().unwrap();
        stack.last_mut().unwrap().kids.push(el);
    }
    stack.pop().unwrap()
}

/// The recogniser's MathML as LaTeX, the way a person would write it.
pub fn from_mathml(xml: &str) -> String {
    let root = parse_xml(xml);
    row(&root.kids)
}

fn char_latex(c: char) -> String {
    match c {
        '−' => "-".into(),
        // Invisible times, function application and the like.
        '\u{2061}'..='\u{2064}' | '\u{200b}' => String::new(),
        '\u{a0}' | '\u{2009}' => " ".into(),
        '{' | '}' | '%' | '#' | '&' | '$' | '_' => format!("\\{c}"),
        '|' => "|".into(),
        '\\' => "\\backslash".into(),
        _ => names().find(|n| n.1 == c).map_or(c.to_string(), |n| format!("\\{}", n.0)),
    }
}

/// Add `s`, with a space where a command would otherwise run into the next letter.
fn push(out: &mut String, s: &str) {
    let word = out.rfind('\\').is_some_and(|i| i + 1 < out.len() && out[i + 1..].chars().all(|c| c.is_ascii_alphabetic()));
    if word && s.starts_with(|c: char| c.is_ascii_alphabetic()) {
        out.push(' ');
    }
    out.push_str(s);
}

/// `x` for one character, else `{…}`.
fn arg(s: &str) -> String {
    if s.chars().count() == 1 { s.into() } else { format!("{{{s}}}") }
}

fn tall(s: &str) -> bool {
    ["\\frac", "\\sum", "\\prod", "\\int", "\\begin", "\\left", "\\lim_"].iter().any(|t| s.contains(t))
}

fn row(kids: &[El]) -> String {
    let mut out = String::new();
    let mut before = Class::Open;
    let mut integral = false;
    let mut k = 0;
    while k < kids.len() {
        // "s", "i", "n" next to each other are sin.
        let letters: String = kids[k..].iter().map_while(|e| (e.tag == "mi" && e.text.len() == 1).then_some(e.text.as_str())).collect();
        let word = FUNCTIONS.iter().filter(|f| f.len() > 1 && letters.starts_with(**f)).max_by_key(|f| f.len());
        if let Some(f) = word {
            push(&mut out, &format!("\\{f} "));
            before = Class::Op;
            k += f.len();
            continue;
        }
        let e = &kids[k];
        k += 1;
        let s = latex(e);
        if s.is_empty() {
            continue;
        }
        let core = e.core();
        let single = core.text.chars().next().filter(|_| core.kids.is_empty() && core.text.chars().count() == 1);
        let cls = match single {
            Some(c) => class(c),
            None if s.starts_with('\\') && FUNCTIONS.iter().any(|f| s[1..].starts_with(f)) => Class::Op,
            None => Class::Ord,
        };
        match cls {
            // A sign, not an operation.
            Class::Bin if !matches!(before, Class::Ord | Class::Close) => push(&mut out, &s),
            Class::Bin | Class::Rel => {
                out.truncate(out.trim_end().len());
                out += &format!("{}{s} ", if out.is_empty() { "" } else { " " });
            }
            Class::Punct => out += &format!("{s} "),
            _ => {
                // The "dx" of an integral stands a little apart.
                let next = kids.get(k).is_some_and(|n| n.tag == "mi" && n.text.chars().count() == 1);
                if integral && before != Class::Op && core.tag == "mi" && ((core.text == "d" && next) || (core.text.len() == 2 && core.text.starts_with('d'))) {
                    out.truncate(out.trim_end().len());
                    out += " \\, ";
                }
                if before == Class::Op && s.starts_with(['(', '[']) {
                    out.truncate(out.trim_end().len());
                }
                push(&mut out, &s);
            }
        }
        if s.starts_with("\\int") || s.starts_with("\\iint") || s.starts_with("\\iiint") || s.starts_with("\\oint") {
            integral = true;
            out.push(' ');
            before = Class::Op;
        } else {
            before = if s.starts_with("\\sum") || s.starts_with("\\prod") { Class::Op } else { cls };
            if before == Class::Op && !out.ends_with(' ') {
                out.push(' ');
            }
        }
    }
    out.trim_end().to_string()
}

fn latex(e: &El) -> String {
    let kid = |n: usize| e.kids.get(n).map(latex).unwrap_or_default();
    match e.tag.as_str() {
        "mi" | "mn" | "mo" | "mtext" | "ms" => {
            let t = e.text.as_str();
            if FUNCTIONS.contains(&t) {
                format!("\\{t}")
            } else if e.tag == "mtext" && t.chars().count() > 1 {
                format!("\\text{{{t}}}")
            } else if e.tag == "mi" && t.chars().count() > 1 && t.chars().all(|c| c.is_ascii_alphabetic()) && !(t.len() == 2 && t.starts_with('d')) {
                format!("\\mathrm{{{t}}}")
            } else {
                t.chars().fold(String::new(), |mut out, c| {
                    push(&mut out, &char_latex(c));
                    out
                })
            }
        }
        "mspace" => String::new(),
        "mfrac" => format!("\\frac{{{}}}{{{}}}", kid(0), kid(1)),
        "msqrt" => format!("\\sqrt{{{}}}", row(&e.kids)),
        "mroot" => format!("\\sqrt[{}]{{{}}}", kid(1), kid(0)),
        "msup" | "msub" | "msubsup" | "munder" | "mover" | "munderover" => {
            let base = kid(0);
            let over = matches!(e.tag.as_str(), "munder" | "mover" | "munderover");
            let op = e.kids.first().is_some_and(|b| b.core().text.chars().next().is_some_and(|c| BIG.contains(c))) || UNDER.iter().any(|u| base == format!("\\{u}"));
            if over && !op {
                let mark = e.kids.get(1).map(|m| m.core().text.as_str()).unwrap_or("");
                let accent = match (e.tag.as_str(), mark) {
                    ("mover", "^" | "\u{302}" | "ˆ") => "hat",
                    ("mover", "~" | "˜" | "\u{303}") => "tilde",
                    ("mover", "→" | "\u{20d7}" | "⇀") => "vec",
                    ("mover", "˙" | "." | "\u{307}") => "dot",
                    ("mover", "¨" | "\u{308}") => "ddot",
                    ("mover", "¯" | "‾" | "\u{304}" | "_" | "-") if base.chars().count() == 1 => "bar",
                    ("mover", "¯" | "‾" | "\u{304}" | "_" | "-") => "overline",
                    ("munder", "_" | "\u{332}" | "¯") => "underline",
                    _ => "",
                };
                if !accent.is_empty() {
                    return format!("\\{accent}{{{base}}}");
                }
                return match e.tag.as_str() {
                    "munder" => format!("\\underset{{{}}}{{{base}}}", kid(1)),
                    "mover" => format!("\\overset{{{}}}{{{base}}}", kid(1)),
                    _ => format!("\\overset{{{}}}{{\\underset{{{}}}{{{base}}}}}", kid(2), kid(1)),
                };
            }
            // Something longer than one symbol keeps its marks together, except a bracket or function.
            let one = e.kids.first().is_none_or(|b| !matches!(b.core().tag.as_str(), "mrow" | "mstyle" | "mfrac" | "msup" | "msub" | "msubsup"));
            let mut out = if one { base } else { format!("{{{base}}}") };
            let (sub, sup) = match e.tag.as_str() {
                "msup" | "mover" => (None, Some(kid(1))),
                "msub" | "munder" => (Some(kid(1)), None),
                _ => (Some(kid(1)), Some(kid(2))),
            };
            if let Some(s) = sub.filter(|s| !s.is_empty()) {
                out += &format!("_{}", arg(&s));
            }
            if let Some(s) = sup.filter(|s| !s.is_empty()) {
                if !s.is_empty() && s.replace("\\prime", "").trim().is_empty() {
                    out += &"'".repeat(s.matches("\\prime").count());
                } else {
                    out += &format!("^{}", arg(&s));
                }
            }
            out
        }
        "mfenced" => {
            let open = e.attr("open").unwrap_or("(".into());
            let close = e.attr("close").unwrap_or(")".into());
            if let [t] = &e.kids[..] {
                if t.core().tag == "mtable" {
                    let env = match (open.as_str(), close.as_str()) {
                        ("(", ")") => "pmatrix",
                        ("[", "]") => "bmatrix",
                        ("|", "|") => "vmatrix",
                        ("{", "") => "cases",
                        _ => "",
                    };
                    if !env.is_empty() {
                        return table(t.core(), env);
                    }
                }
            }
            let inner = e.kids.iter().map(latex).collect::<Vec<_>>().join(", ");
            let side = |s: &str| s.chars().next().map_or(".".into(), char_latex);
            if tall(&inner) || open.is_empty() || close.is_empty() {
                let space = if open.is_empty() || side(&open).len() > 1 { " " } else { "" };
                format!("\\left{}{space}{inner}\\right{}", side(&open), side(&close))
            } else {
                let mut out = side(&open);
                push(&mut out, &inner);
                out + &side(&close)
            }
        }
        "mtable" => table(e, "matrix"),
        _ => row(&e.kids),
    }
}

fn table(e: &El, env: &str) -> String {
    let rows: Vec<String> = e.kids.iter().map(|r| r.kids.iter().map(latex).collect::<Vec<_>>().join(" & ")).collect();
    format!("\\begin{{{env}}} {} \\end{{{env}}}", rows.join(" \\\\ "))
}

// ---------------------------------------------------------------- LaTeX to a tree

#[derive(Debug, Clone, PartialEq)]
enum N {
    Row(Vec<N>),
    /// Variables and symbols; `bool`: upright.
    Sym(String, bool),
    Text(String),
    Func(String),
    Frac(Box<N>, Box<N>, bool),
    Sqrt(Option<Box<N>>, Box<N>),
    /// Base, below, above; `bool`: always over and under the base.
    Script(Box<N>, Option<Box<N>>, Option<Box<N>>, bool),
    Fence(char, Box<N>, char),
    Table(Vec<Vec<N>>, Side),
    Accent(&'static str, Box<N>),
    Space(f32),
    Bold(Box<N>),
    Color(Color32, Box<N>),
    /// A bracket of a given size: half its height in ems.
    Big(char, f32),
    /// A brace over (`true`) or under something.
    Brace(bool, Box<N>),
}

/// Where the cells of a table's columns are.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Left,
    Middle,
    /// Right and left in turn, so the signs between them stand below each other.
    Signs,
}

/// The same with upright letters.
fn upright(n: N) -> N {
    match n {
        N::Sym(s, _) => N::Sym(s, true),
        N::Row(v) => N::Row(v.into_iter().map(upright).collect()),
        N::Script(b, x, y, l) => N::Script(upright(*b).into(), x, y, l),
        n => n,
    }
}

/// A length such as "1em" in ems.
fn ems(s: &str) -> Option<f32> {
    let n = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let unit = match s[n.len()..].trim() {
        "em" => 1.0,
        "ex" => 0.43,
        "mu" => 1.0 / 18.0,
        "pt" => 0.1,
        "mm" => 0.28,
        "cm" => 2.8,
        _ => return None,
    };
    n.trim().parse::<f32>().ok().filter(|n| n.is_finite()).map(|n| (n * unit).clamp(-5.0, 50.0))
}

struct Parser<'a> {
    s: &'a str,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn eat(&mut self, t: &str) -> bool {
        let hit = self.s.starts_with(t);
        if hit {
            self.s = &self.s[t.len()..];
        }
        hit
    }

    fn next(&mut self) -> Option<char> {
        let c = self.s.chars().next()?;
        self.s = &self.s[c.len_utf8()..];
        Some(c)
    }

    /// The word of the command at the start, without its backslash.
    fn command(&self) -> Option<&'a str> {
        let r = self.s.strip_prefix('\\')?;
        let n = r.bytes().take_while(u8::is_ascii_alphabetic).count();
        Some(if n > 0 { &r[..n] } else { &r[..r.chars().next().map_or(0, char::len_utf8)] })
    }

    /// Everything up to a `}`, `&`, `\\`, `\right` or `\end`, or `]` when `square`. The end mark stays.
    fn row(&mut self, square: bool) -> N {
        self.depth += 1;
        let mut out: Vec<N> = Vec::new();
        loop {
            self.s = self.s.trim_start();
            if self.s.is_empty() || self.s.starts_with(['}', '&']) || (square && self.s.starts_with(']')) || matches!(self.command(), Some("right" | "end" | "\\")) {
                break;
            }
            // shortcut: 60 levels deep, the rest shows as text; raise it if someone writes such an equation.
            if self.depth > 60 {
                out.push(N::Text(std::mem::take(&mut self.s).into()));
                break;
            }
            if self.s.starts_with(['^', '_', '\'']) {
                let base = out.pop().unwrap_or(N::Row(Vec::new()));
                let (base, mut sub, mut sup, limits) = match base {
                    N::Script(b, None, s, l) if self.s.starts_with('_') => (b, None, s, l),
                    N::Script(b, s, None, l) if !self.s.starts_with('_') => (b, s, None, l),
                    b => (Box::new(b), None, None, false),
                };
                match self.next() {
                    Some('_') => sub = Some(Box::new(self.arg())),
                    Some('^') => sup = Some(Box::new(self.arg())),
                    _ => {
                        let mut n = 1;
                        while self.eat("'") {
                            n += 1;
                        }
                        sup = Some(Box::new(N::Sym("′".repeat(n), true)));
                    }
                }
                out.push(N::Script(base, sub, sup, limits));
            } else {
                out.extend(self.atom());
            }
        }
        self.depth -= 1;
        if out.len() == 1 { out.pop().unwrap() } else { N::Row(out) }
    }

    fn arg(&mut self) -> N {
        self.s = self.s.trim_start();
        self.depth += 1;
        let n = if self.depth > 60 { None } else { self.atom() };
        self.depth -= 1;
        n.unwrap_or(N::Row(Vec::new()))
    }

    /// What `\frac` takes: "12" are two things.
    fn part(&mut self) -> Box<N> {
        self.s = self.s.trim_start();
        let digit = self.s.starts_with(|c: char| c.is_ascii_digit());
        if digit { N::Sym(self.next().unwrap().into(), true) } else { self.arg() }.into()
    }

    /// The letters of `{…}`, or the next one, changed by `to`.
    fn letters(&mut self, to: impl Fn(char) -> char) -> N {
        self.s = self.s.trim_start();
        let s: String = if self.s.starts_with('{') { self.raw().into() } else { self.next().into_iter().collect() };
        N::Sym(s.chars().map(to).collect(), true)
    }

    /// Cells between "&" and "\\".
    fn rows(&mut self) -> Vec<Vec<N>> {
        let mut rows = vec![Vec::new()];
        loop {
            let cell = self.row(false);
            rows.last_mut().unwrap().push(cell);
            if self.eat("&") {
            } else if self.eat("\\\\") {
                // "\\[4pt]": more space, which isn't given here.
                if let Some((_, rest)) = self.s.strip_prefix('[').and_then(|r| r.split_once(']')).filter(|(n, _)| ems(n).is_some()) {
                    self.s = rest;
                }
                rows.push(Vec::new());
            } else if self.eat("}") {
                // A stray bracket.
            } else {
                break;
            }
        }
        rows.retain(|r| r.iter().any(|c| *c != N::Row(Vec::new())));
        rows
    }

    /// The raw text of `{…}`.
    fn raw(&mut self) -> &'a str {
        self.s = self.s.trim_start();
        let Some(r) = self.s.strip_prefix('{') else { return "" };
        let mut depth = 1;
        for (i, c) in r.char_indices() {
            depth += (c == '{') as i32 - (c == '}') as i32;
            if depth == 0 {
                self.s = &r[i + 1..];
                return &r[..i];
            }
        }
        self.s = "";
        r
    }

    fn delimiter(&mut self) -> char {
        self.s = self.s.trim_start();
        match self.command() {
            Some(name) => {
                self.s = &self.s[1 + name.len()..];
                match name {
                    "|" => '‖',
                    _ => names().find(|n| n.0 == name).map_or(name.chars().next().unwrap_or('.'), |n| n.1),
                }
            }
            None => self.next().unwrap_or('.'),
        }
    }

    fn atom(&mut self) -> Option<N> {
        let Some(name) = self.command() else {
            let digits = self.s.bytes().take_while(|b| b.is_ascii_digit() || *b == b'.').count();
            if digits > 0 {
                let (n, rest) = self.s.split_at(digits);
                self.s = rest;
                return Some(N::Sym(n.into(), true));
            }
            let c = self.next()?;
            return match c {
                '{' => {
                    let r = self.row(false);
                    self.eat("}");
                    Some(r)
                }
                '~' => Some(N::Space(0.3)),
                '-' => Some(N::Sym("−".into(), true)),
                '*' => Some(N::Sym("∗".into(), true)),
                c => Some(N::Sym(c.into(), !c.is_alphabetic())),
            };
        };
        self.s = &self.s[1 + name.len()..];
        Some(match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" => N::Frac(self.part(), self.part(), true),
            "binom" => N::Fence('(', N::Frac(self.part(), self.part(), false).into(), ')'),
            "sqrt" => {
                self.s = self.s.trim_start();
                let index = self.eat("[").then(|| {
                    let r = self.row(true);
                    self.eat("]");
                    Box::new(r)
                });
                N::Sqrt(index, self.arg().into())
            }
            "left" => {
                let open = self.delimiter();
                let body = self.row(false);
                let close = if self.eat("\\right") { self.delimiter() } else { '.' };
                N::Fence(open, body.into(), close)
            }
            "begin" => {
                let env = self.raw().trim_end_matches('*');
                if env == "array" {
                    self.raw();
                }
                let rows = self.rows();
                if self.eat("\\end") {
                    self.raw();
                }
                let side = match env {
                    "cases" | "dcases" => Side::Left,
                    "aligned" | "align" | "split" | "eqnarray" => Side::Signs,
                    _ => Side::Middle,
                };
                let t = N::Table(rows, side);
                match env {
                    "pmatrix" => N::Fence('(', t.into(), ')'),
                    "bmatrix" => N::Fence('[', t.into(), ']'),
                    "vmatrix" => N::Fence('|', t.into(), '|'),
                    "Bmatrix" => N::Fence('{', t.into(), '}'),
                    "Vmatrix" => N::Fence('‖', t.into(), '‖'),
                    "cases" | "dcases" => N::Fence('{', t.into(), '.'),
                    _ => t,
                }
            }
            "text" | "textrm" | "textit" | "mbox" => N::Text(self.raw().into()),
            "textbf" => N::Bold(N::Text(self.raw().into()).into()),
            "operatorname" => N::Func(self.raw().trim().into()),
            // "\mathrm{kg}" is one word, "\mathrm{m^2}" has more in it.
            "mathrm" => {
                let r = self.raw();
                if r.chars().all(|c| c.is_alphanumeric() || c == ' ') { N::Sym(r.trim().into(), true) } else { upright(Parser { s: r, depth: self.depth + 1 }.row(false)) }
            }
            "color" => {
                let c = crate::graphs::color(self.raw());
                let rest = self.row(false);
                c.map_or(rest.clone(), |c| N::Color(c, rest.into()))
            }
            "textcolor" => {
                let c = crate::graphs::color(self.raw());
                let n = self.arg();
                c.map_or(n.clone(), |c| N::Color(c, n.into()))
            }
            "pmod" => N::Row(vec![N::Space(0.8), N::Sym("(".into(), true), N::Sym("mod".into(), true), N::Space(0.33), self.arg(), N::Sym(")".into(), true)]),
            // (Not in NAMES: what is copied out of a drawing has "<".)
            "lt" => N::Sym("<".into(), true),
            "gt" => N::Sym(">".into(), true),
            "colon" => N::Sym(":".into(), true),
            "bmod" | "mod" => N::Row(vec![N::Space(0.22), N::Sym("mod".into(), true), N::Space(0.22)]),
            "tag" => N::Row(vec![N::Space(2.0), N::Text(format!("({})", self.raw()))]),
            "substack" => N::Table(Parser { s: self.raw(), depth: self.depth + 1 }.rows(), Side::Middle),
            "overbrace" | "underbrace" => N::Script(N::Brace(name == "overbrace", self.arg().into()).into(), None, None, true),
            "hspace" => {
                self.eat("*");
                N::Space(ems(self.raw()).unwrap_or(0.0))
            }
            "mathbb" => self.letters(|c| match c {
                    'C' => 'ℂ',
                    'H' => 'ℍ',
                    'N' => 'ℕ',
                    'P' => 'ℙ',
                    'Q' => 'ℚ',
                    'R' => 'ℝ',
                    'Z' => 'ℤ',
                    'A'..='Z' => char::from_u32(0x1d538 + c as u32 - 'A' as u32).unwrap_or(c),
                    c => c,
            }),
            "mathcal" | "mathscr" => self.letters(|c| match c {
                'B' => 'ℬ',
                'E' => 'ℰ',
                'F' => 'ℱ',
                'H' => 'ℋ',
                'I' => 'ℐ',
                'L' => 'ℒ',
                'M' => 'ℳ',
                'R' => 'ℛ',
                'A'..='Z' => char::from_u32(0x1d49c + c as u32 - 'A' as u32).unwrap_or(c),
                c => c,
            }),
            "mathfrak" => self.letters(|c| match c {
                'C' => 'ℭ',
                'H' => 'ℌ',
                'I' => 'ℑ',
                'R' => 'ℜ',
                'Z' => 'ℨ',
                'A'..='Z' => char::from_u32(0x1d504 + c as u32 - 'A' as u32).unwrap_or(c),
                'a'..='z' => char::from_u32(0x1d51e + c as u32 - 'a' as u32).unwrap_or(c),
                c => c,
            }),
            "mathbf" => N::Bold(upright(self.arg()).into()),
            "boldsymbol" | "bm" => N::Bold(self.arg().into()),
            "mathit" | "mathsf" => self.arg(),
            "overset" | "stackrel" => {
                let over = self.arg();
                N::Script(self.arg().into(), None, Some(over.into()), true)
            }
            "underset" => {
                let under = self.arg();
                N::Script(self.arg().into(), Some(under.into()), None, true)
            }
            "not" => {
                let n = self.arg();
                match n {
                    N::Sym(s, up) => N::Sym(s + "\u{338}", up),
                    n => n,
                }
            }
            "," | "thinspace" => N::Space(0.17),
            ":" | ">" => N::Space(0.22),
            ";" => N::Space(0.28),
            " " => N::Space(0.3),
            "!" => N::Space(-0.17),
            "quad" => N::Space(1.0),
            "qquad" => N::Space(2.0),
            "{" | "}" | "%" | "#" | "&" | "$" | "_" => N::Sym(name.into(), true),
            "|" => N::Sym("‖".into(), true),
            "big" | "bigl" | "bigr" | "bigm" => N::Big(self.delimiter(), 0.65),
            "Big" | "Bigl" | "Bigr" | "Bigm" | "middle" => N::Big(self.delimiter(), 0.9),
            "bigg" | "biggl" | "biggr" | "biggm" => N::Big(self.delimiter(), 1.2),
            "Bigg" | "Biggl" | "Biggr" | "Biggm" => N::Big(self.delimiter(), 1.5),
            "limits" | "nolimits" | "displaystyle" | "textstyle" | "nonumber" | "notag" | "hline" => return None,
            _ if FUNCTIONS.contains(&name) => N::Func(name.into()),
            _ => match (ACCENTS.iter().find(|a| a.0 == name), names().find(|n| n.0 == name)) {
                (Some(a), _) => N::Accent(a.0, self.arg().into()),
                (_, Some((_, c))) => N::Sym(c.into(), !('α'..='ϖ').contains(&c)),
                // Shown as it is, so a typing mistake can be seen.
                _ => N::Text(format!("\\{name}")),
            },
        })
    }
}

fn parse(s: &str) -> N {
    let mut p = Parser { s, depth: 0 };
    let mut out = Vec::new();
    while !p.s.is_empty() {
        let before = p.s.len();
        out.push(p.row(false));
        if p.s.len() == before || !p.s.is_empty() {
            // A stray end mark.
            match p.command() {
                Some(c) => p.s = &p.s[1 + c.len()..],
                None => _ = p.next(),
            }
        }
    }
    if out.len() == 1 { out.pop().unwrap() } else { N::Row(out) }
}

// ---------------------------------------------------------------- layout

enum Item {
    Text(Vec2, Arc<Galley>),
    Line(Vec<Vec2>, f32),
}

/// Something laid out: offsets are from the left end of its baseline, y down.
#[derive(Default)]
struct Part {
    w: f32,
    up: f32,
    down: f32,
    items: Vec<Item>,
}

impl Part {
    fn put(&mut self, other: Part, at: Vec2) {
        self.up = self.up.max(other.up - at.y);
        self.down = self.down.max(other.down + at.y);
        self.items.extend(other.items.into_iter().map(|i| match i {
            Item::Text(p, g) => Item::Text(p + at, g),
            Item::Line(pts, w) => Item::Line(pts.into_iter().map(|p| p + at).collect(), w),
        }));
    }
}

#[derive(Clone, Copy)]
struct Layout<'a> {
    ui: &'a egui::Ui,
    color: Color32,
    body: f32,
    bold: bool,
}

/// A left "{": from the outside (0) to the inside (1), and from top to bottom.
const BRACE: [(f32, f32); 13] = [(1.0, -1.0), (0.7, -0.97), (0.52, -0.88), (0.5, -0.75), (0.5, -0.2), (0.4, -0.07), (0.1, 0.0), (0.4, 0.07), (0.5, 0.2), (0.5, 0.75), (0.52, 0.88), (0.7, 0.97), (1.0, 1.0)];

/// How far the middle of a fraction's line is above the baseline, in ems.
const AXIS: f32 = 0.26;

impl Layout<'_> {
    fn glyphs(&self, s: &str, upright: bool, size: f32) -> Part {
        let family = if upright && !self.bold { typeface::exact("Cambria Math", false, false) } else { typeface::exact("Cambria", self.bold, !upright) };
        let g = self.ui.painter().layout_no_wrap(s.into(), FontId::new(size, family), self.color);
        let Some(row) = g.rows.first() else { return Part::default() };
        let base = row.pos.y + row.glyphs.first().map_or(0.0, |g| g.pos.y);
        let ink = g.mesh_bounds;
        let (up, down) = if ink.is_finite() && ink.is_positive() { (base - ink.top(), ink.bottom() - base) } else { (0.0, 0.0) };
        Part { w: g.size().x, up, down, items: vec![Item::Text(Vec2::new(0.0, -base), g)] }
    }

    fn line(&self, size: f32) -> f32 {
        (size * 0.055).max(1.0)
    }

    fn is_big(n: &N) -> bool {
        matches!(n, N::Sym(s, _) if s.chars().next().is_some_and(|c| BIG.contains(c)))
    }

    fn class(n: &N) -> Class {
        match n {
            N::Sym(s, _) => s.chars().next().map_or(Class::Ord, class),
            N::Func(_) => Class::Op,
            N::Script(b, ..) | N::Bold(b) | N::Color(_, b) => Self::class(b),
            N::Big(c, _) => class(*c),
            N::Frac(..) | N::Fence(..) | N::Table(..) => Class::Inner,
            _ => Class::Ord,
        }
    }

    fn lay(&self, n: &N, size: f32, display: bool) -> Part {
        let small = (size * 0.72).max(self.body * 0.5);
        let axis = size * AXIS;
        match n {
            N::Row(v) => {
                let mut out = Part::default();
                let mut before: Option<Class> = None;
                for (k, n) in v.iter().enumerate() {
                    let mut c = Self::class(n);
                    if c == Class::Bin && (before.is_none_or(|b| !matches!(b, Class::Ord | Class::Close | Class::Inner)) || k + 1 == v.len()) {
                        c = Class::Ord;
                    }
                    let gap = match (before, c) {
                        (None, _) => 0.0,
                        (Some(Class::Rel), Class::Rel) => 0.0,
                        // Tight in small print.
                        _ if size < self.body * 0.9 => 0.0,
                        (Some(Class::Rel), _) | (_, Class::Rel) => 0.28,
                        (Some(Class::Bin), _) | (_, Class::Bin) => 0.22,
                        (Some(Class::Punct), _) => 0.17,
                        (Some(Class::Op), Class::Ord | Class::Op) | (Some(Class::Ord | Class::Close), Class::Op) => 0.17,
                        (Some(Class::Inner), c) if c != Class::Close => 0.17,
                        (Some(b), Class::Inner) if b != Class::Open => 0.17,
                        _ => 0.0,
                    };
                    let part = self.lay(n, size, display);
                    out.w += gap * size;
                    let (x, w) = (out.w, part.w);
                    out.put(part, Vec2::new(x, 0.0));
                    out.w += w;
                    if !matches!(n, N::Space(_)) {
                        before = Some(c);
                    }
                }
                out
            }
            N::Sym(..) if Self::is_big(n) => {
                let N::Sym(s, _) = n else { unreachable!() };
                let tall = if INTEGRALS.contains(s.as_str()) { 1.7 } else { 1.45 };
                let g = self.glyphs(s, true, size * if display { tall } else { 1.15 });
                // Centred on the axis.
                let dy = (g.up - g.down) / 2.0 - axis;
                let mut out = Part { w: g.w, up: f32::MIN, down: f32::MIN, ..Default::default() };
                out.put(g, Vec2::new(0.0, dy));
                out
            }
            N::Sym(s, upright) => self.glyphs(s, *upright, size),
            N::Text(s) | N::Func(s) => self.glyphs(s, true, size),
            N::Space(em) => Part { w: em * size, ..Default::default() },
            N::Bold(n) => Layout { bold: true, ..*self }.lay(n, size, display),
            N::Color(color, n) => Layout { color: *color, ..*self }.lay(n, size, display),
            N::Big(c, half) => self.delimiter(*c, half * size, size),
            N::Brace(over, body) => {
                let mut out = self.lay(body, size, display);
                let (w, deep) = (out.w, size * 0.25);
                let edge = if *over { -out.up - size * 0.1 } else { out.down + size * 0.1 };
                let line = BRACE.iter().map(|&(x, y)| Vec2::new((y + 1.0) / 2.0 * w, edge + (1.0 - x) * deep * if *over { -1.0 } else { 1.0 })).collect();
                out.items.push(Item::Line(line, self.line(size)));
                if *over { out.up += size * 0.1 + deep } else { out.down += size * 0.1 + deep }
                out
            }
            N::Frac(a, b, ruled) => {
                let inner = if display { size } else { small };
                let (a, b) = (self.lay(a, inner, false), self.lay(b, inner, false));
                let (gap, t) = (size * 0.16, self.line(size));
                let w = a.w.max(b.w) + size * 0.24;
                let mut out = Part { w, ..Default::default() };
                let (ya, yb) = (-axis - gap - a.down, -axis + gap + t + b.up);
                let (xa, xb) = ((w - a.w) / 2.0, (w - b.w) / 2.0);
                out.put(a, Vec2::new(xa, ya));
                out.put(b, Vec2::new(xb, yb));
                if *ruled {
                    out.items.push(Item::Line(vec![Vec2::new(size * 0.05, -axis), Vec2::new(w - size * 0.05, -axis)], t));
                }
                out
            }
            N::Sqrt(index, body) => {
                let body = self.lay(body, size, false);
                let (up, down) = (body.up.max(size * 0.7) + size * 0.16, body.down.max(size * 0.05) + size * 0.04);
                let h = up + down;
                let mut x = 0.0;
                let mut out = Part::default();
                if let Some(i) = index {
                    let i = self.lay(i, size * 0.6, false);
                    x = (i.w - size * 0.2).max(0.0);
                    let y = down - h * 0.5 - i.down - size * 0.08;
                    out.put(i, Vec2::new(0.0, y));
                }
                let slope = size * 0.22 + h * 0.08;
                let v = |dx: f32, y: f32| Vec2::new(x + dx, y);
                let start = x + size * 0.28 + slope;
                out.items.push(Item::Line(vec![v(size * 0.04, down - h * 0.38), v(size * 0.12, down - h * 0.44), v(size * 0.28, down), v(size * 0.28 + slope, -up), Vec2::new(start + body.w + size * 0.12, -up)], self.line(size)));
                out.w = start + body.w + size * 0.14;
                out.put(body, Vec2::new(start + size * 0.04, 0.0));
                out.up = out.up.max(up + 1.0);
                out.down = out.down.max(down + 1.0);
                out
            }
            N::Script(base, sub, sup, always) => {
                let under = Self::is_big(base) && !matches!(&**base, N::Sym(s, _) if INTEGRALS.contains(s.as_str())) || matches!(&**base, N::Func(f) if UNDER.contains(&f.as_str()));
                let b = self.lay(base, size, display);
                let sub = sub.as_ref().map(|s| self.lay(s, small, false));
                let sup = sup.as_ref().map(|s| self.lay(s, small, false));
                let (bw, bup, bdown) = (b.w, b.up, b.down);
                let mut out = Part::default();
                if *always || (display && under) {
                    let w = [Some(bw), sub.as_ref().map(|s| s.w), sup.as_ref().map(|s| s.w)].into_iter().flatten().fold(0.0, f32::max);
                    let gap = size * 0.14;
                    out.put(b, Vec2::new((w - bw) / 2.0, 0.0));
                    if let Some(s) = sup {
                        let at = Vec2::new((w - s.w) / 2.0, -bup - gap - s.down);
                        out.put(s, at);
                    }
                    if let Some(s) = sub {
                        let at = Vec2::new((w - s.w) / 2.0, bdown + gap + s.up);
                        out.put(s, at);
                    }
                    out.w = w;
                    return out;
                }
                out.put(b, Vec2::ZERO);
                let big = bup + bdown > size * 1.1;
                let mut raise = (size * 0.4).max(if big { bup - small * 0.42 } else { 0.0 });
                let mut drop = (size * 0.2).max(if big { bdown + small * 0.12 } else { 0.0 });
                if let (Some(a), Some(b)) = (&sup, &sub) {
                    let clash = size * 0.1 - ((raise - a.down) - (b.up - drop));
                    if clash > 0.0 {
                        raise += clash / 2.0;
                        drop += clash / 2.0;
                    }
                }
                let lean = if matches!(&**base, N::Sym(_, false)) { size * 0.06 } else { size * 0.02 };
                out.w = bw;
                if let Some(s) = sup {
                    out.w = out.w.max(bw + lean + s.w);
                    out.put(s, Vec2::new(bw + lean, -raise));
                }
                if let Some(s) = sub {
                    out.w = out.w.max(bw + s.w);
                    out.put(s, Vec2::new(bw, drop));
                }
                out.w += size * 0.05;
                out
            }
            N::Fence(open, body, close) => {
                let body = self.lay(body, size, display);
                let half = (body.up - axis).max(body.down + axis).max(size * 0.45) + size * 0.06;
                let mut out = Part::default();
                let left = self.delimiter(*open, half, size);
                let right = self.delimiter(*close, half, size);
                let (x, bw) = (left.w, body.w);
                out.put(left, Vec2::ZERO);
                out.put(body, Vec2::new(x, 0.0));
                out.w = x + bw + right.w;
                out.put(right, Vec2::new(x + bw, 0.0));
                out
            }
            N::Table(rows, side) => {
                let cells: Vec<Vec<Part>> = rows.iter().map(|r| r.iter().map(|c| self.lay(c, size, false)).collect()).collect();
                let cols = cells.iter().map(Vec::len).max().unwrap_or(0);
                let widths: Vec<f32> = (0..cols).map(|c| cells.iter().filter_map(|r| r.get(c)).map(|p| p.w).fold(0.0, f32::max)).collect();
                let heights: Vec<(f32, f32)> = cells.iter().map(|r| r.iter().fold((size * 0.6, size * 0.2), |h, p| (h.0.max(p.up), h.1.max(p.down)))).collect();
                let gy = size * 0.35;
                // Lined up at a sign: "a" and "= b" belong together.
                let gap = |c: usize| if c + 1 >= cols { 0.0 } else { size * if *side != Side::Signs { 0.8 } else if c % 2 == 0 { 0.28 } else { 1.5 } };
                let total = heights.iter().map(|h| h.0 + h.1 + gy).sum::<f32>() - gy;
                let mut out = Part { w: widths.iter().sum::<f32>() + (0..cols).map(gap).sum::<f32>(), ..Default::default() };
                let mut y = -axis - total / 2.0;
                for (r, h) in cells.into_iter().zip(heights) {
                    let mut x = 0.0;
                    for (c, p) in r.into_iter().enumerate() {
                        let share = match side {
                            Side::Middle => 0.5,
                            Side::Signs if c % 2 == 0 => 1.0,
                            _ => 0.0,
                        };
                        let dx = (widths[c] - p.w) * share;
                        out.put(p, Vec2::new(x + dx, y + h.0));
                        x += widths[c] + gap(c);
                    }
                    y += h.0 + h.1 + gy;
                }
                out
            }
            N::Accent(name, body) => {
                let b = self.lay(body, size, display);
                let (w, up, down, t) = (b.w, b.up, b.down, self.line(size));
                let mut out = Part { w, ..Default::default() };
                out.put(b, Vec2::ZERO);
                let mark = ACCENTS.iter().find(|a| a.0 == *name).map_or("", |a| a.1);
                let y = if *name == "underline" { down + size * 0.1 } else { -up - size * 0.12 };
                if mark.is_empty() {
                    out.items.push(Item::Line(vec![Vec2::new(size * 0.12, y), Vec2::new(w, y)], t));
                    if matches!(*name, "vec" | "overrightarrow") {
                        let tip = Vec2::new(w, y);
                        out.items.push(Item::Line(vec![tip + Vec2::new(-0.14, -0.1) * size, tip, tip + Vec2::new(-0.14, 0.1) * size], t));
                    }
                    out.up = out.up.max(up + size * 0.24);
                    out.down = out.down.max(y + t);
                } else {
                    let m = self.glyphs(mark, true, size * 0.8);
                    let at = Vec2::new((w - m.w) / 2.0 + size * 0.04, -up - size * 0.06 - m.down);
                    out.put(m, at);
                }
                out
            }
        }
    }

    /// A bracket reaching `half` above and below the axis.
    fn delimiter(&self, c: char, half: f32, size: f32) -> Part {
        if c == '.' {
            return Part { w: size * 0.08, ..Default::default() };
        }
        let mid = -size * AXIS;
        // A normal one is large enough, or there is no drawing for it.
        if half < size * 0.62 || !"()[]{}|‖⌊⌋⌈⌉⟨⟩".contains(c) {
            return self.glyphs(&c.to_string(), true, size);
        }
        let (w, t) = (size * 0.16 + half * 0.12, self.line(size) * 1.2);
        // Drawn as a left one; `x` 0 is the outside.
        let curve = |pts: &[(f32, f32)]| -> Vec<Vec2> { pts.iter().map(|&(x, y)| Vec2::new(x * w, mid + y * half)).collect() };
        let mut lines = match c {
            '(' | ')' => vec![curve(&(0..=12).map(|k| k as f32 / 6.0 - 1.0).map(|y| (y * y, y)).collect::<Vec<_>>())],
            '[' | ']' => vec![curve(&[(0.9, -1.0), (0.2, -1.0), (0.2, 1.0), (0.9, 1.0)])],
            '⌊' | '⌋' => vec![curve(&[(0.2, -1.0), (0.2, 1.0), (0.9, 1.0)])],
            '⌈' | '⌉' => vec![curve(&[(0.9, -1.0), (0.2, -1.0), (0.2, 1.0)])],
            '⟨' | '⟩' => vec![curve(&[(0.9, -1.0), (0.1, 0.0), (0.9, 1.0)])],
            '|' => vec![curve(&[(0.5, -1.0), (0.5, 1.0)])],
            '‖' => vec![curve(&[(0.25, -1.0), (0.25, 1.0)]), curve(&[(0.75, -1.0), (0.75, 1.0)])],
            _ => vec![curve(&BRACE)],
        };
        if ")]}⌋⌉⟩".contains(c) {
            lines.iter_mut().flatten().for_each(|p| p.x = w - p.x);
        }
        let pad = size * 0.06;
        lines.iter_mut().flatten().for_each(|p| p.x += pad);
        Part { w: w + 2.0 * pad, up: half - mid, down: half + mid, items: lines.into_iter().map(|l| Item::Line(l, t)).collect() }
    }
}

/// How far the middle of a line of text is above its baseline, and how far `part` reaches from there.
fn middle(ui: &egui::Ui, part: &Part, size: f32) -> (f32, f32) {
    let line = ui.painter().layout_no_wrap("x".into(), FontId::proportional(size), Color32::WHITE);
    let middle = line.rows.first().and_then(|r| r.glyphs.first().map(|g| r.pos.y + g.pos.y)).unwrap_or(size) - line.size().y / 2.0;
    (middle, (part.up - middle).max(part.down + middle).max(size * 0.6))
}

/// The height of an equation within a line of text.
pub fn height(ui: &egui::Ui, latex: &str, size: f32) -> f32 {
    let part = Layout { ui, color: Color32::WHITE, body: size, bold: false }.lay(&parse(latex), size, false);
    middle(ui, &part, size).1 * 2.0
}

/// Draw LaTeX. `display`: on a line of its own, with room for limits above and below. Too wide a one gets smaller.
pub fn show(ui: &mut egui::Ui, latex: &str, size: f32, display: bool, color: Color32) -> egui::Response {
    let tree = parse(latex);
    let mut part = Layout { ui, color, body: size, bold: false }.lay(&tree, size, display);
    let room = ui.max_rect().width() - 4.0;
    if part.w > room && room > 40.0 {
        let size = (size * room / part.w).max(6.0);
        part = Layout { ui, color, body: size, bold: false }.lay(&tree, size, display);
    }
    let (middle, half) = middle(ui, &part, size);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(part.w + size * 0.12, half * 2.0), egui::Sense::hover());
    let origin: Pos2 = rect.left_center() + Vec2::new(size * 0.06, middle);
    for i in part.items {
        match i {
            Item::Text(at, g) => ui.painter().galley(origin + at, g, color),
            Item::Line(pts, w) => _ = ui.painter().add(egui::Shape::line(pts.into_iter().map(|p| origin + p).collect(), Stroke::new(w, color))),
        }
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, latex));
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mathml_becomes_clean_latex() {
        let m = |s: &str| from_mathml(&format!("<m:math xmlns:m=\"x\">{}</m:math>", s.replace("</", "\u{1}").replace('<', "<m:").replace('\u{1}', "</m:")));
        assert_eq!(m("<msup><mrow><mi>x</mi></mrow><mrow><mn>2</mn></mrow></msup><mo>+</mo><mfrac><mrow><mn>1</mn></mrow><mrow><mn>2</mn></mrow></mfrac>"), "x^2 + \\frac{1}{2}");
        assert_eq!(m("<mi>x</mi><mo>=</mo><mo>−</mo><mi>b</mi><mo>&#177;</mo><msqrt><mi>a</mi><mi>c</mi></msqrt>"), "x = -b \\pm \\sqrt{ac}");
        assert_eq!(m("<msubsup><mo>∫</mo><mn>0</mn><mn>10</mn></msubsup><msup><mi>x</mi><mn>2</mn></msup><mi>d</mi><mi>x</mi>"), "\\int_0^{10} x^2 \\, dx");
        assert_eq!(m("<munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><mi>i</mi>"), "\\sum_{i = 1}^n i");
        assert_eq!(m("<mi>s</mi><mi>i</mi><mi>n</mi><mi>θ</mi>"), "\\sin \\theta");
        assert_eq!(m("<mi>log</mi><mfenced><mi>x</mi></mfenced><mo>+</mo><mi>cos</mi><mi>x</mi>"), "\\log(x) + \\cos x");
        assert_eq!(m("<mi>α</mi><mi>x</mi>"), "\\alpha x");
        assert_eq!(m("<mfenced><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow></mfenced>"), "(a + b)");
        assert_eq!(m("<mfenced open=\"[\" close=\"]\"><mfrac><mi>a</mi><mi>b</mi></mfrac></mfenced>"), "\\left[\\frac{a}{b}\\right]");
        assert_eq!(m("<mfenced open=\"[\" close=\"]\"><mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>0</mn></mtd></mtr><mtr><mtd><mn>0</mn></mtd><mtd><mn>1</mn></mtd></mtr></mtable></mfenced>"), "\\begin{bmatrix} 1 & 0 \\\\ 0 & 1 \\end{bmatrix}");
        assert_eq!(m("<mover><mi>v</mi><mo>→</mo></mover><mo>&lt;</mo><msup><mi>f</mi><mo>′</mo></msup>"), "\\vec{v} < f'");
    }

    #[test]
    fn any_text_can_be_read_as_latex() {
        assert_eq!(parse("x^2"), N::Script(N::Sym("x".into(), false).into(), None, Some(N::Sym("2".into(), true).into()), false));
        let digit = |s: &str| N::Sym(s.into(), true);
        assert_eq!(parse("\\frac12"), N::Frac(digit("1").into(), digit("2").into(), true));
        assert_eq!(parse("\\mathbf{v}\\mathbb R"), N::Row(vec![N::Bold(digit("v").into()), digit("ℝ")]));
        assert_eq!(parse("\\color{red}x"), N::Color(crate::graphs::color("red").unwrap(), N::Sym("x".into(), false).into()));
        assert_eq!(parse("\\begin{Bmatrix} a \\\\[4pt] b \\end{Bmatrix}"), N::Fence('{', N::Table(vec![vec![N::Sym("a".into(), false)], vec![N::Sym("b".into(), false)]], Side::Middle).into(), '}'));
        // None of these shows as its own name.
        for s in ["\\bigg(x\\bigg)", "\\pmod{n}", "\\lVert x\\rVert", "\\overbrace{ab}^{n}", "\\underbrace{ab}_{n}", "\\substack{a\\\\b}", "\\hspace{1em}", "\\mathcal{L}\\mathfrak g", "\\textcolor{blue}{x}", "a \\bmod b", "\\mathrm{m^2}", "x\\tag{1}"] {
            assert!(!format!("{:?}", parse(s)).contains("Text(\"\\\\"), "{s}");
        }
        // Half-typed and broken ones end and don't crash.
        for s in ["\\", "}", "{", "\\frac{", "\\left(", "\\right)", "^", "_^", "\\begin{pmatrix} 1 & 2 \\\\ 3", "&&", "\\end{x}", "\\sqrt[", "é\\é", "x'''", "\\begin{a}}}", "\\not"] {
            parse(s);
        }
        parse(&"{".repeat(5000));
        parse(&"\\frac".repeat(5000));
        parse(&"x^".repeat(5000));
    }
}

//! The vault: a folder of Markdown notes on disk, plus link and tag parsing.

use std::fs;
use std::path::{Path, PathBuf};

pub struct Note {
    /// Path relative to the vault, without ".md", using "/" (e.g. "Projects/Ideas").
    pub name: String,
    pub path: PathBuf,
    pub text: String,
}

impl Note {
    /// Last path part: what [[links]] usually refer to.
    pub fn title(&self) -> &str {
        self.name.rsplit('/').next().unwrap_or(&self.name)
    }
}

pub struct Vault {
    pub root: PathBuf,
    pub notes: Vec<Note>,
}

impl Vault {
    pub fn open(root: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(&root)?;
        let mut notes = Vec::new();
        collect(&root, &root, &mut notes);
        notes.sort_by_key(|n| n.name.to_lowercase());
        Ok(Self { root, notes })
    }

    /// Find a note by link target: full relative name or bare title, case-insensitive.
    pub fn find(&self, target: &str) -> Option<usize> {
        let t = target.trim().to_lowercase();
        self.notes
            .iter()
            .position(|n| n.name.to_lowercase() == t)
            .or_else(|| self.notes.iter().position(|n| n.title().to_lowercase() == t))
    }

    /// Create a note (and its folders) and return its index. Existing notes are never overwritten.
    pub fn create(&mut self, name: &str, text: &str) -> std::io::Result<usize> {
        let name = clean_name(name);
        if let Some(i) = self.find(&name) {
            return Ok(i);
        }
        let path = self.root.join(format!("{name}.md"));
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        if !path.exists() {
            fs::write(&path, text)?;
        }
        self.notes.push(Note { name: name.clone(), path, text: text.to_string() });
        self.notes.sort_by_key(|n| n.name.to_lowercase());
        Ok(self.find(&name).unwrap())
    }

    pub fn save(&self, i: usize) -> std::io::Result<()> {
        fs::write(&self.notes[i].path, &self.notes[i].text)
    }

    pub fn rename(&mut self, i: usize, new_name: &str) -> std::io::Result<usize> {
        let new_name = clean_name(new_name);
        let path = self.root.join(format!("{new_name}.md"));
        if path.exists() {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "a note with that name already exists"));
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::rename(&self.notes[i].path, &path)?;
        self.notes[i].path = path;
        self.notes[i].name = new_name.clone();
        self.notes.sort_by_key(|n| n.name.to_lowercase());
        Ok(self.find(&new_name).unwrap())
    }

    /// Moves the file to a ".trash" folder inside the vault instead of deleting it.
    pub fn trash(&mut self, i: usize) -> std::io::Result<()> {
        let trash = self.root.join(".trash");
        fs::create_dir_all(&trash)?;
        let file = self.notes[i].path.file_name().unwrap().to_owned();
        let mut dest = trash.join(&file);
        let mut n = 1;
        while dest.exists() {
            dest = trash.join(format!("{} {n}.md", self.notes[i].title()));
            n += 1;
        }
        fs::rename(&self.notes[i].path, dest)?;
        self.notes.remove(i);
        Ok(())
    }

    /// Indexes of notes whose text links to note `i`.
    pub fn backlinks(&self, i: usize) -> Vec<usize> {
        (0..self.notes.len())
            .filter(|&j| j != i && links(&self.notes[j].text).iter().any(|l| self.find(l) == Some(i)))
            .collect()
    }

    /// All resolved links as (from, to) pairs, for the graph.
    pub fn edges(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (i, n) in self.notes.iter().enumerate() {
            for l in links(&n.text) {
                if let Some(j) = self.find(&l) {
                    if j != i && !out.contains(&(i, j)) {
                        out.push((i, j));
                    }
                }
            }
        }
        out
    }

    pub fn unused_name(&self, base: &str) -> String {
        let mut name = base.to_string();
        let mut n = 1;
        while self.find(&name).is_some() || self.root.join(format!("{name}.md")).exists() {
            name = format!("{base} {n}");
            n += 1;
        }
        name
    }
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<Note>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        let hidden = p.file_name().and_then(|f| f.to_str()).is_some_and(|f| f.starts_with('.'));
        if hidden {
            continue;
        }
        if p.is_dir() {
            collect(root, &p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("md")) {
            let rel = p.strip_prefix(root).unwrap().with_extension("");
            let name = rel.to_string_lossy().replace('\\', "/");
            let text = fs::read_to_string(&p).unwrap_or_default();
            out.push(Note { name, path: p, text });
        }
    }
}

/// Strip characters Windows won't allow in file names; keep "/" for folders.
pub fn clean_name(name: &str) -> String {
    let s: String = name.chars().filter(|c| !matches!(c, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
    let s = s.trim().trim_matches('/').to_string();
    if s.is_empty() { "Untitled".into() } else { s }
}

/// Targets of [[wiki-links]] in `text`: "[[Note#Heading|alias]]" gives "Note".
pub fn links(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(a) = rest.find("[[") {
        let after = &rest[a + 2..];
        let Some(b) = after.find("]]") else { break };
        let inner = &after[..b];
        let target = inner.split('|').next().unwrap().split('#').next().unwrap().trim();
        if !target.is_empty() && !inner.contains('\n') {
            out.push(target.to_string());
        }
        rest = &after[b + 2..];
    }
    out
}

/// "#tags" in `text` (letters, digits, -, _, /), not headings and not pure numbers.
pub fn tags(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')') {
        if let Some(t) = word.strip_prefix('#') {
            let t: String = t.chars().take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '/')).collect();
            if !t.is_empty() && !t.chars().all(|c| c.is_ascii_digit()) && !out.contains(&t) {
                out.push(t);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_links() {
        assert_eq!(links("see [[A]] and [[B#h|alias]] [[ ]] [[x\ny]] [[C]]"), vec!["A", "B", "C"]);
        assert_eq!(links("[[open"), Vec::<String>::new());
    }

    #[test]
    fn parses_tags() {
        assert_eq!(tags("# Heading\n#idea text #idea #a/b, #123"), vec!["idea", "a/b"]);
    }

    #[test]
    fn vault_round_trip() {
        let dir = std::env::temp_dir().join(format!("vault-notes-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut v = Vault::open(dir.clone()).unwrap();
        let a = v.create("A", "links to [[B]]").unwrap();
        let b = v.create("Sub/B", "back to [[a]]").unwrap();
        assert_eq!(v.find("b"), Some(b));
        assert_eq!(v.backlinks(b), vec![v.find("A").unwrap()]);
        assert_eq!(v.edges().len(), 2);
        let a = v.rename(v.find("A").unwrap(), "Renamed").unwrap_or(a);
        v.trash(a).unwrap();
        assert_eq!(Vault::open(dir.clone()).unwrap().notes.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}

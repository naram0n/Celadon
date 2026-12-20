//! Lists plugins (for the original app) bundled next to this program and installed in the open vault.

use std::path::{Path, PathBuf};

pub struct Plugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    /// "Bundled" (shipped with this build) or "In vault".
    pub source: &'static str,
}

/// Bundled plugins live in `plugins/` next to the program (or the project folder when run from `cargo run`).
fn bundled_dir() -> Option<PathBuf> {
    let beside_exe = std::env::current_exe().ok()?.parent()?.join("plugins");
    if beside_exe.is_dir() {
        return Some(beside_exe);
    }
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins");
    dev.is_dir().then_some(dev)
}

pub fn installed(vault: &Path) -> Vec<Plugin> {
    let mut out: Vec<Plugin> = Vec::new();
    let sources = [(bundled_dir(), "Bundled"), (Some(vault.join(".obsidian").join("plugins")), "In vault")];
    for (dir, source) in sources {
        let Some(Ok(entries)) = dir.map(std::fs::read_dir) else { continue };
        for e in entries.flatten() {
            let Ok(text) = std::fs::read_to_string(e.path().join("manifest.json")) else { continue };
            let id = json_str(&text, "id").unwrap_or_else(|| e.file_name().to_string_lossy().to_string());
            if out.iter().any(|p| p.id == id) {
                continue;
            }
            out.push(Plugin {
                name: json_str(&text, "name").unwrap_or_else(|| id.clone()),
                version: json_str(&text, "version").unwrap_or_default(),
                author: json_str(&text, "author").unwrap_or_default(),
                description: json_str(&text, "description").unwrap_or_default(),
                id,
                source,
            });
        }
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// The string value of a top-level `"key": "value"` in a small JSON file.
// shortcut: no nested objects or unicode escapes; plugin manifests are flat. Use serde_json if that changes.
fn json_str(text: &str, key: &str) -> Option<String> {
    let at = text.find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = text[at..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push(' '),
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_manifest_fields() {
        let m = r#"{ "id": "x-y", "name": "My \"Plugin\"", "version":"1.2.0", "isDesktopOnly": false }"#;
        assert_eq!(json_str(m, "id").as_deref(), Some("x-y"));
        assert_eq!(json_str(m, "name").as_deref(), Some("My \"Plugin\""));
        assert_eq!(json_str(m, "version").as_deref(), Some("1.2.0"));
        assert_eq!(json_str(m, "author"), None);
        assert_eq!(json_str(m, "isDesktopOnly"), None);
    }
}

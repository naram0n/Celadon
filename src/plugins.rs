//! The community plugins: which ones this app has its own version of, and the settings it reads from a vault made
//! with the original app (read only).

use eframe::egui::Color32;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct Plugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
}

/// Plugins this app has its own working version of, and what that version does here. All are on until switched off.
pub const NATIVE: &[(&str, &str)] = &[
    ("mobile-explorer", "The drill-down file explorer in the left sidebar, with search built in."),
    ("editing-toolbar", "The toolbar above notes: formatting, headings, text tools, lists and alignment."),
    ("obsidian-graphs", "Pie, scale, grid, Venn, nested circle and radar graphs, Sankey diagrams and Warframe builds in code blocks."),
    ("cmdr", "Commander: ribbon buttons (readable line length) and the editor right-click menu."),
    ("theme-toggle", "Ribbon button that switches light and dark mode."),
    ("home-tab", "New tabs open a Home tab with a search box."),
    ("improved-random-note", "Ribbon button that opens a random note."),
    ("custom-note-width", "Note width slider in the status bar, kept per note."),
    ("bionic-reading", "Bolds the start of each word in reading view."),
    ("cursor-goaway", "Hides the mouse pointer while you type."),
    ("url-into-selection", "Pasting a web link over selected text makes a Markdown link."),
    ("reveal-active-file-button", "Crosshair button in the Files tab that shows where the open note lives."),
    ("open-tab-settings", "No duplicate tabs; new tabs open next to the current one."),
    ("toggle-readable-line-length", "Command to switch readable line length."),
    ("color-palette", "palette code blocks show color swatches (click to copy)."),
    ("obsidian-thumbnails", "vid code blocks show a video card that opens the link."),
    ("obsidian-icon-shortcodes", ":lucide-star: style shortcodes draw icons in reading view."),
    ("custom-sidebar-icons", "Colored folder and note icons in the Files tab, read from the vault's settings."),
    ("obsidian-hider", "Hides parts of the window: see the Hider tab."),
];

pub fn native(id: &str) -> Option<&'static str> {
    NATIVE.iter().find(|n| n.0 == id).map(|n| n.1)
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

/// Every plugin we know of: bundled manifests, ones in the vault, and Hider (not bundled).
pub fn installed(vault: &Path) -> Vec<Plugin> {
    let hider = Plugin { id: "obsidian-hider".into(), name: "Hider".into(), version: String::new(), author: String::new(), description: String::new() };
    let mut out = vec![hider];
    for dir in [bundled_dir(), Some(vault.join(".obsidian").join("plugins"))] {
        let Some(Ok(entries)) = dir.map(std::fs::read_dir) else { continue };
        for e in entries.flatten() {
            let Some(m) = json(&e.path().join("manifest.json")) else { continue };
            let get = |key: &str| m[key].as_str().unwrap_or("").to_string();
            let id = get("id");
            if !id.is_empty() && !out.iter().any(|p| p.id == id) {
                out.push(Plugin { name: get("name"), version: get("version"), author: get("author"), description: get("description"), id });
            }
        }
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

fn json(path: &Path) -> Option<Value> {
    serde_json::from_str(std::fs::read_to_string(path).ok()?.trim_start_matches('\u{feff}')).ok()
}

fn data(vault: &Path, plugin: &str) -> Value {
    json(&vault.join(".obsidian").join("plugins").join(plugin).join("data.json")).unwrap_or_default()
}

/// Custom Sidebar Icons as set in the vault: folder path or note name -> (icon, color).
pub fn sidebar_icons(vault: &Path) -> HashMap<String, (String, Option<Color32>)> {
    let d = data(vault, "custom-sidebar-icons");
    let mut out = HashMap::new();
    for key in ["folders", "files"] {
        for (path, v) in d["fileExplorer"][key].as_object().into_iter().flatten() {
            let icon = v["icon"].as_str().unwrap_or("folder").to_string();
            out.insert(path.trim_end_matches(".md").to_string(), (icon, v["color"].as_str().and_then(crate::graphs::color)));
        }
    }
    out
}

/// Custom Note Width's per-note widths (in %) as set in the vault.
pub fn note_widths(vault: &Path) -> HashMap<String, f32> {
    let d = data(vault, "custom-note-width");
    let notes = d["localOverrides"].as_object().into_iter().flatten().filter(|(_, v)| v["unit"] == "%");
    notes.filter_map(|(path, v)| Some((path.trim_end_matches(".md").to_string(), v["value"].as_f64()? as f32))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_vaults_plugin_settings() {
        let vault = std::env::temp_dir().join(format!("vault-notes-plugins-{}", std::process::id()));
        for (plugin, text) in [
            ("custom-sidebar-icons", r##"{"fileExplorer":{"folders":{"A/B":{"icon":"goal","color":"#ff0000"}},"files":{"N.md":{"icon":"star","color":""}}}}"##),
            ("custom-note-width", r#"{"localOverrides":{"N.md":{"value":67,"unit":"%"},"P.md":{"value":500,"unit":"px"}}}"#),
        ] {
            let dir = vault.join(".obsidian/plugins").join(plugin);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("data.json"), text).unwrap();
        }
        let icons = sidebar_icons(&vault);
        assert_eq!(icons["A/B"], ("goal".to_string(), Some(Color32::from_rgb(255, 0, 0))));
        assert_eq!(icons["N"], ("star".to_string(), None));
        assert_eq!(note_widths(&vault), HashMap::from([("N".to_string(), 67.0)]));
        assert!(sidebar_icons(Path::new("nowhere")).is_empty());
    }
}

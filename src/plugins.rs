//! The community plugins: which ones this app has its own version of, and the settings it reads from a vault made
//! with the original app (read only).

use eframe::egui::Color32;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

pub struct Plugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
}

/// Plugins this app has its own working version of, and what that version does here. All are on until switched off.
pub const NATIVE: &[(&str, &str)] = &[
    ("editing-toolbar", "The toolbar above notes: formatting, headings, text tools, lists and alignment."),
    ("obsidian-graphs", "Pie, scale, grid, Venn, nested circle and radar graphs, Sankey diagrams and Warframe builds in code blocks."),
    ("media-backlog-tracker", "media-tracker code blocks show movies, TV, books and games as covers. Click one to change it."),
    ("cmdr", "The right-click menu while editing: List to Table, Bold, Italic, Insert table."),
    ("custom-note-width", "Note width slider in the status bar, kept per note."),
    ("url-into-selection", "Pasting a web link over selected text makes a Markdown link."),
    ("open-tab-settings", "No duplicate tabs; new tabs open next to the current one."),
    ("color-palette", "palette code blocks show color swatches (click to copy)."),
    ("obsidian-icon-shortcodes", ":lucide-star: style shortcodes draw icons in reading view."),
    ("custom-sidebar-icons", "Icons and colors for folders and notes in the explorer: right-click one to change it. Starts with the vault's own."),
];

/// Plugins whose features are simply part of this app now (and Hider, which is gone), so they are not listed as plugins.
const BUILT_IN: [&str; 10] = ["mobile-explorer", "home-tab", "improved-random-note", "theme-toggle", "bionic-reading", "cursor-goaway", "reveal-active-file-button", "toggle-readable-line-length", "obsidian-thumbnails", "obsidian-hider"];

pub fn native(id: &str) -> Option<&'static str> {
    NATIVE.iter().find(|n| n.0 == id).map(|n| n.1)
}

/// Names and descriptions of the original plugins, for the list in Settings.
const KNOWN: &str = include_str!("plugins.json");

/// Every plugin we know of: the ones above and those in the vault, without those that are built in.
pub fn installed(vault: &Path) -> Vec<Plugin> {
    let known: Vec<Value> = serde_json::from_str(KNOWN).unwrap_or_default();
    let in_vault = std::fs::read_dir(vault.join(".obsidian").join("plugins")).into_iter().flatten().flatten();
    let mut out: Vec<Plugin> = Vec::new();
    for m in known.into_iter().chain(in_vault.filter_map(|e| json(&e.path().join("manifest.json")))) {
        let get = |key: &str| m[key].as_str().unwrap_or("").to_string();
        let id = get("id");
        if !id.is_empty() && !BUILT_IN.contains(&id.as_str()) && !out.iter().any(|p| p.id == id) {
            out.push(Plugin { name: get("name"), version: get("version"), author: get("author"), description: get("description"), id });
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

/// Custom Sidebar Icons as set in the vault: path in the vault (notes with ".md") -> (icon, color).
pub fn sidebar_icons(vault: &Path) -> HashMap<String, (String, Option<Color32>)> {
    let d = data(vault, "custom-sidebar-icons");
    let mut out = HashMap::new();
    for key in ["folders", "files"] {
        for (path, v) in d["fileExplorer"][key].as_object().into_iter().flatten() {
            let icon = v["icon"].as_str().unwrap_or("folder").to_string();
            out.insert(path.clone(), (icon, v["color"].as_str().and_then(crate::graphs::color)));
        }
    }
    out
}

/// Media Backlog Tracker's keys and the covers it found, as set in the vault.
pub fn media_tracker(vault: &Path) -> crate::media::Data {
    let d = data(vault, "media-backlog-tracker");
    let covers = d["coverCache"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
    crate::media::Data { keys: ["tmdbApiKey", "steamGridDbApiKey"].map(|k| d[k].as_str().unwrap_or("").to_string()), covers }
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
        let vault = std::env::temp_dir().join(format!("celadon-plugins-{}", std::process::id()));
        for (plugin, text) in [
            ("custom-sidebar-icons", r##"{"fileExplorer":{"folders":{"A/B":{"icon":"goal","color":"#ff0000"}},"files":{"N.md":{"icon":"star","color":""}}}}"##),
            ("media-backlog-tracker", r#"{"tmdbApiKey":"k","coverCache":{"game:a:":"https://x/y.png","game:b:":null}}"#),
            ("custom-note-width", r#"{"localOverrides":{"N.md":{"value":67,"unit":"%"},"P.md":{"value":500,"unit":"px"}}}"#),
        ] {
            let dir = vault.join(".obsidian/plugins").join(plugin);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("data.json"), text).unwrap();
        }
        let icons = sidebar_icons(&vault);
        assert_eq!(icons["A/B"], ("goal".to_string(), Some(Color32::from_rgb(255, 0, 0))));
        assert_eq!(icons["N.md"], ("star".to_string(), None));
        let media = media_tracker(&vault);
        assert_eq!((media.keys, media.covers.len()), (["k".to_string(), String::new()], 1));
        assert_eq!(note_widths(&vault), HashMap::from([("N".to_string(), 67.0)]));
        assert!(sidebar_icons(Path::new("nowhere")).is_empty());
        let known = installed(Path::new("nowhere"));
        assert!(NATIVE.iter().all(|n| known.iter().any(|p| p.id == n.0 && !p.name.is_empty())));
    }
}

# Vault Notes

A local Markdown notes app written in Rust with eframe/egui.

- A vault is a plain folder of `.md` files (default: `Documents/Vault Notes`; change it at the bottom of the sidebar).
- `[[wiki-links]]` between notes; clicking a link to a missing note creates it.
- Linked mentions (backlinks), outgoing links and `#tags` for the open note.
- Edit and Read modes, with clickable task checkboxes.
- Full-text search, tag browser, quick switcher and a graph view.
- Autosaves as you type; deleting moves notes to the vault's `.trash` folder.

- Tabs, back/forward history and a sidebar layout in the style of the standard dark theme.

## Plugins

`plugins/` holds the code of the owner's community plugins for the original app (only `main.js`, `manifest.json`, `styles.css` and any `LICENSE`; no settings or data files). Each plugin keeps its authors' license. This app lists them under Settings → Community plugins, but it can't run JavaScript plugins yet.

Shortcuts: `Ctrl+N` new note, `Ctrl+O` quick switcher, `Ctrl+E` edit/read, `Ctrl+G` graph.

## Build

```
cargo build --release
cargo test
```

`vault-notes --screenshot out.png` renders a sample vault, saves a picture and exits.

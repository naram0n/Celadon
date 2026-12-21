# Vault Notes

A local Markdown notes app written in Rust with eframe/egui. A vault is a plain folder of `.md` files; choose it with the vault name at the bottom left.

- **Explorer**: one folder at a time, Recents, and a search box that looks inside notes. A second tab shows the whole tree.
- **Editing toolbar** above every note: formatting, headings, text tools, lists, alignment.
- **Commands**: type `/` while editing, or `Ctrl+P` for the command palette.
- **Graph blocks**: pie, scale, grid, Venn, nested circles, radar, Sankey and Warframe builds in code blocks.
- **Hider, Commander, Custom Note Width, Templates** and more under Settings.
- The *Plugin Showcase* note in a new vault shows all of it.

Notes save themselves as you type. Deleting moves a note to the vault's `.trash` folder, and so does the other version when a sync tool changed a note you were editing.

Shortcuts: `Ctrl+N` new note, `Ctrl+T` new tab, `Ctrl+W` close tab, `Ctrl+E` edit/read, `Ctrl+P` commands, `Ctrl+B` bold, `Ctrl+I` italic.

## Plugins

The plugin features are written in Rust; the app does not run JavaScript. `plugins/` holds the original community plugins for reference and for the names in Settings; each keeps its authors' license. From a vault made with the original app, this app reads (and never changes) the custom sidebar icons and note widths. Its own settings live in `%APPDATA%/vault-notes`.

`MECHANICS.md` lists where sizes, colors and formulas come from.

## Build

```
cargo build --release
cargo test
```

`vault-notes --screenshot out.png` draws a sample vault, saves a picture and exits.

# Vault Notes

A local Markdown notes app written in Rust with eframe/egui. A vault is a plain folder of `.md` files; choose it with the vault name at the bottom left.

- **Explorer**: one folder at a time, bookmarks, a button that reveals the open note, and a search box that looks inside notes.
- **Reading view you can type in**: click a line and it turns into text; the rest stays formatted. `Ctrl+E` shows the whole note as Markdown.
- **Editing toolbar** above every note: formatting, headings, text tools, lists, alignment.
- **Commands**: type `/` while editing, or `Ctrl+P` for the command palette.
- **Graph blocks**: pie, scale, grid, Venn, nested circles, radar, Sankey and Warframe builds in code blocks, each with an Edit panel and notes. In a Warframe build, click a slot to pick a mod, arcane, ability or shard.
- **Settings** in the original's layout: Editor, Files and links, Appearance, Hotkeys, core and community plugins. Only options that work here are listed.
- The *Plugin Showcase* note in a new vault shows all of it.

Notes save themselves as you type; one that can't be written is tried again, and at the latest kept as "Name (unsaved)" when the app closes. Embedded pictures (`![[photo.png|300]]`: PNG, JPEG, WebP, GIF without motion) show in the note. Deleting moves a note to the vault's `.trash` folder, and so does the other version when a sync tool changed a note you were editing.

Shortcuts: `Ctrl+N` new note, `Ctrl+T` new tab, `Ctrl+W` close tab, `Ctrl+E` edit/read, `Ctrl+P` commands, `Ctrl+B` bold, `Ctrl+I` italic, `Ctrl+,` settings. Change them under Settings, Hotkeys.

## Plugins

The plugin features are written in Rust; the app does not run JavaScript. `plugins/` holds the original community plugins for reference and for the names in Settings; each keeps its authors' license. From a vault made with the original app, this app reads (and never changes) the custom sidebar icons and note widths. Its own settings live in `%APPDATA%/vault-notes`.

Warframe builds use the wiki data the Obsidian Graphs plugin saved in the vault (`wiki-cache.json`). Their pictures are downloaded from wiki.warframe.com with the system's `curl` the first time they are shown, then kept in `%APPDATA%/vault-notes/wiki-images`. Nothing else uses the network, and notes are never sent.

`MECHANICS.md` lists where sizes, colors and formulas come from.

## Build

```
cargo build --release
cargo test
```

`vault-notes --screenshot out.png` draws a sample vault, saves a picture and exits.

# Celadon

A local Markdown notes app written in Rust with eframe/egui. A vault is a plain folder of `.md` files; choose it with the vault name at the bottom left.

- **Explorer**: one folder at a time, bookmarks, a button that reveals the open note, and a search box that looks inside notes. Right-click a note or folder to rename it, change its icon or text color, or show it in the system's file explorer; notes can also be moved and deleted there. The button with two arrows lets you drag notes and folders into any order, mixed if you like.
- **To-do lists**: click a box to tick it off. Point at a ticked one and a trash can shows beside it, which removes that line (`Ctrl+Z` brings it back).
- **Home tab**: a new tab with a search box over all note names.
- **Reading view you can type in**: click a line and it turns into text; the rest stays formatted. `Ctrl+E` shows the whole note as Markdown.
- **Editing toolbar** above every note, in groups like a word processor: any installed font, sizes, colors, lists, sorting, alignment, every Unicode symbol, every emoji (in Twitter's style), and all graphs in two menus (normal and specialty). Bionic reading, readable line length light/dark and the command palette are on it too.
- **Image boards**: the picture button beside the new note button makes one. Drop pictures on it, paste one, or pick files; drag, resize and tidy them up; mark them with a pen, highlighter, arrows, boxes, circles and text. Marks belong to the picture they are drawn on and move along with it. The mouse wheel zooms, dragging with the right button moves the view.
- **Boards and sync tools**: a board is a folder, `Name.board`, with its own copies of the pictures. Every computer writes a file of its own in it and the app merges them, so Syncthing and the like never see one file changed in two places. A picture that hasn't arrived yet shows as soon as it does.
- **Safety blur**: the Blur button on the toolbar makes the whole window unreadable until you move the mouse or press a key. There is no password, and notes are not touched.
- **Quick backup**: the Backup button on the toolbar copies the open note or the whole vault to "Celadon backups" on the desktop, with the date in front of the name. Earlier backups are never replaced.
- **Equations**: draw one with the mouse or a pen and it is written as LaTeX (reading the drawing needs Windows and happens on the computer itself). `$…$` and `$$…$$` are shown as real maths.
- **Commands**: type `/` while editing, or `Ctrl+P` for the command palette.
- **Graph blocks**: pie, scale, grid, Venn, nested circles, radar, Sankey and Warframe builds in code blocks, each with an Edit panel and notes. In a Warframe build, click a slot to pick a mod, arcane, ability or shard.
- **Media backlog**: a `media-tracker` block turns a checklist like `- [ ] Dune (2021) #movie` (or `#tv`, `#book`, `#game`) into a wall of covers. Click a cover to edit it, right-click to mark it as done, and turn the mouse wheel to move sideways. Titles are sent to TMDB, SteamGridDB or Open Library to find covers; the first two need a free key (Settings, Media Backlog Tracker), or use the one the original plugin saved in the vault.
- **Settings** in the original's layout: Editor, Files and links, Appearance, Hotkeys, core and community plugins. Only options that work here are listed, and a search box finds them.
- The *Plugin Showcase* note in a new vault shows all of it.

Notes save themselves as you type; one that can't be written is tried again, and at the latest kept as "Name (unsaved)" when the app closes. A board that can't be written then is kept in `%APPDATA%\celadon\unsaved`, and Celadon says so the next time it starts. Embedded pictures (`![[photo.png|300]]`: PNG, JPEG, WebP, GIF without motion) show in the note. Deleting moves a note to the vault's `.trash` folder, and so does the other version when a sync tool changed a note you were editing.

Shortcuts: `Ctrl+N` new note, `Ctrl+T` new tab, `Ctrl+W` close tab, `Ctrl+E` edit/read, `Ctrl+P` commands, `Ctrl+B` bold, `Ctrl+I` italic, `Ctrl+,` settings. Change them under Settings, Hotkeys.

## Plugins

The plugin features are written in Rust; the app does not run JavaScript. Settings lists the original plugins by name; their own code is not part of this project. From a vault made with the original app, this app reads (and never changes) the custom sidebar icons and note widths. Icons you pick here and its other settings live in `%APPDATA%/celadon`. The icons are [Lucide](https://lucide.dev)'s (ISC license, `src/lucide/LICENSE`). The emoji are [Twemoji](https://github.com/discord/twemoji), copyright Twitter, Inc. and other contributors, licensed under [CC-BY 4.0](https://creativecommons.org/licenses/by/4.0/) (`src/emoji/LICENSE-GRAPHICS`) and made into a vector font (`src/emoji/README.md`).

Warframe builds use the wiki data the Obsidian Graphs plugin saved in the vault (`wiki-cache.json`). Their pictures are downloaded from wiki.warframe.com with the system's `curl` (on Android, its own HTTPS) the first time they are shown, then kept in `%APPDATA%/celadon/wiki-images`. The pictures of YouTube videos in a note come from i.ytimg.com the same way (`video-images`), and a video only loads YouTube's player (youtube-nocookie.com, on Windows inside the note, else in the browser) once it is clicked. Media backlogs look for covers: the titles in them are sent to Open Library (books), TMDB (movies and TV) or SteamGridDB (games), the last two only with a key, and a cover whose address the original plugin saved in the vault comes from that address. Covers are kept in `covers`. Nothing else uses the network, and the rest of your notes is never sent.

`MECHANICS.md` lists where sizes, colors and formulas come from.

## Android

`celadon-android.apk` (Android 11 or later, 64-bit ARM) is under [Releases](https://github.com/naram0n/Celadon/releases). It asks for access to all files, because a vault is a plain folder that other apps, such as a sync tool, can use too. The vault is `Documents/Celadon` until you type another folder under Settings, General; backups go to `Documents/Celadon backups`.

- On a narrow screen the explorer and the note take turns: the button at the top left or Android's back switches.
- Hold a finger on something for its right-click menu. In a note that has Cut, Copy and Paste; a double tap selects a word.
- On an image board, two fingers move and zoom the view.
- Drawn equations can't be read (that needs Windows), and videos open outside the app.

## Build

```
cargo build --release
cargo test
```

For Android, `android/build.ps1` makes `dist/celadon-android.apk`; what it needs is listed at its top. The app's code is the same: `android/` holds the package and the Java around it, `src/android.rs` the other side of that.

`celadon --screenshot out.png` draws a sample vault, saves a picture and exits.

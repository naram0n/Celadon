# Mechanics sheet

Where the numbers and rules in this app come from. The original is an Electron app and its plugins are JavaScript, so sources
are plugin files and function names instead of machine-code addresses (in a vault: `.obsidian/plugins`). "Picture" is a screenshot of the original supplied by
the owner (4K monitor at 150 % scaling; sizes below are in unscaled pixels).

## Window (picture)

| What | Value |
| --- | --- |
| Background / panels | `#1c1c1c` / `#282828` |
| Accent | `#8a5cf5` |
| Top row height | 40 |
| Note header, toolbar row | 40, 36 (built as 38, 82: a ribbon with two rows and group names) |
| Tab width | 200 |
| Explorer rows: folder / note | 33 / 41 with separator |
| Note title / text | 26 bold / 16, line height 24 |
| Line below the title | 2 thick, 16 under the title, 24 above the text |
| Sidebar width | 490 of 2560 (built as 19 % of the window, 280 to 490) |

The original's ribbon on the left is gone at the owner's request: its buttons are in the toolbar above the note, and the
random note is beside the explorer's arrange button.

## Mobile Explorer (`mobile-explorer/main.js`)

- Folders first, then by name (`getSortedChildren`).
- Count on a folder: its direct children, every file type (`renderFolderItem`).
- Subtitle "15 folders, 10 notes" (`renderHeader`). The owner asked for bookmarks in place of Recents.
- Rows show no dates, and can be arranged by hand, at the owner's request.
- Revealed row stays lit 1000 ms (`renderFolderInto`).
- The search box is an addition the owner asked for.

## Obsidian Graphs (`obsidian-graphs/main.js`)

- All graphs are drawn at 90 % of the plugin's size, with a trash can in the corner, at the owner's request.
- Drawing area 1702.8 x 1290 units, scaled to the note width; labels 48 units, at least 10 px.
- Pie (`pie.render`): centre y 620, radii 399 x 121, depth 158.8, first slice at 9 o'clock, clockwise, label gap 104.
  Percentages are rounded so they add up to 100 (`roundPercents`).
- Scale: 8 steps by default (2 to 15), spacing 111, circle radius at most 27.55, line gap 180.
- Grid: box size min(417, 1150 / columns, 1050 / rows).
- Venn (`vennShapes`): radius 363 at +/-231 for two sets, 300 with distance 360 for three, ellipses for four.
- Nested (`nestedShapes`): outer radius 361, each step min(0.346, 0.75 / (n - 1)).
- Radar: radius 450, 5 steps by default, fill 20 %.
- Text turns dark on fills with luminance above 0.36 (`contrastText`).

## Frame, editors and Warframe builds (`renderFrame`, `renderBuild`, `serialize`, `serializeBuild`, `styles.css`)

- Sizes are shares of the frame width (`cqw` in the stylesheet): title 3.94 %, buttons 12.1 x 3.12 %, padding 3.75 %.
- With readable line length off, blocks take 65 % of the width.
- Build rows: cards 24.5 %, abilities 17.24 %, shards 15.39 % of the grid width; lines 0.27 %.
- The build's Warframe is the one named in the block when it has one of the abilities, else the one with most of them (`buildFrame`).
- Blocks are written back as the plugin writes them. A block with text the reader doesn't know is shown but not written.
- The wiki data is read, not renewed; the original plugin does that.

## Sankey (`placeNodes`, `labelAnchor`, `curvedPath`, `DEFAULT_SETTINGS`)

- Drawn in real pixels, at most as wide as the note. Notes (`// note:` lines) are in the Notes view.
- Defaults: 500 x 500, flow opacity 0.45, curvature 0.1, spacing 100, label size 10, flows `#999999`, nodes `#888888`.
- Node height share 50 %: largest gap = 0.5 x (height - most nodes) / (most nodes - 1), times spacing / 100.
- Columns are centred on the nodes that feed them. The plugin's 25 further relaxation passes are not included.
- Labels go before source nodes, after end nodes and on top of the others.
- `[*]` is what is left of a node's inflow; `<<` and `>>` lend a node's color to its flows.

## Other plugins

- Bionic Reading (off at first): 1 letter bold in words of 1 to 3, 2 in words of 4, else a share rounded up: 0.2 + 0.1 x fixation strength (3 by default, so half).
- Custom Note Width: 50 % default; per-note widths are read from the vault.
- Typing in the reading view: the text box is laid out like the finished text (same marker, indent, spacing), so nothing moves on a click; `markdown::tests::typing_moves_nothing` measures it.
- Editing Toolbar: laid out as a ribbon (Font, Paragraph, Symbols, Insert, View, File) instead of the vault's list; font color starts at `#c0504d`, highlighter at yellow (`==text==`).

## Image boards (`boards.rs`, `canvas.rs`)

- `<device>.json`: `{version, items: {id: [time, item or null]}}`. Merging keeps the newest of each item; null is a deleted one. A new time is always later than every known one, so a slow clock doesn't lose changes.
- Pictures are named `<FNV-1a of the content>-<length>.<ending>` and never changed or deleted by the app.
- Pan, zoom and selection are not saved: they would change the files on every look.
- Pictures load at 256 to 4096 pixels, as large as they are shown; up to 512 MB of the larger ones stay loaded.

## Estimated

- Scrolling: 120 pixels per wheel step, adjustable in Settings. Scroll bar 9 wide.
- Fades and jumps: 0.05 seconds (egui: 0.2 and up to 0.3), at the owner's request.
- Thumbnails: up to 640 wide; the video plays in a WebView2 window laid over its picture, cut off at the edge of the page and hidden while a menu or window is over it.
- Tables: a column gets its full width if all fit, else a share of the room between its longest word and its full width; cells have 8 x 5 padding. `note::tests::tables_are_typed_in_cell_by_cell` checks that nothing moves while typing.
- Light mode colors.

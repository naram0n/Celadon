# Mechanics sheet

Where the numbers and rules in this app come from. The original is an Electron app and its plugins are JavaScript, so sources
are plugin files and function names instead of machine-code addresses. "Picture" is a screenshot of the original supplied by
the owner (4K monitor at 150 % scaling; sizes below are in unscaled pixels). The same values are in `mechanics.json`.

## Window (picture)

| What | Value |
| --- | --- |
| Background / panels | `#1c1c1c` / `#282828` |
| Accent | `#8a5cf5` |
| Top row height | 40 |
| Ribbon width, button pitch | 44, 38 |
| Note header, toolbar row | 40, 36 (built as 38, 38) |
| Tab width | 200 |
| Explorer rows: folder / note | 33 / 41 with separator |
| Note title / text | 26 bold / 16, line height 24 |
| Sidebar width | 490 of 2560 (built as 19 % of the window, 280 to 490) |

Ribbon order: theme, command palette, random note, readable line length, templates, workspaces (vault `workspace.json`,
`left-ribbon`, and the picture).

## Mobile Explorer (`mobile-explorer/main.js`)

- Folders first, then by name (`getSortedChildren`).
- Count on a folder: its direct children, every file type (`renderFolderItem`).
- Subtitle "15 folders, 10 notes" (`renderHeader`); Recents covers all files, newest first (`getAllVaultFiles`).
- Dates: time today, "Yesterday", weekday under 7 days, else "Dec 3" (`formatDate`).
- Recents groups: Today, Yesterday, Previous 7 Days, Previous 30 Days, month, year (`groupByTimePeriod`).
- Revealed row stays lit 1000 ms (`renderFolderInto`).
- The search box is an addition the owner asked for.

## Obsidian Graphs (`obsidian-graphs/main.js`)

- Drawing area 1702.8 x 1290 units, scaled to the note width; labels 48 units, at least 10 px.
- Pie (`pie.render`): centre y 620, radii 399 x 121, depth 158.8, first slice at 9 o'clock, clockwise, label gap 104.
  Percentages are rounded so they add up to 100 (`roundPercents`).
- Scale: 8 steps by default (2 to 15), spacing 111, circle radius at most 27.55, line gap 180.
- Grid: box size min(417, 1150 / columns, 1050 / rows).
- Venn (`vennShapes`): radius 363 at +/-231 for two sets, 300 with distance 360 for three, ellipses for four.
- Nested (`nestedShapes`): outer radius 361, each step min(0.346, 0.75 / (n - 1)).
- Radar: radius 450, 5 steps by default, fill 20 %.
- Text turns dark on fills with luminance above 0.36 (`contrastText`).

## Sankey (`placeNodes`, `labelAnchor`, `curvedPath`, `DEFAULT_SETTINGS`)

- Defaults: 500 x 500, flow opacity 0.45, curvature 0.1, spacing 100, label size 10, flows `#999999`, nodes `#888888`.
- Node height share 50 %: largest gap = 0.5 x (height - most nodes) / (most nodes - 1), times spacing / 100.
- Columns are centred on the nodes that feed them. The plugin's 25 further relaxation passes are not included.
- Labels go before source nodes, after end nodes and on top of the others.
- `[*]` is what is left of a node's inflow; `<<` and `>>` lend a node's color to its flows.

## Other plugins

- Bionic Reading: 1 letter bold in words of 1 to 3, 2 in words of 4, else half rounded up (level 3: 0.2 + 3 x 0.1).
- Custom Note Width: 50 % default; per-note widths are read from the vault.
- Editing Toolbar: button list and order, font color `#c0504d`, background `#ff4d4f` (vault settings).
- Templates: date format MM-DD-YYYY (vault settings).

## Estimated

- Hider: the vault has no saved Hider settings. Scroll bars and tooltips start hidden; everything can be switched.
- Warframe builds: text layout of our own; the plugin adds pictures from the game's wiki.
- Thumbnails: a placeholder card instead of the video's picture.
- Light mode colors.

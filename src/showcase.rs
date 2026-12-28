//! The sample vault, including the "Plugin Showcase" note that uses every plugin feature.

pub const SHOWCASE: &str = "Plugin Showcase";

pub const SAMPLES: &[(&str, &str)] = &[
    ("Welcome", "This vault is just a folder of **Markdown** files on your computer. Nothing leaves this machine.\n\n## Getting around\n- Browse folders in the **Explorer** on the left; type in its search box to find any note.\n- Link notes with double square brackets, like [[Ideas]] or [[Projects/Garden plan]].\n- Click a link to a note that doesn't exist yet to create it: [[Book notes]].\n- Open [[Plugin Showcase]] to see every plugin working.\n\n## Shortcuts\n- `Ctrl+N` new note\n- `Ctrl+P` command palette\n- Click any line to edit it; `Ctrl+E` shows the whole note as Markdown\n- Type `/` while editing for commands\n- `Ctrl+click` a note to open it in a new tab\n"),
    ("Ideas", "A scratchpad for loose thoughts.\n\n- [x] Try writing one note a day\n- [ ] Connect this note to [[Welcome]]\n- [ ] Plan the [[Projects/Garden plan]]\n\n---\n\nRandom thought: small notes that link to each other beat one giant document.\n"),
    ("Projects/Garden plan", "Status: *planning*\n\n## Steps\n1. Measure the beds\n2. Pick seeds from the [[Reading list]]\n3. Water schedule\n\n```\nbed A: tomatoes, basil\nbed B: beans\n```\n\nBack to [[Ideas]].\n"),
    ("Projects/Reading list", "- A book about soil\n- Notes on habits\n\nRelated: [[Ideas]]\n"),
    ("Daily/2026-12-19", "Cleaned up the [[Projects/Garden plan]] and added to [[Ideas]].\n"),
    (SHOWCASE, SHOWCASE_TEXT),
];

pub const SHOWCASE_TEXT: &str = r##"Every plugin from your vault, working in this app. Click any line to edit it, or use the button in a block's corner; `Ctrl+E` shows the whole source.

## Obsidian Graphs
```graph-pie
title: Where the week goes
subtitle: Hours per activity
segments:
  - name: Work
    value: 40
  - name: Sleep
    value: 56
  - name: Hobbies
    value: 20
  - name: Chores
    value: 10
```

```graph-radar
title: Skills
steps: 5
axes: [Cooking, Coding, Drawing, Running, Music]
shapes:
  - name: This year
    values: [3, 5, 2, 4, 3]
  - name: Last year
    color: "#e15759"
    values: [2, 4, 2, 2, 1]
```

```graph-scale
title: How it feels
steps: 8
lines:
  - left: Calm
    right: Busy
    value: 6
  - left: Tired
    right: Rested
    value: 3
```

```graph-grid
title: Weekly habits
columns: [Mon, Tue, Wed]
rows: [Walk, Read]
cells:
  - [{icon: check}, {icon: cross}, {icon: check}]
  - [{icon: dot}, {icon: check}, Later]
```

```graph-venn
title: Venn diagram
circles:
  - label: Fun
  - label: Useful
    color: "#4e79a7"
overlaps:
  - sets: [1, 2]
    label: Hobbies
```

```graph-nested
title: Nested circles
circles:
  - label: Everything
  - label: Notes
  - label: Plugins
```

```sankey
// title: Monthly budget
// subtitle: Sankey Flow, in SankeyMATIC's format
Pay [2000] Budget #888888
Budget [800] Rent #f28e2b
Budget [250] Food #edc948
Budget [50] Internet #76b7b2
Budget [*] Savings #59a14f
:Pay #ff9da7
size w 900
size h 380
flow opacity 0.4
// note: Every graph has **Notes** like these, and an *Edit* button.
// note:
// note: `[*]` takes whatever is left of the budget.
```

```warframe-build
title: Build card
warframe: Excalibur
aura: Steel Charge
exilus: Power Drift
mods:
  - Intensify
  - Streamline
  - Vitality
  - Redirection
arcanes:
  - Arcane Energize
abilities:
  - Slash Dash
  - Radial Blind
shards:
  - "Crimson: +25% Ability Strength"
```

## Media Backlog Tracker
```media-tracker
- [ ] Dune (2021) #movie
- [x] The Bear (2022) #tv
- [ ] Project Hail Mary #book
- [ ] Baldur's Gate 3 (2023) #game
```

## Color Palette
```palette
#264653, #2a9d8f, #e9c46a, #f4a261, #e76f51
```

## Thumbnails
```vid
https://www.youtube.com/watch?v=dQw4w9WgXcQ
```

## Editing Toolbar
Select text and use the toolbar at the top: **bold**, *italic*, ~~strikethrough~~, <u>underline</u>, ==highlight==, <font color="#c0504d">font color</font>, <span style="background:#ff4d4f">background</span>, `code`, $x^2$, H<sub>2</sub>O and x<sup>2</sup>.

<center>Centered with the alignment menu</center>

Text tools turn a list into a table (also in the right-click menu, from Commander):

| Fruit | Color |
| --- | --- |
| Apple | Red |
| Lime | Green |

> [!tip] Slash commands and the command palette
> Type `/` at the start of a line while editing, then pick a command. `Ctrl+P` opens the same commands.

## Icon Shortcodes
Stars :lucide-star: goals :lucide-goal: and ideas :lucide-lightbulb: draw as icons.

## Also working
- [x] The explorer with search, bookmarks and reveal active file, in the left sidebar
- [x] Light and dark mode, readable line length and commands in the toolbar
- [x] Custom Note Width: the slider in the status bar
- [x] Bionic Reading bolds the start of each word
- [x] URL into selection, open tab settings, and a pointer that hides while you type
- [ ] Back to [[Welcome]]
"##;

#[cfg(test)]
mod tests {
    #[test]
    fn showcase_uses_every_block() {
        for lang in crate::graphs::LANGS {
            let legacy = lang == "radar-chart" || lang == "sankeymatic";
            assert!(legacy || super::SHOWCASE_TEXT.contains(&format!("```{lang}\n")), "{lang}");
        }
    }
}

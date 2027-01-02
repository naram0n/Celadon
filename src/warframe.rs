//! Warframe builds (`warframe-build`): the plugin's grid of mod cards, arcanes, abilities and Archon Shards, its Stats & Notes
//! pane and its pickers. Names come from the wiki data the plugin keeps in the vault; pictures come from the same wiki once
//! and are then kept on this computer.

use crate::blocks::{self, Look, State};
use crate::graphs::{mix, text};
use crate::pictures::{self, Pic, Source};
use crate::yaml::{self, kv, q, Y};
use crate::{accent, bold, fuzzy, icons, pal, Pal};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, TextureHandle, Vec2};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, RwLock};

// ---------------------------------------------------------------- wiki data

/// A mod, arcane or ability.
struct Entry {
    name: String,
    /// Group in the picker ("Warframe", "Primary"...).
    cat: String,
    /// What the picker shows below the name.
    sub: String,
    image: String,
    icon: String,
    desc: String,
    rarity: usize,
    /// Abilities: the Warframe that has it, its number, and whether Helminth can give it to others.
    frame: String,
    key: Option<u64>,
    subsumable: bool,
    /// Mods: whether it fits the aura slot, is an aura, or fits the exilus slot.
    top: bool,
    aura: bool,
    exilus: bool,
}

#[derive(Default)]
struct Wiki {
    mods: Vec<Entry>,
    arcanes: Vec<Entry>,
    abilities: Vec<Entry>,
    /// Name in lower case -> its abilities.
    frames: HashMap<String, Vec<String>>,
    /// (color, buff)
    shards: Vec<(String, String)>,
}

static WIKI: RwLock<Option<Arc<Wiki>>> = RwLock::new(None);

fn wiki() -> Option<Arc<Wiki>> {
    WIKI.read().unwrap().clone()
}

/// Read the data the plugin saved in this vault.
pub fn open_vault(vault: &Path) {
    let file = vault.join(".obsidian/plugins/obsidian-graphs/wiki-cache.json");
    let data = std::fs::read(file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    *WIKI.write().unwrap() = data.map(|d| Arc::new(read_wiki(&d)));
}

const MOD_CATS: [&str; 19] = ["Warframe", "Aura", "Primary", "Secondary", "Melee", "Stance", "Companion", "Archwing", "Arch-Gun", "Arch-Melee", "Necramech", "K-Drive", "Parazon", "Railjack", "Riven", "Antique", "Tome", "PvP", "Other"];
const ARCANE_CATS: [&str; 10] = ["Warframe", "Primary", "Secondary", "Melee", "Operator", "Amp", "Kitgun", "Zaw", "Tektolyst Artifacts", "Other"];

fn dots(parts: &[&str]) -> String {
    parts.iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

fn read_wiki(d: &Value) -> Wiki {
    let entries = |key: &str| -> Vec<Entry> {
        let list = d[key].as_array().into_iter().flatten();
        let mut out: Vec<Entry> = list
            .map(|v| {
                let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
                let is = |k: &str| v[k].as_bool().unwrap_or(false);
                let (cat, kind, rarity) = (s("cat"), s("type"), s("rarity"));
                let sub = if key == "mods" {
                    let what = if is("augment") || is("waug") { format!("{kind} augment") } else if cat == "Stance" { format!("{kind} stance") } else { String::new() };
                    dots(&[&rarity, &what, &s("polarity"), if is("exilus") { "Exilus" } else { "" }])
                } else {
                    dots(&[&rarity, if kind == cat { "" } else { &kind }])
                };
                Entry {
                    sub,
                    rarity: ["common", "uncommon", "rare", "legendary"].iter().position(|r| rarity.eq_ignore_ascii_case(r)).unwrap_or(4),
                    top: is("aura") || cat == "Stance" || is("posture"),
                    aura: is("aura"),
                    exilus: is("exilus"),
                    name: s("name"),
                    image: s("image"),
                    icon: if s("icon").is_empty() { s("image") } else { s("icon") },
                    desc: s("desc"),
                    frame: s("frame"),
                    key: v["key"].as_u64(),
                    subsumable: is("subsumable"),
                    cat,
                }
            })
            .collect();
        let order: &[&str] = if key == "mods" { &MOD_CATS } else { &ARCANE_CATS };
        if key != "abilities" {
            out.sort_by_cached_key(|e| (order.iter().position(|c| *c == e.cat).unwrap_or(order.len()), e.rarity, e.name.to_lowercase()));
        }
        out
    };
    let words = |v: &Value| v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>();
    Wiki {
        mods: entries("mods"),
        arcanes: entries("arcanes"),
        abilities: entries("abilities"),
        frames: d["frames"].as_array().into_iter().flatten().filter_map(|f| Some((f["name"].as_str()?.to_lowercase(), words(&f["abilities"])))).collect(),
        shards: d["shards"].as_array().into_iter().flatten().filter_map(|s| Some((s["color"].as_str()?.to_string(), s["buff"].as_str()?.to_string()))).collect(),
    }
}

fn find<'a>(list: &'a [Entry], name: &str) -> Option<&'a Entry> {
    // The name the plugin wrote, or the same in other letter case.
    list.iter().find(|e| e.name == name).or_else(|| list.iter().find(|e| e.name.eq_ignore_ascii_case(name)))
}

/// The abilities of the build's Warframe: the one named in the block when it has one of them, else the one with most of them.
fn own_abilities(y: &Y, w: &Wiki) -> Option<Vec<String>> {
    let used: Vec<String> = y.list("abilities").iter().map(|a| a.text().unwrap_or("").to_string()).collect();
    let named = y.str("warframe").and_then(|n| w.frames.get(&n.to_lowercase()));
    if let Some(f) = named.filter(|f| used.iter().any(|u| f.iter().any(|a| a.eq_ignore_ascii_case(u)))) {
        return Some(f.clone());
    }
    let mut score: Vec<(&str, u32)> = Vec::new();
    for (i, u) in used.iter().enumerate() {
        let Some(a) = find(&w.abilities, u).filter(|a| a.frame != "Helminth") else { continue };
        let points = 10 + (a.key == Some(i as u64 + 1)) as u32;
        match score.iter_mut().find(|s| s.0 == a.frame) {
            Some(s) => s.1 += points,
            None => score.push((&a.frame, points)),
        }
    }
    let best = score.iter().rev().max_by_key(|s| s.1).and_then(|s| w.frames.get(&s.0.to_lowercase()));
    best.or(named).cloned()
}

// ---------------------------------------------------------------- pictures

/// Draw a picture as large as fits in the middle of `r`. False while it isn't there.
fn put(ui: &egui::Ui, r: Rect, file: &str, max: u32, gray: bool, tint: Color32) -> bool {
    if file.is_empty() {
        return false;
    }
    let Pic::Ready(t) = pictures::get(ui.ctx(), Source::Wiki(file.into()), max, gray) else { return false };
    let s = t.resolution_vec2();
    let size = s * (r.width() / s.x).min(r.height() / s.y);
    ui.painter().image(t.id(), Rect::from_center_size(r.center(), size), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), tint);
    true
}

/// The wiki's one-color icons are white; on a light page they are drawn black.
fn mono() -> Color32 {
    if pal().bg.r() > 127 { Color32::BLACK } else { Color32::WHITE }
}

// ---------------------------------------------------------------- the block's values

const LISTS: [(&str, usize); 4] = [("arcanes", 2), ("mods", 8), ("abilities", 4), ("shards", 5)];
const SECTIONS: [(&str, &str); 4] = [("top", "Aura, Exilus & Arcanes"), ("mods", "Mods"), ("abilities", "Abilities"), ("shards", "Archon Shards")];
const STATS: [(&str, &str); 9] = [
    ("health", "Health"),
    ("shield", "Shield"),
    ("armor", "Armor"),
    ("energy", "Energy"),
    ("sprint", "Sprint Speed"),
    ("strength", "Ability Strength"),
    ("duration", "Ability Duration"),
    ("efficiency", "Ability Efficiency"),
    ("range", "Ability Range"),
];

pub fn read(o: &Y, y: &mut Y) {
    for key in ["warframe", "aura", "exilus"] {
        *y.field(key) = o.str(key).unwrap_or("").into();
    }
    for (key, n) in LISTS {
        let l = o.list(key);
        y.set(key, Y::L((0..n).map(|i| Y::S(l.get(i).and_then(Y::text).unwrap_or("").into())).collect()));
    }
    let hidden = o.list("hidden");
    let hides = |k: &str| hidden.iter().any(|h| h.text().is_some_and(|t| t.eq_ignore_ascii_case(k)));
    y.set("hidden", Y::L(SECTIONS.iter().filter(|s| hides(s.0)).map(|s| Y::S(s.0.into())).collect()));
    let stats = o.get("stats").cloned().unwrap_or_default();
    y.set("stats", yaml::map(&STATS.map(|(k, _)| (k, stats.str(k).unwrap_or("")))));
}

pub fn write(out: &mut Vec<String>, y: &Y) {
    for key in ["warframe", "aura", "exilus"] {
        kv(out, "", key, &q(y.str(key).unwrap_or("")));
    }
    for (key, _) in LISTS {
        blocks::write_list(out, key, &y.list(key));
    }
    if !y.list("hidden").is_empty() {
        blocks::write_list(out, "hidden", &y.list("hidden"));
    }
    let stats = y.get("stats").cloned().unwrap_or_default();
    let set: Vec<(&str, &str)> = STATS.iter().filter_map(|(k, _)| Some((*k, stats.str(k)?))).collect();
    if !set.is_empty() {
        out.push("stats:".into());
        set.iter().for_each(|(k, v)| kv(out, "  ", k, &q(v)));
    }
}

/// "Tauforged Crimson: +15% ..." -> (tauforged, wiki color, text). The plugin also takes the everyday color names.
fn shard(s: &str) -> Option<(bool, &'static str, &str)> {
    let (head, buff) = s.split_once(':')?;
    let head = head.trim().to_lowercase();
    let (tau, name) = match head.strip_prefix("tauforged ") {
        Some(n) => (true, n.trim()),
        None => (false, head.as_str()),
    };
    SHARDS.iter().find(|c| c.0.eq_ignore_ascii_case(name) || c.1.eq_ignore_ascii_case(name)).map(|c| (tau, c.0, buff.trim()))
}

/// Wiki name, everyday name, color.
const SHARDS: [(&str, &str, Color32); 6] = [
    ("Crimson", "Red", Color32::from_rgb(0xe5, 0x26, 0x2f)),
    ("Amber", "Yellow", Color32::from_rgb(0xf2, 0xb0, 0x1e)),
    ("Azure", "Blue", Color32::from_rgb(0x2f, 0x8f, 0xf0)),
    ("Topaz", "Orange", Color32::from_rgb(0xf0, 0x7a, 0x1c)),
    ("Violet", "Purple", Color32::from_rgb(0xa0, 0x52, 0xe6)),
    ("Emerald", "Green", Color32::from_rgb(0x22, 0xb8, 0x64)),
];

fn shard_image(color: &str, tau: bool) -> String {
    format!("{}{color}ArchonShard.png", if tau { "Tauforged" } else { "" })
}

/// "+25% (+37.5%) Health": the first number, or the one in brackets for a Tauforged shard.
fn shard_text(buff: &str, tau: bool) -> String {
    let mut out = String::new();
    let mut rest = buff;
    while let Some(a) = rest.find(" (") {
        let Some(b) = rest[a..].find(')').map(|b| a + b) else { break };
        let inner = &rest[a + 2..b];
        let start = rest[..a].rfind(' ').map_or(0, |i| i + 1);
        let numeric = |s: &str| s.chars().any(|c| c.is_ascii_digit()) && s.chars().all(|c| c.is_ascii_digit() || "+-.%".contains(c));
        if numeric(inner) && numeric(&rest[start..a]) {
            out.push_str(&rest[..start]);
            out.push_str(if tau { inner } else { &rest[start..a] });
        } else {
            out.push_str(&rest[..=b]);
        }
        rest = &rest[b + 1..];
    }
    out + rest
}

// ---------------------------------------------------------------- picking

#[derive(Clone)]
struct Choice {
    value: String,
    title: String,
    sub: String,
    image: String,
    cat: String,
    mono: bool,
}

/// The open picker: which slot it fills, and what is typed and chosen in it.
#[derive(Clone)]
pub struct Pick {
    slot: &'static str,
    i: usize,
    query: String,
    cat: String,
    items: Arc<Vec<Choice>>,
}

fn choices(slot: &str, i: usize, y: &Y, w: &Wiki) -> Vec<Choice> {
    let from = |e: &Entry| Choice { value: e.name.clone(), title: e.name.clone(), sub: e.sub.clone(), image: e.icon.clone(), cat: e.cat.clone(), mono: false };
    match slot {
        "aura" => w.mods.iter().filter(|m| m.top).map(from).collect(),
        "exilus" => w.mods.iter().filter(|m| m.exilus).map(from).collect(),
        "mods" => w.mods.iter().filter(|m| !m.aura).map(from).collect(),
        "arcanes" => w.arcanes.iter().map(from).collect(),
        "abilities" => {
            let own = own_abilities(y, w).unwrap_or_default();
            // This slot's own ability first, then the Warframe's others, then the ones Helminth can give.
            let rank = |a: &Entry| match own.iter().position(|o| o.eq_ignore_ascii_case(&a.name)) {
                Some(k) if k == i => 0,
                Some(_) => 1,
                None => 3 - a.subsumable as usize,
            };
            let mut l: Vec<&Entry> = w.abilities.iter().collect();
            l.sort_by_key(|a| rank(a));
            let sub = |a: &Entry| dots(&[&a.frame, &a.key.map(|k| format!("Ability {k}")).unwrap_or_default(), if a.subsumable && a.frame != "Helminth" { "Helminth" } else { "" }]);
            l.into_iter().map(|a| Choice { sub: sub(a), mono: true, ..from(a) }).collect()
        }
        _ => {
            let one = |(c, buff): &(String, String), tau: bool| {
                let (t, title) = (if tau { "Tauforged " } else { "" }, shard_text(buff, tau));
                let name = SHARDS.iter().find(|s| s.0 == c).map_or(c.as_str(), |s| s.1);
                Choice { value: format!("{t}{c}: {title}"), title, sub: format!("{t}{name} · {c}"), image: shard_image(c, tau), cat: String::new(), mono: false }
            };
            w.shards.iter().flat_map(|s| [one(s, false), one(s, true)]).collect()
        }
    }
}

fn set_slot(y: &mut Y, slot: &str, i: usize, v: &str) {
    match slot {
        "aura" | "exilus" => *y.field(slot) = v.into(),
        _ => *y.items(slot)[i].own() = v.into(),
    }
    if slot == "abilities" && y.items(slot).iter().all(|a| a.text().is_none()) {
        y.field("warframe").clear();
    }
}

/// The search window of a slot. True when something was picked.
fn picker(ui: &egui::Ui, p: &Pal, st: &mut State) -> bool {
    let Some(mut pick) = st.pick.take() else { return false };
    let mut chosen: Option<String> = None;
    let modal = egui::Modal::new(egui::Id::unique("warframe-pick")).frame(egui::Frame::window(ui.style()).inner_margin(12.0)).show(ui.ctx(), |ui| {
        ui.set_width(crate::fit(ui.ctx(), 560.0));
        let hint = match pick.slot {
            "aura" => "Aura, stance or posture mod...",
            "exilus" => "Exilus mod...",
            "mods" => "Mod...",
            "arcanes" => "Arcane...",
            "abilities" => "Ability...",
            _ => "Archon Shard buff...",
        };
        ui.add(egui::TextEdit::singleline(&mut pick.query).hint_text(hint).font(FontId::proportional(16.0)).desired_width(f32::INFINITY)).request_focus();
        let mut cats: Vec<&str> = pick.items.iter().map(|c| c.cat.as_str()).filter(|c| !c.is_empty()).collect();
        cats.dedup();
        if cats.len() > 1 {
            cats.insert(0, "");
            let mut now = pick.cat.clone();
            ui.horizontal_wrapped(|ui| {
                for c in cats {
                    if ui.selectable_label(now == c, if c.is_empty() { "All" } else { c }).clicked() {
                        now = c.into();
                    }
                }
            });
            pick.cat = now;
        }
        ui.separator();
        let q = pick.query.to_lowercase();
        let mut hits: Vec<&Choice> = pick.items.iter().filter(|c| (pick.cat.is_empty() || c.cat == pick.cat) && fuzzy(&format!("{} {}", c.title, c.sub).to_lowercase(), &q)).collect();
        // Names with the typed text in them before ones that only have its letters.
        hits.sort_by_key(|c| !c.title.to_lowercase().contains(q.trim()));
        let filled = match pick.slot {
            "aura" | "exilus" => st.y.str(pick.slot).is_some(),
            s => st.y.items(s)[pick.i].text().is_some(),
        };
        if filled && ui.button("Empty this slot").clicked() {
            chosen = Some(String::new());
        }
        if hits.is_empty() {
            ui.label(RichText::new("Nothing found").color(p.faint));
        } else if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            chosen = Some(hits[0].value.clone());
        }
        egui::ScrollArea::vertical().max_height(420.0).min_scrolled_height(420.0).auto_shrink([false, true]).show_rows(ui, 44.0, hits.len(), |ui, range| {
            for c in &hits[range] {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &c.title));
                if resp.hovered() {
                    ui.painter().rect_filled(r, 4.0, p.hover);
                }
                let pic = Rect::from_center_size(r.left_center() + Vec2::new(24.0, 0.0), Vec2::splat(36.0));
                put(ui, pic, &c.image, 96, false, if c.mono { mono() } else { Color32::WHITE });
                let pa = ui.painter().with_clip_rect(r);
                let sub = if pick.cat.is_empty() { dots(&[&c.cat, &c.sub]) } else { c.sub.clone() };
                pa.text(r.left_center() + Vec2::new(52.0, -9.0), Align2::LEFT_CENTER, &c.title, FontId::proportional(14.0), p.text);
                pa.text(r.left_center() + Vec2::new(52.0, 10.0), Align2::LEFT_CENTER, sub, FontId::proportional(11.5), p.muted);
                if resp.clicked() {
                    chosen = Some(c.value.clone());
                }
            }
        });
    });
    if let Some(v) = chosen {
        set_slot(&mut st.y, pick.slot, pick.i, &v);
        return true;
    }
    if !modal.should_close() {
        st.pick = Some(pick);
    }
    false
}

// ---------------------------------------------------------------- drawing

/// A bordered table: its cells, with the lines between them drawn.
fn table(ui: &mut egui::Ui, p: &Pal, cols: usize, rows: usize, height: f32, lw: f32) -> Vec<Rect> {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, p.muted);
    let (w, h) = ((r.width() - lw) / cols as f32, (r.height() - lw) / rows as f32);
    let cells: Vec<Rect> = (0..cols * rows).map(|i| Rect::from_min_size(r.min + Vec2::new(lw + (i % cols) as f32 * w, lw + (i / cols) as f32 * h), Vec2::new(w - lw, h - lw))).collect();
    for c in &cells {
        ui.painter().rect_filled(*c, 0.0, p.bg);
    }
    cells
}

/// Wrapped text of at most `rows` lines, from the top middle (`center`) or top left of `r`. Returns its height.
fn lines(ui: &egui::Ui, r: Rect, s: &str, size: f32, c: Color32, rows: usize, center: bool) -> f32 {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), FontId::proportional(size), c, r.width());
    job.wrap.max_rows = rows;
    job.halign = if center { egui::Align::Center } else { egui::Align::LEFT };
    let g = ui.painter().layout_job(job);
    let h = g.size().y;
    ui.painter().galley(if center { r.center_top() } else { r.min }, g, c);
    h
}

/// The mod card's outline from the plugin, drawn once into a picture.
fn empty_mod(ctx: &egui::Context) -> TextureHandle {
    let id = egui::Id::unique("warframe-empty-mod");
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    let t = ctx.load_texture("empty-mod", outline(include_str!("empty-mod.txt"), 512, 304), egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// Fill an SVG path (M, L, C and Z, in the 256 x 152 box the plugin uses) in white.
fn outline(path: &str, w: usize, h: usize) -> egui::ColorImage {
    let words: Vec<&str> = path.split_whitespace().collect();
    let k = w as f32 / 256.0;
    let mut edges: Vec<[Pos2; 2]> = Vec::new();
    let (mut start, mut at, mut i) = (Pos2::ZERO, Pos2::ZERO, 0);
    let point = |i: &mut usize| {
        // The numbers of a pair stand in two words; letters stick to the first.
        let n = |s: &str| s.trim_start_matches(|c: char| c.is_ascii_alphabetic()).parse::<f32>().unwrap_or(0.0);
        *i += 2;
        Pos2::new((n(words[*i - 2]) - 702.907) * k, (n(words[*i - 1]) - 531.135 - 52.0) * k)
    };
    while i < words.len() {
        match words[i].as_bytes()[0] {
            b'M' => {
                at = point(&mut i);
                start = at;
            }
            b'C' => {
                let (a, b, c, d) = (at, point(&mut i), point(&mut i), point(&mut i));
                for s in 1..=8 {
                    let t = s as f32 / 8.0;
                    let u = 1.0 - t;
                    let v = a.to_vec2() * (u * u * u) + b.to_vec2() * (3.0 * u * u * t) + c.to_vec2() * (3.0 * u * t * t) + d.to_vec2() * (t * t * t);
                    edges.push([at, v.to_pos2()]);
                    at = v.to_pos2();
                }
            }
            b'Z' => {
                edges.push([at, start]);
                at = start;
                i += 1;
            }
            _ => {
                let q = point(&mut i);
                edges.push([at, q]);
                at = q;
            }
        }
    }
    let mut px = vec![Color32::TRANSPARENT; w * h];
    for y in 0..h {
        let yy = y as f32 + 0.5;
        let mut hits: Vec<(f32, i32)> = edges.iter().filter(|[a, b]| (a.y <= yy) != (b.y <= yy)).map(|[a, b]| (a.x + (yy - a.y) / (b.y - a.y) * (b.x - a.x), if a.y < b.y { 1 } else { -1 })).collect();
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut wind = 0;
        for pair in hits.windows(2) {
            wind += pair[0].1;
            if wind != 0 {
                for x in (pair[0].0.round().max(0.0) as usize)..(pair[1].0.round().max(0.0) as usize).min(w) {
                    px[y * w + x] = Color32::WHITE;
                }
            }
        }
    }
    egui::ColorImage::new([w, h], px)
}

pub fn show(ui: &mut egui::Ui, p: &Pal, st: &mut State, can: bool, look: &Look, link: &mut Option<String>) -> bool {
    let w = ui.available_width();
    let fw = w / 0.948;
    // 1 % of the width, the unit all sizes of the grid are in.
    let u = w / 100.0;
    let small = (fw * 0.0135).max(11.0);
    let tab = |s: &str| ui.painter().layout_no_wrap(s.into(), bold(small), p.text).size().x + 2.0 * (fw * 0.014).max(8.0);
    let (build_w, stats_w) = (tab("Build"), tab("Stats & Notes"));
    let bh = (fw * 0.027).max(24.0);
    let mut hide: Option<&str> = None;
    let hidden: Vec<String> = st.y.list("hidden").iter().filter_map(|h| h.text().map(String::from)).collect();
    let mut changed = blocks::titles(ui, p, &mut st.y, can, [(fw * 0.033).max(16.0), (fw * 0.0165).max(11.0)], ["Build title", "Subtitle"], build_w + stats_w + bh + if look.edit { 2.0 * bh + 34.0 } else { 26.0 }, |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if look.edit {
            blocks::corner(ui, p, bh, &mut st.ask);
        }
        let more = icons::button(ui, "more-horizontal", "Show or hide sections", bh, p.muted, p.hover, false);
        egui::Popup::menu(&more).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            for (key, name) in SECTIONS {
                let mut on = !hidden.iter().any(|h| h == key);
                if ui.add_enabled(can, egui::Checkbox::new(&mut on, name)).clicked() {
                    hide = Some(key);
                }
            }
        });
        for (name, notes, tw) in [("Stats & Notes", true, stats_w), ("Build", false, build_w)] {
            if blocks::tool(ui, p, name, st.notes == notes, Vec2::new(tw, bh), small, false) {
                st.notes = notes;
                st.editing = false;
            }
        }
    });
    if let Some(k) = hide {
        let list = SECTIONS.iter().filter(|s| (s.0 == k) != hidden.iter().any(|h| h == s.0)).map(|s| Y::S(s.0.into())).collect();
        st.y.set("hidden", Y::L(list));
        changed = true;
    }
    ui.add_space(fw * 0.016);
    ui.spacing_mut().item_spacing.y = 0.0;
    let lw = (0.27 * u).max(1.0);
    if st.notes {
        return stats(ui, p, st, can, look, link, u, lw) | changed;
    }
    let top = ui.cursor().top();
    let g = Grid { p, u, lw, can, wiki: wiki() };
    changed |= g.show(ui, st, &hidden);
    st.height = ui.cursor().top() - top;
    if g.wiki.is_none() {
        ui.add_space(6.0);
        ui.label(RichText::new("No wiki data in this vault (the Obsidian Graphs plugin saves it as wiki-cache.json), so only names are shown.").size(12.0).color(p.muted));
    }
    picker(ui, p, st) | changed
}

struct Grid<'a> {
    p: &'a Pal,
    u: f32,
    lw: f32,
    can: bool,
    wiki: Option<Arc<Wiki>>,
}

impl Grid<'_> {
    fn show(&self, ui: &mut egui::Ui, st: &mut State, hidden: &[String]) -> bool {
        let (u, lw, p) = (self.u, self.lw, self.p);
        let mut changed = false;
        let mut shown = 0;
        for (section, gap_above) in [("top", 0.0), ("mods", 2.63), ("abilities", 3.46), ("shards", 2.63)] {
            if hidden.iter().any(|h| h == section) {
                continue;
            }
            if shown > 0 {
                ui.add_space(gap_above * u);
            }
            shown += 1;
            let card = 24.5 * u;
            let (cols, rows, height) = match section {
                "top" => (4, 1, card + 2.0 * lw),
                "mods" => (4, 2, 2.0 * card + 3.0 * lw),
                "abilities" => (4, 1, 17.24 * u),
                _ => (5, 1, 15.39 * u),
            };
            for (k, r) in table(ui, p, cols, rows, height, lw).into_iter().enumerate() {
                let (slot, i) = match (section, k) {
                    ("top", 0) => ("aura", 0),
                    ("top", 1) => ("exilus", 0),
                    ("top", _) => ("arcanes", k - 2),
                    (s, _) => (s, k),
                };
                changed |= self.cell(ui, st, r, slot, i);
            }
        }
        if shown == 0 {
            crate::graphs::empty(ui, p, "All sections are hidden. Use the ⋯ button to show them.");
        }
        changed
    }

    fn cell(&self, ui: &mut egui::Ui, st: &mut State, r: Rect, slot: &'static str, i: usize) -> bool {
        let (p, u) = (self.p, self.u);
        let name = match slot {
            "aura" | "exilus" => st.y.str(slot).unwrap_or("").to_string(),
            _ => st.y.items(slot)[i].text().unwrap_or("").to_string(),
        };
        let id = ui.scope_id().with(("slot", slot, i));
        let sense = if self.can { egui::Sense::click() } else { egui::Sense::hover() };
        let resp = ui.interact(r, id, sense);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, self.can, format!("{slot} {}: {}", i + 1, if name.is_empty() { "empty" } else { &name })));
        if resp.has_focus() || (self.can && resp.contains_pointer()) {
            ui.painter().rect_filled(r, 0.0, mix(p.bg, p.panel, 0.8));
        }
        if resp.has_focus() {
            ui.painter().rect_stroke(r, 0.0, Stroke::new(2.0, accent()), egui::StrokeKind::Inside);
        }
        let w = self.wiki.as_deref();
        let entry = w.and_then(|w| match slot {
            "arcanes" => find(&w.arcanes, &name),
            "abilities" => find(&w.abilities, &name),
            _ => find(&w.mods, &name),
        });
        // Until its picture is there, a card shows its name.
        let label = |sub: &str, c: Color32| {
            let at = Rect::from_center_size(r.center(), r.size() - Vec2::splat(2.0 * u));
            text(ui.painter(), at.center(), &name, (1.65 * u).max(10.0), p.text, 0.5, if sub.is_empty() { 0.5 } else { 1.0 }, at.width());
            if !sub.is_empty() {
                text(ui.painter(), at.center() + Vec2::new(0.0, 2.0), sub, (1.2 * u).max(9.0), c, 0.5, 0.0, at.width());
            }
        };
        if name.is_empty() {
            self.empty(ui, r, slot);
        } else if slot == "shards" {
            match shard(&name) {
                Some(s) => self.shard(ui, r, s),
                None => label("Not a shard", p.muted),
            }
        } else {
            match entry {
                None if w.is_some() => label("Not found in wiki data", Color32::from_rgb(230, 100, 100)),
                None => label("", p.faint),
                Some(e) => match slot {
                    "arcanes" => self.arcane(ui, r, e),
                    "abilities" => self.ability(ui, r, e, i, &st.y),
                    _ => {
                        if !put(ui, r.shrink(0.6 * u), &e.image, 512, false, Color32::WHITE) {
                            label("", p.faint);
                        }
                    }
                },
            }
        }
        if !self.can {
            return false;
        }
        if !name.is_empty() && resp.contains_pointer() {
            let x = Rect::from_min_size(r.right_top() + Vec2::new(-0.45 * u - 20.0, 0.45 * u), Vec2::splat(20.0));
            let clear = ui.interact(x, id.with("clear"), egui::Sense::click());
            clear.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Clear slot"));
            ui.painter().circle_filled(x.center(), 10.0, p.hover);
            icons::paint(ui.painter(), x.shrink(4.0), "x", if clear.hovered() { p.text } else { p.muted });
            if clear.clicked() {
                set_slot(&mut st.y, slot, i, "");
                return true;
            }
        }
        if let Some(w) = w.filter(|_| resp.clicked()) {
            st.pick = Some(Pick { slot, i, query: String::new(), cat: String::new(), items: Arc::new(choices(slot, i, &st.y, w)) });
        }
        false
    }

    fn empty(&self, ui: &egui::Ui, r: Rect, slot: &str) {
        let u = self.u;
        let (file, size) = match slot {
            "aura" => ("IconAura(xWhite).png", Vec2::splat(11.0)),
            "exilus" => ("Exilus(xWhite).png", Vec2::new(12.0, 8.0)),
            "arcanes" => ("IconArcane(xWhite).png", Vec2::splat(11.0)),
            "shards" => ("ArchonShard.png", Vec2::splat(10.5)),
            "mods" => {
                let at = Rect::from_center_size(r.center(), Vec2::new(14.0, 14.0 * 152.0 / 256.0) * u);
                ui.painter().image(empty_mod(ui.ctx()).id(), at, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), self.p.faint);
                return;
            }
            _ => ("", Vec2::ZERO),
        };
        let gray = slot == "shards";
        let tint = if gray { Color32::WHITE } else { mono() }.gamma_multiply(0.85);
        if !put(ui, Rect::from_center_size(r.center(), size * u), file, 256, gray, tint) {
            let label = match slot {
                "abilities" => "ABILITY",
                "arcanes" => "ARCANE",
                "shards" => "SHARD",
                "aura" => "AURA",
                _ => "EXILUS",
            };
            text(ui.painter(), r.center(), label, 3.95 * u * if gray { 0.8 } else { 1.0 }, self.p.text, 0.5, 0.5, r.width());
        }
    }

    fn arcane(&self, ui: &egui::Ui, r: Rect, e: &Entry) {
        let (p, u) = (self.p, self.u);
        let r = r.shrink2(Vec2::new(1.2, 0.9) * u);
        let (name, small) = ((1.9 * u).max(10.0), (1.3 * u).max(9.0));
        // Name and text are laid out first, so the picture above them can stay in the middle.
        let measure = |s: &str, size: f32, rows: usize| {
            let mut job = egui::text::LayoutJob::simple(s.to_string(), FontId::proportional(size), p.text, r.width());
            job.wrap.max_rows = rows;
            ui.painter().layout_job(job).size().y
        };
        let words = measure(&e.name, name, 2) + 0.35 * u + measure(&e.desc, small, 4);
        let pic = (r.height() - words - 0.5 * u).clamp(0.0, 11.5 * u);
        let top = r.center().y - (pic + 0.5 * u + words) / 2.0;
        put(ui, Rect::from_center_size(Pos2::new(r.center().x, top + pic / 2.0), Vec2::new(r.width() * 0.6, pic)), &e.image, 512, false, Color32::WHITE);
        let at = |y: f32| Rect::from_min_max(Pos2::new(r.left(), y), r.max);
        let y = top + pic + 0.5 * u;
        let h = lines(ui, at(y), &e.name, name, p.text, 2, true);
        lines(ui, at(y + h + 0.35 * u), &e.desc, small, p.muted, 4, true);
    }

    fn ability(&self, ui: &egui::Ui, r: Rect, e: &Entry, i: usize, y: &Y) {
        let (p, u) = (self.p, self.u);
        let own = self.wiki.as_ref().and_then(|w| own_abilities(y, w));
        let mine = e.frame != "Helminth" && own.is_none_or(|o| o.iter().any(|a| a.eq_ignore_ascii_case(&e.name)));
        let sub = match e.key.unwrap_or(i as u64 + 1) {
            _ if !mine => "Helminth".to_string(),
            1 => "1st Ability".into(),
            2 => "2nd Ability".into(),
            3 => "3rd Ability".into(),
            n => format!("{n}th Ability"),
        };
        let (name, small) = (3.0 * u, (1.2 * u).max(9.0));
        let (icon, total) = (8.2 * u, 8.2 * u + 0.5 * u + name * 1.2 + 0.4 * u + small * 1.2);
        let top = r.center().y - total / 2.0;
        put(ui, Rect::from_center_size(Pos2::new(r.center().x, top + icon / 2.0), Vec2::splat(icon)), &e.icon, 256, false, mono());
        let at = |y: f32| Rect::from_min_max(Pos2::new(r.left() + 0.9 * u, y), Pos2::new(r.right() - 0.9 * u, r.bottom()));
        lines(ui, at(top + icon + 0.5 * u), &e.name, name, p.text, 1, true);
        lines(ui, at(top + total - small * 1.2), &sub, small, p.text, 1, true);
    }

    fn shard(&self, ui: &egui::Ui, r: Rect, (tau, color, buff): (bool, &str, &str)) {
        let (p, u) = (self.p, self.u);
        let Some((_, name, tint)) = SHARDS.iter().find(|s| s.0 == color) else { return };
        ui.painter().rect_filled(Rect::from_min_size(r.min, Vec2::new(r.width(), (0.33 * u).max(2.0))), 0.0, *tint);
        put(ui, Rect::from_center_size(r.center(), Vec2::splat(8.5 * u)), &shard_image(color, tau), 256, false, Color32::WHITE.gamma_multiply(0.5));
        let inner = Rect::from_min_max(r.min + Vec2::new(1.05, 1.3) * u, r.max - Vec2::new(1.05, 1.0) * u);
        let head = lines(ui, inner, &format!("{}{name}", if tau { "Tauforged " } else { "" }), (1.75 * u).max(10.0), p.muted, 1, false);
        let size = match buff.chars().count() {
            0..=34 => (1.75 * u).max(10.0),
            35..=70 => (1.55 * u).max(9.0),
            71..=120 => (1.35 * u).max(9.0),
            _ => (1.2 * u).max(8.0),
        };
        let area = Rect::from_min_max(inner.min + Vec2::new(0.0, head + 0.2 * u), inner.max);
        let mut job = egui::text::LayoutJob::simple(buff.to_string(), FontId::proportional(size), p.text, area.width());
        job.wrap.max_rows = 7;
        let g = ui.painter().layout_job(job);
        let at = Pos2::new(area.left(), (area.center().y - g.size().y / 2.0).max(area.top()));
        // A dark edge keeps the text readable over the picture.
        for d in [Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, -1.0)] {
            ui.painter().galley_with_override_text_color(at + d, g.clone(), p.bg);
        }
        ui.painter().galley(at, g, p.text);
    }
}

/// The Stats & Notes pane, as high as the build so the note doesn't jump.
#[allow(clippy::too_many_arguments)]
fn stats(ui: &mut egui::Ui, p: &Pal, st: &mut State, can: bool, look: &Look, link: &mut Option<String>, u: f32, lw: f32) -> bool {
    let mut changed = false;
    let top = ui.cursor().top();
    for row in [&STATS[..5], &STATS[5..]] {
        let cells = table(ui, p, row.len(), 1, 12.0 * u, lw);
        for ((key, label), r) in row.iter().zip(cells) {
            lines(ui, r.shrink(1.1 * u), label, (1.5 * u).max(10.0), p.muted, 1, false);
            let size = (3.0 * u).max(13.0);
            let mut value = st.y.get("stats").and_then(|s| s.str(key)).unwrap_or("").to_string();
            let field = egui::TextEdit::singleline(&mut value).id(look.id.with(*key)).frame(egui::Frame::NONE).font(FontId::proportional(size)).text_color(p.text).interactive(can);
            let at = Rect::from_center_size(r.center() + Vec2::new(0.0, 0.8 * u), Vec2::new(r.width() - 2.0 * u, size * 1.4));
            let field = field.align(egui::Align2::CENTER_CENTER).hint_text("–").margin(egui::Margin::ZERO).desired_width(at.width());
            if ui.new_child(egui::UiBuilder::new().max_rect(at)).add(field).changed() {
                let mut all = st.y.get("stats").cloned().unwrap_or_default();
                *all.field(key) = value;
                st.y.set("stats", all);
                changed = true;
            }
        }
        ui.add_space(2.63 * u);
    }
    let pad = (1.1 * u).max(6.0).round();
    let rest = (st.height - (ui.cursor().top() - top) - 2.0 * pad - 2.0 * lw - 3.0 * u).max(120.0);
    egui::Frame::new().stroke(Stroke::new(lw, p.muted)).inner_margin(pad as i8).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Notes").size((1.5 * u).max(10.0)).color(p.muted));
        ui.add_space(0.6 * u);
        ui.spacing_mut().item_spacing.y = 4.0;
        changed |= blocks::notes(ui, p, st, can, look, link, rest);
    });
    // Like the plugin: typing ends when the cursor goes somewhere else.
    if st.editing && !st.focus && !ui.memory(|m| m.has_focus(look.id.with("notes"))) {
        st.editing = false;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shards_names_and_pictures() {
        assert_eq!(shard("Tauforged Crimson: +15% Ability Strength"), Some((true, "Crimson", "+15% Ability Strength")));
        assert_eq!(shard("blue: +150 Armor"), Some((false, "Azure", "+150 Armor")));
        assert_eq!(shard("Pink: x"), None);
        let buff = "Gain 1 (2) Max Health per enemy killed (with Blast). Max 300 (450) Health.";
        assert_eq!(shard_text(buff, false), "Gain 1 Max Health per enemy killed (with Blast). Max 300 Health.");
        assert_eq!(shard_text(buff, true), "Gain 2 Max Health per enemy killed (with Blast). Max 450 Health.");
        let img = outline(include_str!("empty-mod.txt"), 256, 152);
        let filled = img.pixels().iter().filter(|c| c.a() > 0).count();
        assert!((2000..30000).contains(&filled), "{filled}");
    }

    #[test]
    fn the_builds_warframe_is_found() {
        let w = read_wiki(&serde_json::json!({
            "abilities": [{"name": "Shuriken", "frame": "Ash", "key": 1}, {"name": "Nourish", "frame": "Grendel", "key": 2, "subsumable": true}, {"name": "Teleport", "frame": "Ash", "key": 3}],
            "frames": [{"name": "Ash", "abilities": ["Shuriken", "Teleport"]}, {"name": "Grendel", "abilities": ["Nourish"]}],
            "mods": [{"name": "Zeta", "cat": "Primary", "rarity": "Rare"}, {"name": "Alpha", "cat": "Warframe", "rarity": "Rare", "aura": false}],
        }));
        let mut y = Y::default();
        read(&yaml::parse("abilities:\n  - Shuriken\n  - Nourish\n  - Teleport").0, &mut y);
        assert_eq!(own_abilities(&y, &w).unwrap()[0], "Shuriken");
        assert_eq!(choices("abilities", 1, &y, &w)[0].title, "Teleport");
        assert_eq!(choices("mods", 0, &y, &w)[0].title, "Alpha");
        for i in 0..3 {
            set_slot(&mut y, "abilities", i, "");
        }
        assert!(own_abilities(&y, &w).is_none());
    }
}

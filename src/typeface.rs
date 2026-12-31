//! The computer's fonts by name, loaded the first time a text uses them.

use eframe::egui::{self, epaint::text as et, Color32, ColorImage, FontData, FontFamily, FontId, TextureHandle, Vec2};
use fontique::{Collection, CollectionOptions, FontStyle, FontWeight, FontWidth};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Clone, Copy, PartialEq)]
enum State {
    Wanted,
    /// Given to egui, which can use it from the next pass on.
    Loading(u64),
    Ready,
    Missing,
}

#[derive(Default)]
struct Fonts {
    system: Option<Collection>,
    names: Vec<String>,
    used: HashMap<(String, bool, bool), State>,
}

thread_local! {
    // egui panics on fonts it doesn't know, so what is ready belongs to the thread that draws the window.
    static FONTS: RefCell<Fonts> = RefCell::default();
}

fn key(name: &str, bold: bool, italic: bool) -> String {
    format!("font:{name}:{bold}:{italic}")
}

fn collection() -> Collection {
    Collection::new(CollectionOptions { shared: false, system_fonts: true })
}

/// How far the middle of a line is above its baseline, in ems.
pub fn middle(font: &FontData) -> f32 {
    middle_of(only(font.clone()).with_pixels_per_point(1.0).layout_no_wrap("x".into(), FontId::proportional(100.0), Color32::WHITE))
}

fn middle_of(g: std::sync::Arc<egui::Galley>) -> f32 {
    g.rows.first().and_then(|r| r.glyphs.first()).map_or(0.0, |x| (x.pos.y - g.size().y / 2.0) / 100.0)
}

fn data(c: &mut Collection, name: &str, bold: bool, italic: bool) -> Option<FontData> {
    let (weight, style) = (if bold { FontWeight::BOLD } else { FontWeight::NORMAL }, if italic { FontStyle::Italic } else { FontStyle::Normal });
    let info = c.family_by_name(name)?;
    let font = info.match_font(FontWidth::NORMAL, style, weight, false)?;
    let mut d = FontData::from_owned(font.load(None)?.as_ref().to_vec());
    d.index = font.index();
    Some(d)
}

/// Read what fonts there are (once; takes a moment).
fn system(f: &mut Fonts) -> &mut Collection {
    let Fonts { system, names, .. } = f;
    system.get_or_insert_with(|| {
        let mut c = collection();
        *names = c.family_names().filter(|n| !n.starts_with(['@', '.'])).map(String::from).collect();
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup();
        c
    })
}

/// All fonts of the computer.
pub fn names() -> Vec<String> {
    FONTS.with_borrow_mut(|f| {
        system(f);
        f.names.clone()
    })
}

/// Font `name`, or the app's own until it is loaded and when there is none.
pub fn family(name: &str, bold: bool, italic: bool) -> FontFamily {
    FONTS.with_borrow_mut(|f| {
        let state = *f.used.entry((name.into(), bold, italic)).or_insert(State::Wanted);
        if state == State::Ready { FontFamily::Name(key(name, bold, italic).into()) } else { crate::markdown::fam(bold, italic) }
    })
}

/// The same without the shift that puts it on one line with the app's own font: equations place each letter themselves.
pub fn exact(name: &str, bold: bool, italic: bool) -> FontFamily {
    family(&format!("={name}"), bold, italic)
}

/// How many fonts are ready: what was measured before another one was isn't right any more.
pub fn loaded() -> usize {
    FONTS.with_borrow(|f| f.used.values().filter(|s| **s == State::Ready).count())
}

/// Once per frame, before anything is drawn: load the fonts the last frame asked for.
pub fn load(ctx: &egui::Context) {
    FONTS.with_borrow_mut(|f| {
        let pass = ctx.cumulative_pass_nr();
        let open: Vec<_> = f.used.iter().filter(|u| matches!(u.1, State::Wanted | State::Loading(_))).map(|u| (u.0.clone(), *u.1)).collect();
        for ((name, bold, italic), state) in open {
            let new = match state {
                State::Loading(at) if pass > at => State::Ready,
                State::Wanted => {
                    match data(system(f), name.trim_start_matches('='), bold, italic) {
                        Some(mut d) => {
                            let id = key(&name, bold, italic);
                            let family = |priority| vec![et::InsertFontFamily { family: FontFamily::Name(id.as_str().into()), priority }];
                            if !name.starts_with('=') {
                                // egui centers fonts in a row; this puts their letters on one line instead.
                                let app = middle_of(ctx.fonts_mut(|v| v.layout_no_wrap("x".into(), FontId::proportional(100.0), Color32::WHITE)));
                                d.tweak.y_offset_factor = app - middle(&d);
                            }
                            let mut emoji = emoji_font();
                            emoji.tweak.y_offset_factor = d.tweak.y_offset_factor;
                            ctx.add_font(et::FontInsert::new(&id, d, family(et::FontPriority::Highest)));
                            // Then the app's emoji, not the system's.
                            ctx.add_font(et::FontInsert::new(&format!("{id}:emoji"), emoji, family(et::FontPriority::Lowest)));
                            State::Loading(pass)
                        }
                        None => State::Missing,
                    }
                }
                s => s,
            };
            ctx.request_repaint();
            f.used.insert((name, bold, italic), new);
        }
    });
}

/// The names of fonts, each drawn in its font, for the list of fonts. Made one by one in the background as they are asked for:
/// giving egui every font of the list would take gigabytes.
pub struct Previews {
    ask: Sender<String>,
    done: Receiver<(String, Option<ColorImage>)>,
    /// None: not ready, or the font has no letters for its own name.
    made: HashMap<String, Option<TextureHandle>>,
    scale: f32,
}

impl Previews {
    pub fn new(ctx: &egui::Context) -> Self {
        let (ask, asked) = channel::<String>();
        let (send, done) = channel();
        let (ctx, scale) = (ctx.clone(), ctx.pixels_per_point());
        std::thread::spawn(move || {
            let mut c = collection();
            let mut todo = Vec::new();
            loop {
                if todo.is_empty() {
                    let Ok(name) = asked.recv() else { return };
                    todo.push(name);
                }
                // The last one asked for is on the screen; earlier ones may have scrolled by.
                todo.extend(asked.try_iter());
                let name = todo.pop().unwrap();
                // A broken font file only costs its own preview.
                let img = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| preview(&mut c, &name, scale))).ok().flatten();
                if send.send((name, img)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Self { ask, done, made: HashMap::new(), scale }
    }

    /// The picture of `name` (white, to be tinted) and its size in points, once it is made.
    pub fn get(&mut self, ctx: &egui::Context, name: &str) -> Option<(egui::TextureId, Vec2)> {
        for (n, img) in self.done.try_iter() {
            let t = img.map(|i| ctx.load_texture(&n, i, egui::TextureOptions::LINEAR));
            self.made.insert(n, t);
        }
        if !self.made.contains_key(name) {
            let _ = self.ask.send(name.into());
            self.made.insert(name.into(), None);
        }
        self.made[name].as_ref().map(|t| (t.id(), t.resolution_vec2() / self.scale))
    }
}

fn preview(c: &mut Collection, name: &str, scale: f32) -> Option<ColorImage> {
    let mut fonts = only(data(c, name, false, false)?);
    fonts.with_pixels_per_point(scale).has_glyphs(&FontId::proportional(15.0), name).then(|| picture(&mut fonts, name, 15.0, scale))?.map(|p| p.0)
}

pub fn emoji_font() -> FontData {
    FontData::from_static(include_bytes!("emoji/twemoji.ttf"))
}

/// egui picks a font by the first character, so emoji like ♠️, ©️ or 1️⃣ would come from the text font, without color.
pub fn color_text_emoji(ctx: &egui::Context) {
    let fonts = std::sync::Mutex::new(only(emoji_font()));
    let draw = move |r: &et::GlyphRasterizerRequest<'_>| {
        // (The second character asks for color.)
        if r.cluster.chars().nth(1) != Some('\u{fe0f}') {
            return None;
        }
        let (image, offset_px, advance_px) = picture(&mut *fonts.lock().ok()?, r.cluster, r.font_size_px, 1.0)?;
        Some(et::RasterizedGlyph { bitmap: et::GlyphBitmap { image, offset_px, is_color: true }, advance_px })
    };
    ctx.set_glyph_rasterizers(vec![et::GlyphRasterizer::new("emoji", draw).with_priority(et::FontPriority::Highest)]);
}

/// A font on its own, away from the app's.
fn only(font: FontData) -> et::Fonts {
    let mut defs = egui::FontDefinitions::empty();
    defs.font_data.insert("f".into(), std::sync::Arc::new(font));
    for f in [FontFamily::Proportional, FontFamily::Monospace] {
        defs.families.insert(f, vec!["f".into()]);
    }
    et::Fonts::new(Default::default(), defs)
}

/// `text` as a picture, where its first letter goes from the pen, and how wide that letter is (both in pixels).
fn picture(fonts: &mut et::Fonts, text: &str, size: f32, scale: f32) -> Option<(ColorImage, Vec2, f32)> {
    let mut view = fonts.with_pixels_per_point(scale);
    let text = view.layout_no_wrap(text.into(), FontId::proportional(size), Color32::WHITE);
    let first = *text.rows.first()?.glyphs.iter().find(|g| !g.uv_rect.is_nothing())?;
    let atlas = view.image();
    // Each letter: where it goes and where it is in the atlas, in pixels.
    let glyphs = text.rows.iter().flat_map(|r| r.glyphs.iter().map(|g| (((r.pos.to_vec2() + g.pos.to_vec2() + g.uv_rect.offset) * scale).round(), g.uv_rect)));
    let glyphs: Vec<_> = glyphs.filter(|g| !g.1.is_nothing()).map(|(p, uv)| ([p.x as i32, p.y as i32], uv.min.map(i32::from), uv.max.map(i32::from))).collect();
    let low = |k: usize| glyphs.iter().map(|g| g.0[k]).min();
    let high = |k: usize| glyphs.iter().map(|g| g.0[k] + g.2[k] - g.1[k]).max();
    let (x0, y0) = (low(0)?, low(1)?);
    let mut out = ColorImage::filled([(high(0)? - x0).clamp(1, 2000) as usize, (high(1)? - y0).clamp(1, 200) as usize], Color32::TRANSPARENT);
    for (at, min, max) in glyphs {
        for y in min[1]..max[1] {
            for x in min[0]..max[0] {
                let (to_x, to_y) = ((at[0] - x0 + x - min[0]) as usize, (at[1] - y0 + y - min[1]) as usize);
                let c = atlas[(x as usize, y as usize)];
                if to_x < out.width() && to_y < out.height() && c.a() > out[(to_x, to_y)].a() {
                    out[(to_x, to_y)] = c;
                }
            }
        }
    }
    Some((out, (first.uv_rect.offset * scale).round(), first.advance_width * scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_show_their_name_in_their_own_letters() {
        let mut c = collection();
        // (Only where these are installed.)
        for name in ["Arial", "Times New Roman"] {
            let Some(img) = preview(&mut c, name, 1.0) else { continue };
            assert!(img.width() > 20 && (8..30).contains(&img.height()), "{name} {:?}", img.resolution());
            assert!(img.pixels().iter().filter(|p| p.a() > 128).count() > 40);
        }
        assert!(preview(&mut c, "no such font", 1.0).is_none());
    }
}

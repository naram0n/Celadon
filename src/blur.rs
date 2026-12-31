//! The safety blur: a smeared picture of the window is drawn in place of the app, until the mouse moves or a key is pressed.

use crate::*;

/// Strength in points: far wider than a letter, headings included.
const CELL: f32 = 10.0;
const SIGMA: f32 = 3.0;
/// The hand is still on the mouse right after the click that blurs.
const SETTLE: f64 = 0.75;

#[derive(Default)]
pub struct Blur {
    /// The blurred picture, while it covers the window.
    cover: Arc<Mutex<Option<egui::TextureHandle>>>,
    /// When it came up and where the mouse rests.
    rest: Option<(f64, Option<Pos2>)>,
}

/// `img` shrunk to one pixel per `cell` and blurred. Drawing it large again smooths the rest.
fn smear(img: &egui::ColorImage, cell: f32) -> egui::ColorImage {
    let [w, h] = img.resolution();
    let rgb = img.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
    let small = |n: usize| (n as f32 / cell).ceil().max(1.0) as u32;
    let full = image::RgbImage::from_raw(w as u32, h as u32, rgb).unwrap();
    let out = image::imageops::blur(&image::imageops::thumbnail(&full, small(w), small(h)), SIGMA);
    egui::ColorImage::from_rgb([out.width() as usize, out.height() as usize], &out)
}

impl App {
    pub fn blur_screen(&mut self, ctx: &egui::Context) {
        let (cover, ctx2, cell) = (self.blur.cover.clone(), ctx.clone(), CELL * ctx.pixels_per_point());
        ctx.request_screenshot(move |img| {
            // A window without a size (minimized) has nothing to hide.
            if !img.pixels().is_empty() {
                *cover.lock().unwrap() = Some(ctx2.load_texture("blur", smear(&img, cell), egui::TextureOptions::LINEAR));
                ctx2.request_repaint();
            }
        });
    }

    /// Draws the blur if it is up. The app is not drawn then, so the key that ends it can't reach a note.
    pub fn blurred(&mut self, ui: &egui::Ui) -> bool {
        let Some(cover) = self.blur.cover.lock().unwrap().clone() else { return false };
        let ctx = ui.ctx();
        ui.painter().image(cover.id(), ctx.content_rect(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        let (now, at, clicked, key) = ctx.input(|i| {
            // Ctrl+C, X and V come as events of their own.
            let key = |e: &egui::Event| matches!(e, egui::Event::Key { pressed: true, repeat: false, .. } | egui::Event::Text(_) | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_));
            (i.time, i.pointer.latest_pos(), i.pointer.any_pressed(), i.events.iter().any(key))
        });
        let (since, rest) = *self.blur.rest.get_or_insert((now, at));
        let settling = now - since < SETTLE;
        if settling {
            self.blur.rest = Some((since, at));
        }
        let moved = at.is_some_and(|a| rest.is_none_or(|r| a.distance(r) > 4.0));
        if key || (!settling && (moved || clicked)) {
            self.blur = Blur::default();
            // Typing goes on where it was.
            self.type_on = self.editing || self.live.is_some();
            ctx.request_repaint();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_hides_text_and_leaves_the_note_alone() {
        // Black and white stripes as wide as a big heading's strokes come out as one gray.
        let stripes = egui::ColorImage::new([400, 200], (0..400 * 200).map(|k| if k % 400 / 8 % 2 == 0 { Color32::BLACK } else { Color32::WHITE }).collect());
        let out = smear(&stripes, CELL);
        // (Not at the border, where the last column counts more.)
        let (lo, hi) = out.pixels()[10 * 40 + 10..10 * 40 + 30].iter().fold((255, 0), |(lo, hi), c| (lo.min(c.r()), hi.max(c.r())));
        assert!(hi - lo < 40, "stripes still show: {lo} to {hi}");

        let ctx = egui::Context::default();
        fonts(&ctx);
        let mut app = App::new(Some(PathBuf::from("unused.png")));
        let clock = std::cell::Cell::new(0.0);
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            clock.set(clock.get() + 0.1);
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 860.0)));
            ctx.run_ui(egui::RawInput { screen_rect, events, time: Some(clock.get()), ..Default::default() }, |ui| app.draw(ui)).textures_delta.clear();
        };
        let up = |app: &App| app.blur.cover.lock().unwrap().is_some();
        // (What the answer to the screenshot request does.)
        let cover = |app: &App| *app.blur.cover.lock().unwrap() = Some(ctx.load_texture("blur", smear(&stripes, CELL), egui::TextureOptions::LINEAR));
        let mouse = |x| egui::Event::PointerMoved(Pos2::new(x, 400.0));
        let i = app.vault.create("Secret", "one").unwrap();
        app.select(Some(i), false);
        app.focus_note = true;
        for _ in 0..3 {
            frame(&mut app, vec![mouse(700.0)]);
        }

        // A key ends it at once and is not typed; the next one is.
        cover(&app);
        frame(&mut app, vec![]);
        assert!(up(&app));
        let x = egui::Event::Key { key: egui::Key::X, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        frame(&mut app, vec![x, egui::Event::Text("x".into())]);
        assert!(!up(&app));
        assert_eq!(app.vault.notes[i].text, "one");
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        frame(&mut app, vec![egui::Event::Text("y".into())]);
        assert_eq!(app.vault.notes[i].text, "oney");

        // The mouse ends it too, but not while the hand still leaves it, nor by a tremble.
        cover(&app);
        frame(&mut app, vec![mouse(700.0)]);
        frame(&mut app, vec![mouse(720.0)]);
        assert!(up(&app));
        for _ in 0..10 {
            frame(&mut app, vec![]);
        }
        frame(&mut app, vec![mouse(722.0)]);
        assert!(up(&app));
        frame(&mut app, vec![mouse(740.0)]);
        assert!(!up(&app));
    }
}

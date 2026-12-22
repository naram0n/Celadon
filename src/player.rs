//! YouTube videos that play inside a note. On Windows the player is a small Edge window (WebView2, part of Windows) laid over
//! the note where the video's picture is; elsewhere a video opens in the browser.

use crate::*;

/// The id in the address of a YouTube video.
pub fn youtube(url: &str) -> Option<String> {
    let rest = url.trim().strip_prefix("https://").or(url.trim().strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/')?;
    let id = match host.trim_start_matches("www.").trim_start_matches("m.").trim_start_matches("music.") {
        "youtu.be" => path,
        "youtube.com" | "youtube-nocookie.com" => match path.split_once('/') {
            Some(("shorts" | "embed" | "live", id)) => id,
            _ => path.strip_prefix("watch?")?.split('&').find_map(|q| q.strip_prefix("v="))?,
        },
        _ => return None,
    };
    let id = id.split(['?', '&', '#', '/']).next()?;
    (id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))).then(|| id.to_string())
}

#[derive(Default)]
pub struct Player {
    /// The note and the id of the video that plays in it.
    pub playing: Option<(String, String)>,
    /// Where the video is on the screen in this frame, and the part of that the note shows.
    pub at: Option<(Rect, Rect)>,
    #[cfg(windows)]
    window: Option<edge::Window>,
}

#[cfg(not(windows))]
impl Player {
    /// Opens the video in the browser.
    pub fn place(&mut self, ctx: &egui::Context, _frame: &eframe::Frame) {
        if let Some((_, id)) = self.playing.take() {
            ctx.open_url(egui::OpenUrl::new_tab(format!("https://www.youtube.com/watch?v={id}")));
        }
    }
}

#[cfg(windows)]
mod edge {
    use super::*;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
    use wry::dpi::{PhysicalPosition, PhysicalSize};
    use wry::{NewWindowResponse, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

    /// The address the page around the video has. Nothing is served there: `open` answers it.
    const PAGE: &str = "https://note.localhost/";

    pub struct Window {
        view: WebView,
        id: String,
        /// Its place and visible part in pixels when last set; None = hidden.
        shown: Option<([i32; 4], [i32; 4])>,
    }

    impl Player {
        /// Lays the player over the video's picture, after everything else is drawn. Out of sight it keeps playing.
        pub fn place(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
            let at = self.at.take();
            let Some((_, id)) = &self.playing else {
                self.window = None;
                return;
            };
            if self.window.as_ref().is_none_or(|w| w.id != *id) {
                self.window = None;
                let Some((rect, _)) = at else { return };
                match open(ctx, frame, id, pixels(ctx, rect)) {
                    Ok(view) => self.window = Some(Window { view, id: id.clone(), shown: None }),
                    // No WebView2 on this computer.
                    Err(_) => {
                        ctx.open_url(egui::OpenUrl::new_tab(format!("https://www.youtube.com/watch?v={id}")));
                        self.playing = None;
                        return;
                    }
                }
            }
            let Some(w) = &mut self.window else { return };
            // It covers all that egui draws, so it makes way for menus and windows.
            let status = egui::Id::unique("status");
            let covered = |r: Rect| ctx.memory(|m| m.areas().visible_layer_ids().iter().any(|l| l.id != status && !matches!(l.order, egui::Order::Background | egui::Order::Tooltip) && m.area_rect(l.id).is_some_and(|a| a.intersects(r))));
            // (The word counter only takes the video's lower edge.)
            let bar = ctx.memory(|m| m.area_rect(status)).filter(|_| ctx.memory(|m| m.areas().visible_layer_ids().iter().any(|l| l.id == status)));
            let at = at.map(|(all, part)| (all, bar.filter(|b| b.intersects(part)).map_or(part, |b| part.with_max_y(b.top()))));
            let want = at.filter(|(_, part)| part.is_positive() && !covered(*part)).map(|(all, part)| (pixels(ctx, all), pixels(ctx, part)));
            if want != w.shown {
                if let Some((all, part)) = want {
                    let _ = w.view.set_bounds(bounds(all));
                    unsafe {
                        // Only the part inside the note's page. (Windows owns the region from here.)
                        let mut hwnd = HWND::default();
                        if w.view.controller().ParentWindow(&mut hwnd).is_ok() {
                            SetWindowRgn(hwnd, Some(CreateRectRgn(part[0] - all[0], part[1] - all[1], part[2] - all[0], part[3] - all[1])), true);
                        }
                    }
                }
                if want.is_some() != w.shown.is_some() {
                    let _ = w.view.set_visible(want.is_some());
                }
                w.shown = want;
            }
            // A click beside the video: keys go to the app again.
            if ctx.input(|i| i.pointer.any_pressed()) {
                let _ = w.view.focus_parent();
            }
        }
    }

    /// Left, top, right and bottom in pixels of the screen.
    fn pixels(ctx: &egui::Context, r: Rect) -> [i32; 4] {
        [r.left(), r.top(), r.right(), r.bottom()].map(|v| (v * ctx.pixels_per_point()).round() as i32)
    }

    fn bounds([l, t, r, b]: [i32; 4]) -> wry::Rect {
        wry::Rect { position: PhysicalPosition::new(l, t).into(), size: PhysicalSize::new(r - l, b - t).into() }
    }

    fn open(ctx: &egui::Context, frame: &eframe::Frame, id: &str, at: [i32; 4]) -> wry::Result<WebView> {
        // Its files go beside the settings, not beside the program.
        let mut files = wry::WebContext::new(settings::app_dir().map(|d| d.join("webview")));
        // YouTube only plays inside a page with an address (else: "Error 153").
        let page = format!(
            "<!doctype html><meta name=referrer content=strict-origin-when-cross-origin><style>*{{margin:0;border:0;width:100%;height:100%;overflow:hidden;background:#000}}</style>\
             <iframe src='https://www.youtube-nocookie.com/embed/{id}?autoplay=1' allow='autoplay; encrypted-media; fullscreen' allowfullscreen></iframe>"
        );
        let browser = {
            let ctx = ctx.clone();
            move |url: String| {
                if url.starts_with("https://") {
                    ctx.open_url(egui::OpenUrl::new_tab(url));
                    ctx.request_repaint();
                }
            }
        };
        let leave = browser.clone();
        WebViewBuilder::new_with_web_context(&mut files)
            .with_https_scheme(true)
            .with_custom_protocol("note".into(), move |_, _| wry::http::Response::builder().header("Content-Type", "text/html").body(page.clone().into_bytes().into()).unwrap())
            .with_url("note://localhost/")
            .with_bounds(bounds(at))
            .with_visible(false)
            .with_background_color((0, 0, 0, 255))
            // Only the player runs in here; links open in the browser.
            .with_navigation_handler(move |url| {
                let ok = url.starts_with(PAGE) || url.starts_with("note:");
                if !ok {
                    leave(url);
                }
                ok
            })
            .with_new_window_req_handler(move |url, _| {
                browser(url);
                NewWindowResponse::Deny
            })
            .build_as_child(frame)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_the_video() {
        let id = |u| super::youtube(u);
        for u in ["https://youtu.be/FDyloAv3LO8?si=YSj", "https://www.youtube.com/watch?v=FDyloAv3LO8", "http://m.youtube.com/watch?t=3&v=FDyloAv3LO8&x=1", "https://www.youtube.com/shorts/FDyloAv3LO8", "https://youtube.com/embed/FDyloAv3LO8?a"] {
            assert_eq!(id(u).as_deref(), Some("FDyloAv3LO8"), "{u}");
        }
        for u in ["", "https://www.youtube.com/watch?v=", "https://youtu.be/../../abcde", "https://evil.com/watch?v=FDyloAv3LO8", "https://www.youtube.com/@name", "https://youtu.be/short"] {
            assert_eq!(id(u), None, "{u}");
        }
    }
}

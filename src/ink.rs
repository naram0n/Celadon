//! Draw an equation: strokes go to the maths recogniser that comes with Windows, which works offline, and come back as LaTeX.

use crate::*;
use std::sync::mpsc::{Receiver, Sender};

pub type Strokes = Vec<Vec<Pos2>>;

/// The recogniser, on a thread of its own because each drawing takes it a moment.
pub struct Reader {
    ask: Sender<Strokes>,
    answers: Receiver<Result<String, String>>,
}

impl Reader {
    pub fn start(ctx: &egui::Context) -> Self {
        let (ask, drawings) = std::sync::mpsc::channel();
        let (tell, answers) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tell = |a| {
                let open = tell.send(a).is_ok();
                ctx.request_repaint();
                open
            };
            if let Err(e) = windows_ink::serve(drawings, &tell) {
                tell(Err(e));
            }
        });
        Self { ask, answers }
    }

    pub fn read(&self, s: Strokes) {
        let _ = self.ask.send(s);
    }

    /// LaTeX for the newest drawing, once it is there.
    pub fn answer(&self) -> Option<Result<String, String>> {
        self.answers.try_iter().last()
    }
}

/// The drawing window.
#[derive(Default)]
pub struct Board {
    /// Points from the paper's top left corner.
    strokes: Strokes,
    /// The last one is still being drawn.
    drawing: bool,
    /// Drawn or rubbed out since the last reading.
    changed: Option<Instant>,
    reading: bool,
    latex: String,
    error: String,
    own_line: bool,
    /// Height of what is under the paper, from the last frame.
    below: f32,
}

/// How long after the last stroke the drawing is read.
const PAUSE: Duration = Duration::from_millis(450);

impl App {
    pub fn board_window(&mut self, ctx: &egui::Context) {
        let Some(mut b) = self.board.take() else { return };
        let p = pal();
        let (mut open, mut insert) = (true, false);
        egui::Window::new("Draw an equation").open(&mut open).collapsible(false).default_size([fit(ctx, 640.0), 430.0]).min_size([fit(ctx, 420.0), 340.0]).default_pos(ctx.content_rect().center() - Vec2::new(320.0, 220.0)).show(ctx, |ui| {
            let height = (ui.available_height() - if b.below > 0.0 { b.below } else { 190.0 }).max(140.0);
            let (resp, paint) = ui.allocate_painter(Vec2::new(ui.available_width(), height), egui::Sense::click_and_drag());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Paper to draw an equation on"));
            let paper = resp.rect;
            paint.rect(paper, 6.0, p.bg, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
            b.draw(ui, &resp);
            for s in &b.strokes {
                let pts: Vec<Pos2> = s.iter().map(|q| paper.min + q.to_vec2()).collect();
                match pts[..] {
                    [one] => _ = paint.circle_filled(one, 2.0, p.text),
                    _ => _ = paint.add(egui::Shape::line(pts, Stroke::new(2.6, p.text))),
                }
            }
            if b.strokes.is_empty() {
                paint.text(paper.center(), egui::Align2::CENTER_CENTER, "Draw here. The right mouse button rubs out.", FontId::proportional(15.0), p.faint);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let mut undo = ui.add_enabled(!b.strokes.is_empty(), egui::Button::new("Undo stroke")).clicked();
                undo |= ui.memory(|m| m.focused().is_none()) && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z));
                if undo && b.strokes.pop().is_some() {
                    b.drawing = false; // it may have been the one still being drawn
                    b.changed = Some(Instant::now());
                }
                if ui.add_enabled(!b.strokes.is_empty(), egui::Button::new("Clear")).clicked() {
                    b = Board { own_line: b.own_line, below: b.below, ..Default::default() };
                }
                if b.reading || b.changed.is_some() {
                    ui.label(RichText::new("Reading…").color(p.faint));
                }
            });
            // What was understood, so a mistake shows at once.
            egui::Frame::new().fill(p.panel).corner_radius(6.0).inner_margin(6.0).show(ui, |ui| {
                ui.set_min_size(Vec2::new(ui.available_width(), 52.0));
                if !b.error.is_empty() {
                    ui.label(RichText::new(&b.error).color(Color32::from_rgb(230, 100, 100)));
                } else if !b.latex.is_empty() {
                    egui::ScrollArea::vertical().max_height(110.0).show(ui, |ui| ui.vertical_centered(|ui| math::show(ui, &b.latex, 22.0, b.own_line, pal().text)));
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("LaTeX").color(p.muted));
                ui.add(egui::TextEdit::singleline(&mut b.latex).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
            });
            ui.horizontal(|ui| {
                ui.radio_value(&mut b.own_line, false, "In the text");
                ui.radio_value(&mut b.own_line, true, "On its own line");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ready = !b.latex.trim().is_empty() && !b.reading && b.changed.is_none();
                    insert = ui.add_enabled(ready, egui::Button::new(RichText::new("Insert").color(Color32::WHITE)).fill(accent()).min_size(Vec2::new(90.0, 28.0))).clicked();
                });
            });
            b.below = ui.min_rect().bottom() - paper.bottom();
        });
        self.read_board(ctx, &mut b);
        if insert {
            self.insert_equation(ctx, b.latex.trim(), b.own_line);
        } else if open {
            self.board = Some(b);
        }
    }

    fn read_board(&mut self, ctx: &egui::Context, b: &mut Board) {
        if let Some(t) = b.changed.filter(|_| !b.drawing) {
            if t.elapsed() < PAUSE {
                ctx.request_repaint_after(PAUSE - t.elapsed());
            } else {
                b.changed = None;
                b.reading = !b.strokes.is_empty();
                if b.reading {
                    self.ink_reader.get_or_insert_with(|| Reader::start(ctx)).read(b.strokes.clone());
                } else {
                    (b.latex, b.error) = Default::default();
                }
            }
        }
        if let Some(a) = self.ink_reader.as_ref().and_then(Reader::answer).filter(|_| b.reading && b.changed.is_none()) {
            b.reading = false;
            match a {
                Ok(l) => (b.latex, b.error) = (l, String::new()),
                Err(e) => b.error = e,
            }
        }
    }

    pub fn insert_equation(&mut self, ctx: &egui::Context, latex: &str, own_line: bool) {
        if own_line {
            // After the line the cursor is in, not in the middle of its words.
            let gap = if self.go_to_line_end(ctx) { "" } else { "\n" };
            self.edit(ctx, &format!("text:{gap}$$\n{latex}\n$$"));
        } else {
            self.edit(ctx, &format!("text:${latex}$"));
        }
        // Show it as an equation right away.
        self.live = None;
    }
}

impl Board {
    /// Points of each stroke.
    #[cfg(test)]
    pub fn drawn(&self) -> Vec<usize> {
        self.strokes.iter().map(Vec::len).collect()
    }

    fn draw(&mut self, ui: &egui::Ui, resp: &egui::Response) {
        let paper = resp.rect;
        let (left, right, pressed, moves, at) = ui.input(|i| {
            // Every place the mouse was in this frame, for smooth curves.
            let moves: Vec<Pos2> = i.events.iter().filter_map(|e| if let egui::Event::PointerMoved(p) = e { Some(*p) } else { None }).collect();
            (i.pointer.primary_down(), i.pointer.secondary_down(), i.pointer.primary_pressed(), moves, i.pointer.interact_pos())
        });
        let Some(at) = at else { return };
        let on = |q: Pos2| (paper.shrink(2.0).clamp(q) - paper.min).to_pos2();
        if resp.is_pointer_button_down_on() && pressed {
            self.strokes.push(vec![on(at)]);
            self.drawing = true;
        } else if self.drawing {
            let s = self.strokes.last_mut().unwrap();
            for q in moves.into_iter().map(on) {
                if s.last().is_none_or(|l| l.distance(q) > 0.7) {
                    s.push(q);
                }
            }
        }
        if self.drawing && !left {
            self.drawing = false;
            self.changed = Some(Instant::now());
        }
        if right && !self.drawing && paper.contains(at) && resp.is_pointer_button_down_on() {
            let n = self.strokes.len();
            self.strokes.retain(|s| s.iter().all(|q| q.distance(on(at)) > 9.0));
            if self.strokes.len() < n {
                self.changed = Some(Instant::now());
            }
        }
    }
}

#[cfg(not(windows))]
mod windows_ink {
    use super::*;

    pub fn serve(_: Receiver<Strokes>, _: &dyn Fn(Result<String, String>) -> bool) -> Result<(), String> {
        Err("Reading drawn equations needs Windows. You can type LaTeX below.".into())
    }
}

#[cfg(windows)]
mod windows_ink {
    use super::*;
    use std::sync::mpsc::RecvTimeoutError;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use windows::core::{implement, Interface, Result as Win, GUID, PCWSTR};
    use windows::Win32::Foundation::{E_NOTIMPL, HWND, LPARAM};
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::System::Variant::{InitVariantFromInt32Array, VARIANT, VT_BSTR};
    use windows::Win32::UI::Accessibility::*;
    use windows::Win32::UI::TabletPC::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// Receives the recogniser's events; the one numbered 0 brings the MathML.
    #[implement(_IMathInputControlEvents)]
    struct Events(Arc<Mutex<Option<String>>>);

    impl _IMathInputControlEvents_Impl for Events_Impl {}

    impl IDispatch_Impl for Events_Impl {
        fn GetTypeInfoCount(&self) -> Win<u32> {
            Ok(0)
        }
        fn GetTypeInfo(&self, _: u32, _: u32) -> Win<ITypeInfo> {
            Err(E_NOTIMPL.into())
        }
        fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Win<()> {
            Err(E_NOTIMPL.into())
        }
        fn Invoke(&self, id: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, params: *const DISPPARAMS, _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> Win<()> {
            if let (0, Some(p)) = (id, unsafe { params.as_ref() }) {
                if p.cArgs == 1 {
                    *self.0.lock().unwrap() = unsafe { p.rgvarg.as_ref().map(|v| &v.Anonymous.Anonymous).filter(|v| v.vt == VT_BSTR).map(|v| v.Anonymous.bstrVal.to_string()) };
                }
            }
            Ok(())
        }
    }

    fn pump() {
        let mut m = MSG::default();
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }

    unsafe extern "system" fn find_window(h: HWND, found: LPARAM) -> windows::core::BOOL {
        let mut name = [0u16; 64];
        let n = unsafe { GetClassNameW(h, &mut name) } as usize;
        if String::from_utf16_lossy(&name[..n]) == "MathInput_Window" {
            unsafe { *(found.0 as *mut HWND) = h };
        }
        true.into()
    }

    /// Windows only offers its recogniser as a panel with an Insert button. It stays off the screen; the drawing goes in and
    /// the button is pressed for the person.
    pub fn serve(drawings: Receiver<Strokes>, tell: &dyn Fn(Result<String, String>) -> bool) -> Result<(), String> {
        let missing = |e: windows::core::Error| format!("Windows' handwriting recogniser for maths can't be started ({}). In Windows Settings, search for Optional features and add \"Math Recognizer\".", e.message());
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().map_err(missing)?;
            let panel: IMathInputControl = CoCreateInstance(&MathInputControl, None, CLSCTX_ALL).map_err(missing)?;
            let got = Arc::new(Mutex::new(None));
            let sink: _IMathInputControlEvents = Events(got.clone()).into();
            let point = panel.cast::<IConnectionPointContainer>().and_then(|c| c.FindConnectionPoint(&_IMathInputControlEvents::IID)).map_err(missing)?;
            point.Advise(&sink).map_err(missing)?;
            panel.SetPosition(-31000, -31000, -30000, -30400).map_err(missing)?;
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(missing)?;
            let button = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)).map_err(missing)?;
            loop {
                pump();
                let mut strokes = match drawings.recv_timeout(Duration::from_millis(30)) {
                    Ok(s) => s,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                strokes = drawings.try_iter().last().unwrap_or(strokes);
                let latex = (|| -> Win<Option<String>> {
                    let ink: IInkDisp = CoCreateInstance(&InkDisp, None, CLSCTX_ALL)?;
                    for s in &strokes {
                        // Ink is measured in hundredths of a millimetre.
                        let pts: Vec<i32> = s.iter().flat_map(|p| [(p.x * 26.46) as i32, (p.y * 26.46) as i32]).collect();
                        ink.CreateStroke(&InitVariantFromInt32Array(&pts)?, &VARIANT::default())?;
                    }
                    panel.Clear()?;
                    panel.Show()?;
                    panel.LoadInk(&ink)?;
                    pump();
                    *got.lock().unwrap() = None;
                    let mut window = HWND::default();
                    let _ = EnumThreadWindows(GetCurrentThreadId(), Some(find_window), LPARAM(&mut window as *mut HWND as isize));
                    // The first button is Insert, whatever language Windows is in.
                    let insert: IUIAutomationInvokePattern = uia.ElementFromHandle(window)?.FindFirst(TreeScope_Descendants, &button)?.GetCurrentPatternAs(UIA_InvokePatternId)?;
                    let start = Instant::now();
                    let mut pressed = Instant::now() - Duration::from_secs(1);
                    while got.lock().unwrap().is_none() && start.elapsed() < Duration::from_secs(4) {
                        if pressed.elapsed() > Duration::from_millis(250) {
                            insert.Invoke()?;
                            pressed = Instant::now();
                        }
                        pump();
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    panel.Hide()?;
                    let xml = got.lock().unwrap().take();
                    Ok(xml)
                })();
                let answer = match latex {
                    Ok(Some(x)) => Ok(crate::math::from_mathml(&x)),
                    Ok(None) => Err("Windows didn't answer. Draw a bit more, or undo the last stroke.".into()),
                    Err(e) => Err(format!("Windows couldn't read that: {}", e.message())),
                };
                if !tell(answer) {
                    break;
                }
            }
            let _ = panel.Hide();
        }
        Ok(())
    }

}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Asks the real recogniser, so it needs a desktop: `cargo test reads_drawings -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn reads_drawings() {
        use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
        let line = |pts: &[(f32, f32)]| -> Vec<Pos2> { pts.windows(2).flat_map(|w| (0..12).map(move |k| Pos2::new(w[0].0, w[0].1).lerp(Pos2::new(w[1].0, w[1].1), k as f32 / 12.0))).collect() };
        let x = |a: f32, b: f32| vec![line(&[(a, b), (a + 26.0, b + 38.0)]), line(&[(a + 26.0, b), (a, b + 38.0)])];
        let two = |a: f32, b: f32| line(&[(a, b + 6.0), (a + 5.0, b), (a + 11.0, b + 4.0), (a + 9.0, b + 11.0), (a, b + 22.0), (a + 15.0, b + 22.0)]);
        let mut all = x(40.0, 80.0);
        all.push(two(72.0, 55.0));
        let r = Reader::start(&egui::Context::default());
        let front = unsafe { GetForegroundWindow() };
        let ask = |s: &Strokes| {
            let t = std::time::Instant::now();
            r.read(s.clone());
            let a = r.answers.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
            println!("{a:?} in {:?}", t.elapsed());
            assert_eq!(unsafe { GetForegroundWindow() }, front, "the hidden panel took the keyboard");
            a.unwrap()
        };
        assert_eq!(ask(&all), "x^2");
        all.push(line(&[(105.0, 100.0), (135.0, 100.0)]));
        all.push(line(&[(120.0, 85.0), (120.0, 115.0)]));
        all.push(line(&[(170.0, 50.0), (170.0, 88.0)]));
        all.push(line(&[(150.0, 100.0), (192.0, 100.0)]));
        all.push(two(163.0, 112.0));
        assert_eq!(ask(&all), "x^2 + \\frac{1}{2}");
        assert_eq!(ask(&x(40.0, 80.0)), "x");
    }
}

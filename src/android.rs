//! Android: where the app starts there, and what it asks of `MainActivity` (android/java), which has the keyboard, the
//! clipboard and the pickers.

use crate::*;
use eframe::egui::{Event, Key, Modifiers};
use jni::objects::{JByteArray, JClass, JObject, JObjectArray, JString, JValue, JValueOwned};
use jni::{JNIEnv, JavaVM};
use std::sync::OnceLock;
use winit::platform::android::activity::AndroidApp;

/// Shared storage, where other apps see the files too.
pub const DOCUMENTS: &str = "/storage/emulated/0/Documents";

static APP: OnceLock<AndroidApp> = OnceLock::new();
static CTX: OnceLock<egui::Context> = OnceLock::new();
/// What was typed since the last frame.
static TYPED: Mutex<Vec<Event>> = Mutex::new(Vec::new());
/// What `MainActivity.insets` said last.
static INSETS: Mutex<[i32; 4]> = Mutex::new([0; 4]);
static TAPPED: AtomicBool = AtomicBool::new(false);
static KEYBOARD: AtomicBool = AtomicBool::new(false);

#[no_mangle]
fn android_main(app: AndroidApp) {
    let dir = app.internal_data_path().expect("every app has a folder of its own");
    std::env::set_var("HOME", &dir); // settings and downloaded pictures go there
    let _ = APP.set(app.clone());
    let options = eframe::NativeOptions { android_app: Some(app), persist_window: false, persistence_path: Some(dir.join("window.ron")), ..Default::default() };
    let failed = start(options).is_err();
    // winit can't start twice in one process, and Android would keep this one for the next time.
    std::process::exit(failed as i32);
}

pub fn started(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

/// Call a method of `MainActivity` and do `then` with what it returns. None if that failed.
fn call<T>(name: &str, sig: &str, texts: &[&str], flags: &[bool], then: impl FnOnce(&mut JNIEnv, JValueOwned) -> jni::errors::Result<T>) -> Option<T> {
    let app = APP.get()?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let done = env.with_local_frame(16, |env| {
        let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
        let texts = texts.iter().map(|t| env.new_string(t)).collect::<Result<Vec<_>, _>>()?;
        let args: Vec<JValue> = texts.iter().map(|t| JValue::Object(t)).chain(flags.iter().map(|&f| JValue::Bool(f as u8))).collect();
        let got = env.call_method(&activity, name, sig, &args)?;
        then(env, got)
    });
    if done.is_err() {
        let _ = env.exception_describe(); // in the system's log
        let _ = env.exception_clear();
    }
    done.ok()
}

fn tell(name: &str) {
    call(name, "()V", &[], &[], |_, _| Ok(()));
}

pub fn leave() {
    tell("leave");
}

pub fn open(path: &std::path::Path) -> std::io::Result<()> {
    call("open", "(Ljava/lang/String;)V", &[&path.display().to_string()], &[], |_, _| Ok(())).ok_or_else(|| std::io::Error::other("Android refused"))
}

/// Waits until pictures are picked, so not for the app's own thread.
pub fn pick() -> Vec<PathBuf> {
    let list = |env: &mut JNIEnv, got: JValueOwned| {
        let all = JObjectArray::from(got.l()?);
        (0..env.get_array_length(&all)?).map(|i| {
            let s = JString::from(env.get_object_array_element(&all, i)?);
            let s: String = env.get_string(&s)?.into();
            Ok(PathBuf::from(s))
        }).collect()
    };
    call("pick", "()[Ljava/lang/String;", &[], &[], list).unwrap_or_default()
}

/// What is at `url`, an https address.
pub fn web(url: &str, key: Option<&str>) -> Option<Vec<u8>> {
    call("web", "(Ljava/lang/String;Ljava/lang/String;)[B", &[url, key.unwrap_or("")], &[], |env, got| env.convert_byte_array(JByteArray::from(got.l()?)))
}

/// Have `e` happen in the next frame, as if it came from the keyboard.
pub fn send(e: Event) {
    send_all(vec![e]);
}

fn send_all(e: Vec<Event>) {
    TYPED.lock().unwrap().extend(e);
    repaint();
}

fn repaint() {
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

pub fn paste() {
    let text = call("paste", "()Ljava/lang/String;", &[], &[], |env, got| Ok(env.get_string(&JString::from(got.l()?))?.into()));
    send(Event::Paste(text.unwrap_or_default()));
}

/// `MainActivity.type`, from the keyboard's thread.
#[no_mangle]
extern "system" fn Java_io_github_naram0n_celadon_MainActivity_type(mut env: JNIEnv, _: JClass, delete: i32, text: JString) {
    let text: String = env.get_string(&text).map(Into::into).unwrap_or_default();
    send_all(events(delete, &text));
}

/// `MainActivity.insets`, also when the keyboard comes or goes.
#[no_mangle]
extern "system" fn Java_io_github_naram0n_celadon_MainActivity_insets(_: JNIEnv, _: JClass, left: i32, top: i32, right: i32, bottom: i32) {
    *INSETS.lock().unwrap() = [left, top, right, bottom];
    repaint();
}

fn events(delete: i32, text: &str) -> Vec<Event> {
    let key = |key| [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
    let mut out: Vec<Event> = (0..delete).flat_map(|_| key(Key::Backspace)).collect();
    for (k, line) in text.split('\n').enumerate() {
        if k > 0 {
            out.extend(key(Key::Enter));
        }
        if !line.is_empty() {
            out.push(Event::Text(line.into()));
        }
    }
    out
}

/// Before each frame: what was typed, and which part of the screen the system's bars and the keyboard leave.
pub fn input(ctx: &egui::Context, raw: &mut egui::RawInput) {
    if raw.events.iter().any(|e| matches!(e, Event::PointerButton { pressed: true, .. })) {
        tell("endWord");
    }
    raw.events.splice(0..0, std::mem::take(&mut *TYPED.lock().unwrap()));
    let [left, top, right, bottom] = INSETS.lock().unwrap().map(|px| px as f32 / ctx.pixels_per_point());
    raw.safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 { left, right, top, bottom }));
    TAPPED.store(raw.events.iter().any(|e| matches!(e, Event::PointerButton { pressed: false, .. })), Ordering::Relaxed);
}

/// After each frame: the keyboard and the clipboard, which winit doesn't do well here.
pub fn output(ctx: &egui::Context, out: &mut egui::FullOutput) {
    // (Taken out, or winit would show and hide the keyboard as well.)
    let ime = out.platform_output.ime.take();
    let was = KEYBOARD.swap(ime.is_some(), Ordering::Relaxed);
    // A tap on the text brings back a keyboard the person had closed; a swipe doesn't.
    let again = TAPPED.swap(false, Ordering::Relaxed) && ctx.input(|i| i.pointer.any_click());
    if was != ime.is_some() || (ime.is_some() && again) {
        let secret = ime.as_ref().is_some_and(|i| i.purpose == egui::IMEPurpose::Password);
        call("keyboard", "(ZZ)V", &[], &[ime.is_some(), secret], |_, _| Ok(()));
    }
    for c in &out.platform_output.commands {
        if let egui::OutputCommand::CopyText(t) = c {
            call("copy", "(Ljava/lang/String;)V", &[t.as_str()], &[], |_, _| Ok(()));
        }
    }
}

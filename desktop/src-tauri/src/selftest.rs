//! Debug facility: `PINBOARD_SELFTEST=<report.json>` drives the real webview through a
//! scripted scenario (`selftest.js`) and writes a JSON report, the webview console errors
//! and a DOM snapshot next to it. Entirely inert when the variable is unset: the commands
//! return immediately and nothing is evaluated.
//!
//! Output files (next to the report path): `<report>`, `<report>.console.log`, `<report>.dom.html`,
//! `<report>.<shot>.png` (`WKWebView.takeSnapshot` of the webview).

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Manager, WebviewWindow};

static REPORT: OnceLock<Option<PathBuf>> = OnceLock::new();
static CONSOLE: Mutex<()> = Mutex::new(());

/// Report path from the environment (read once). `None` = self-test off.
pub fn report_path() -> Option<&'static PathBuf> {
    REPORT
        .get_or_init(|| {
            std::env::var_os("PINBOARD_SELFTEST")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        })
        .as_ref()
}

fn side(ext: &str) -> Option<PathBuf> {
    let p = report_path()?;
    let mut s = p.clone().into_os_string();
    s.push(ext);
    Some(PathBuf::from(s))
}

/// Webview console errors, unhandled rejections and `window.onerror`, forwarded by `main.ts`.
#[tauri::command]
pub fn log_frontend(level: String, message: String) {
    let Some(path) = side(".console.log") else {
        return;
    };
    let message: String = message.chars().take(8192).collect();
    let _g = CONSOLE.lock();
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "[{level}] {message}");
    }
}

/// Progress/final report from the driver script (full JSON each time).
#[tauri::command]
pub fn selftest_report(json: String, dom: Option<String>) {
    if let Some(p) = report_path() {
        let _ = std::fs::write(p, json);
    }
    if let (Some(d), Some(p)) = (dom, side(".dom.html")) {
        let _ = std::fs::write(p, d);
    }
}

/// Window facts only Rust knows, plus the scratch directory the scenario may use.
#[tauri::command]
pub fn selftest_info(window: WebviewWindow) -> serde_json::Value {
    if report_path().is_none() {
        return serde_json::Value::Null;
    }
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = window
        .inner_size()
        .ok()
        .map(|s| (s.width as f64 / scale, s.height as f64 / scale));
    serde_json::json!({
        "title": window.title().ok(),
        "inner": size,
        "scale": scale,
        "visible": window.is_visible().ok(),
        "dir": std::env::var("PINBOARD_SELFTEST_DIR").ok(),
        "cli": std::env::var("PINBOARD_ARDUINO_CLI").ok().filter(|p| std::path::Path::new(p).is_file()),
        "phase": std::env::var("PINBOARD_SELFTEST_PHASE").ok(),
        "expect": std::env::var("PINBOARD_SELFTEST_EXPECT").ok(),
    })
}

/// macOS: WKWebView frame vs the window's content view and frame (debug aid for layout bugs).
#[tauri::command]
pub async fn selftest_frames(window: WebviewWindow) -> Option<String> {
    report_path()?;
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSView, NSWindow};
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        window
            .with_webview(move |wv| unsafe {
                let v = wv.inner() as *const NSView;
                let w = wv.ns_window() as *const NSWindow;
                if v.is_null() || w.is_null() {
                    let _ = tx.send("null".into());
                    return;
                }
                let (v, w) = (&*v, &*w);
                let cv = w.contentView();
                let _ = tx.send(format!(
                    "webview frame {:?} | contentView frame {:?} | window frame {:?} | contentLayoutRect {:?} | styleMask {:?} | superview==contentView {}",
                    v.frame(),
                    cv.as_ref().map(|c| c.frame()),
                    w.frame(),
                    w.contentLayoutRect(),
                    w.styleMask(),
                    v.superview().as_ref().map(|s| std::ptr::eq(&**s, cv.as_deref().map_or(std::ptr::null(), |c| c))).unwrap_or(false),
                ));
            })
            .ok()?;
        rx.recv_timeout(std::time::Duration::from_secs(5)).ok()
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
        None
    }
}

/// Recursive listing (relative paths) of a directory, for checking saved projects.
#[tauri::command]
pub fn selftest_ls(path: String) -> Vec<String> {
    fn walk(base: &std::path::Path, dir: &std::path::Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            out.push(
                p.strip_prefix(base)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .into_owned(),
            );
            if p.is_dir() {
                walk(base, &p, out);
            }
        }
    }
    let mut out = Vec::new();
    if report_path().is_some() {
        let base = PathBuf::from(&path);
        walk(&base, &base, &mut out);
        out.sort();
    }
    out
}

/// Snapshot of the webview contents as PNG (macOS: `WKWebView.takeSnapshot`, needs no
/// screen-recording permission and works while the window is covered).
#[cfg(target_os = "macos")]
fn snapshot(window: &WebviewWindow, out: &std::path::Path) -> Result<(), String> {
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
    use objc2_foundation::{NSDictionary, NSError};
    use objc2_web_kit::WKWebView;
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let path = out.to_path_buf();
    window
        .with_webview(move |wv| unsafe {
            let ptr = wv.inner() as *const WKWebView;
            if ptr.is_null() {
                let _ = tx.send(Err("no webview".into()));
                return;
            }
            let view: &WKWebView = &*ptr;
            let tx2 = tx.clone();
            let block = RcBlock::new(move |img: *mut NSImage, _err: *mut NSError| {
                let res: Result<(), String> = (|| {
                    let img: Retained<NSImage> =
                        Retained::retain(img).ok_or("no snapshot image")?;
                    let tiff = img.TIFFRepresentation().ok_or("no tiff")?;
                    let rep = NSBitmapImageRep::imageRepWithData(&tiff).ok_or("no bitmap rep")?;
                    let png = rep
                        .representationUsingType_properties(
                            NSBitmapImageFileType::PNG,
                            &NSDictionary::new(),
                        )
                        .ok_or("png encode failed")?;
                    std::fs::write(&path, png.to_vec()).map_err(|e| e.to_string())
                })();
                let _ = tx2.send(res);
            });
            view.takeSnapshotWithConfiguration_completionHandler(None, &block);
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(10))
        .map_err(|e| e.to_string())?
}

/// Screenshot of the webview into `<report>.<name>.png`. Async: the snapshot completes on
/// the main thread, which a synchronous command would be blocking.
#[tauri::command]
pub async fn selftest_shot(window: WebviewWindow, name: String) -> Option<String> {
    report_path()?;
    let out = side(&format!(".{name}.png"))?;
    #[cfg(target_os = "macos")]
    {
        snapshot(&window, &out).ok()?;
        Some(out.to_string_lossy().into_owned())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (&window, out);
        None
    }
}

/// Ask the OS to close the window, as the X button does (fires `onCloseRequested`).
#[tauri::command]
pub fn selftest_close(window: WebviewWindow) {
    if report_path().is_some() {
        let _ = window.close();
    }
}

/// Is the main window still open?
#[tauri::command]
pub fn selftest_alive(app: AppHandle) -> bool {
    app.get_webview_window("main").is_some()
}

#[tauri::command]
pub fn selftest_exit(app: AppHandle) {
    if report_path().is_some() {
        app.exit(0);
    }
}

/// Point every user-data location at a scratch directory next to the report, so a self-test
/// never touches real settings or projects. Call before any state is created. No-op when off.
pub fn isolate_env() {
    let Some(report) = report_path() else {
        return;
    };
    let mut base = report.clone().into_os_string();
    base.push(".cfg");
    let base = PathBuf::from(base);
    let _ = std::fs::create_dir_all(&base);
    for (var, sub) in [
        ("PINBOARD_CONFIG_DIR", "config"),
        ("PINBOARD_SELFTEST_DIR", "work"),
    ] {
        if std::env::var_os(var).is_none() {
            let d = base.join(sub);
            let _ = std::fs::create_dir_all(&d);
            std::env::set_var(var, d);
        }
    }
    if std::env::var_os("PINBOARD_ARDUINO_CLI").is_none() {
        let cli = std::path::Path::new(
            "/Applications/Arduino IDE.app/Contents/Resources/app/lib/backend/resources/arduino-cli",
        );
        if cli.is_file() {
            std::env::set_var("PINBOARD_ARDUINO_CLI", cli);
        }
    }
}

/// Evaluate the driver once the page has had time to load. Inert unless the variable is set.
pub fn start(app: &AppHandle) {
    if report_path().is_none() {
        return;
    }
    let app = app.clone();
    // Watchdog: whatever hangs, the run ends (the report pushed after each step stays).
    let dog = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(
            std::env::var("PINBOARD_SELFTEST_TIMEOUT_S")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(300),
        ));
        if let Some(p) = side(".watchdog") {
            let _ = std::fs::write(p, "overall timeout");
        }
        dog.exit(2);
    });
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(2500));
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.eval(include_str!("selftest.js"));
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn isolate_env_is_noop_when_off() {
        if std::env::var_os("PINBOARD_SELFTEST").is_none() {
            let before = std::env::var_os("PINBOARD_CONFIG_DIR");
            super::isolate_env();
            assert_eq!(std::env::var_os("PINBOARD_CONFIG_DIR"), before);
        }
    }

    #[test]
    fn inert_without_env() {
        // The test environment does not set the variable.
        if std::env::var_os("PINBOARD_SELFTEST").is_none() {
            assert!(super::report_path().is_none());
            super::log_frontend("error".into(), "x".into()); // must not create files or panic
        }
    }
}

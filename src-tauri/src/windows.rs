use crate::state::{perf, AppState};
use tauri::{
    webview::PageLoadEvent, window::Color, AppHandle, Emitter, Manager, Theme, Webview, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub const MAIN: &str = "main";
pub const CAPTURE: &str = "capture";

fn theme(app: &AppHandle) -> Option<Theme> {
    match app.state::<AppState>().settings().theme.as_str() {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None,
    }
}

/// Applies to the title bar and to `prefers-color-scheme` inside the page.
pub fn apply_theme(app: &AppHandle) {
    let theme = theme(app);
    for window in app.webview_windows().values() {
        let _ = window.set_theme(theme);
    }
}

pub fn create_main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let handle = app.clone();
    let mut builder = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("index.html".into()))
        .title("logME")
        .inner_size(1080.0, 760.0)
        .min_inner_size(380.0, 480.0)
        .center()
        .theme(theme(app))
        // Shown when loaded, to avoid a white flash.
        .visible(false)
        .data_directory(app.state::<AppState>().folder.join("webview"))
        .on_page_load(move |window, load| {
            if load.event() == PageLoadEvent::Finished {
                let _ = window.show();
                let _ = window.set_focus();
                perf("main-shown");
                // Creating a window from an event handler blocks the event loop.
                let app = handle.clone();
                std::thread::spawn(move || create_capture(&app));
            }
        });
    if theme(app) == Some(Theme::Dark) {
        builder = builder.background_color(Color(0x16, 0x1a, 0x19, 0xff));
    }
    builder.build()
}

/// Loaded but hidden. Does nothing when it already exists.
pub fn create_capture(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(window) = app.get_webview_window(CAPTURE) {
        return Ok(window);
    }
    WebviewWindowBuilder::new(app, CAPTURE, WebviewUrl::App("capture.html".into()))
        .title("Quick capture")
        .inner_size(620.0, 296.0)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .center()
        .theme(theme(app))
        .visible(false)
        .data_directory(app.state::<AppState>().folder.join("webview"))
        .on_page_load(|window, load| {
            if load.event() == PageLoadEvent::Finished {
                if !window.is_visible().unwrap_or(false) {
                    conceal(&window);
                }
                perf("capture-ready");
            }
        })
        .build()
}

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || create_main(&app));
}

pub fn show_capture(app: &AppHandle) {
    match app.get_webview_window(CAPTURE) {
        Some(window) => reveal(app, &window),
        None => {
            let app = app.clone();
            std::thread::spawn(move || {
                if let Ok(window) = create_capture(&app) {
                    reveal(&app, &window);
                }
            });
        }
    }
}

/// Hides the window and tells WebView2, which then stops rendering and gives back memory.
pub fn conceal(window: &WebviewWindow) {
    let page: &Webview = window.as_ref();
    let _ = window.hide();
    let _ = page.hide();
    save_memory(window, true);
}

/// Only a hint. Older WebView2 versions do not have it, and nothing depends on it.
#[cfg(windows)]
fn save_memory(window: &WebviewWindow, on: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows_core::Interface;
    let level =
        if on { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
    let _ = window.with_webview(move |webview| {
        // SAFETY: Tauri runs this on the thread that owns the WebView, as COM requires.
        let _ = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.cast::<ICoreWebView2_19>())
                .and_then(|core| core.SetMemoryUsageTargetLevel(level))
        };
    });
}

#[cfg(not(windows))]
fn save_memory(_: &WebviewWindow, _: bool) {}

fn reveal(app: &AppHandle, window: &WebviewWindow) {
    let page: &Webview = window.as_ref();
    center_on_active_monitor(app, window);
    save_memory(window, false);
    let _ = page.show();
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit_to(CAPTURE, "capture-shown", ());
    perf("capture-shown");
}

/// The monitor with the pointer, slightly above the middle.
fn center_on_active_monitor(app: &AppHandle, window: &WebviewWindow) {
    let monitor = app.cursor_position().ok().and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten());
    if let (Some(m), Ok(size)) = (monitor, window.outer_size()) {
        let x = m.position().x + (m.size().width as i32 - size.width as i32) / 2;
        let y = m.position().y + (m.size().height as i32 - size.height as i32) / 3;
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    }
}

/// After a quick restart, Windows can still hold the shortcut for the previous process.
pub fn retry_shortcut(app: &AppHandle) {
    let state = app.state::<AppState>();
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(750));
        // Cleared when the user picked another shortcut in the meantime.
        if state.shortcut_error().is_none() {
            return;
        }
        let shortcut = state.settings().shortcut.clone();
        if register_shortcut(app, &shortcut).is_ok() {
            state.set_shortcut_error(None);
            return;
        }
    }
}

/// Replaces the current shortcut. On failure the previous one is put back.
pub fn register_shortcut(app: &AppHandle, shortcut: &str) -> Result<(), String> {
    let manager = app.global_shortcut();
    let previous = app.state::<AppState>().settings().shortcut.clone();
    let register = |keys: &str| {
        manager.on_shortcut(keys, |app, _, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            match app.get_webview_window(CAPTURE) {
                Some(w) if w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false) => {
                    conceal(&w);
                }
                _ => show_capture(app),
            }
        })
    };
    let _ = manager.unregister_all();
    register(shortcut).map_err(|_| {
        if previous != shortcut {
            let _ = register(&previous);
        }
        format!("{shortcut} is used by another program or is not valid. Choose a different shortcut.")
    })
}

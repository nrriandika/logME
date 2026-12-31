//! Tells the UI when files change, whoever changed them.

use logme_core::fsx::TEMP_PREFIX;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::{path::Path, sync::mpsc, time::Duration};
use tauri::{AppHandle, Emitter};

pub const CHANGED: &str = "vault-changed";
/// Saves arrive as several events. Wait for them to stop.
const QUIET: Duration = Duration::from_millis(200);

pub fn watch(app: &AppHandle, folder: &Path) -> notify::Result<RecommendedWatcher> {
    let (tx, rx) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        if event.map_or(true, |e| matters(&e)) {
            let _ = tx.send(());
        }
    })?;
    watcher.watch(folder, RecursiveMode::Recursive)?;
    let app = app.clone();
    // Ends when the watcher, and with it the sender, is dropped.
    std::thread::spawn(move || {
        while rx.recv().is_ok() {
            while rx.recv_timeout(QUIET).is_ok() {}
            let _ = app.emit(CHANGED, ());
        }
    });
    Ok(watcher)
}

fn matters(event: &Event) -> bool {
    let temporary =
        |p: &std::path::PathBuf| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(TEMP_PREFIX));
    !matches!(event.kind, EventKind::Access(_)) && !(event.paths.iter().all(temporary) && !event.paths.is_empty())
}

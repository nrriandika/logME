//! What the UI can ask for. Commands run on worker threads and take dates and names,
//! never file paths, so the UI cannot reach outside the journal folder.

use crate::{
    state::{self, AppState, CommandError, CommandResult},
    windows,
};
use chrono::{Local, NaiveDate};
use logme_core::{
    carryover,
    daily::{self, NewEntry, NewItem, Saved},
    dashboard::{self, Dashboard, LogPage},
    fsx, projects,
    reviews::{self, Kind, Outcome},
    settings::Settings,
    vault::on_disk,
    Vault,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

fn today() -> NaiveDate {
    Local::now().date_naive()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiState {
    settings: Settings,
    today: NaiveDate,
    autostart: bool,
    vault_error: Option<CommandError>,
    is_obsidian: bool,
    /// Name of the journal folder inside the vault.
    folder: String,
    shortcut_error: Option<String>,
}

#[tauri::command(async)]
pub fn get_state(app: AppHandle, state: State<AppState>) -> UiState {
    let vault = state.vault();
    UiState {
        settings: state.settings().clone(),
        today: today(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        is_obsidian: vault.as_ref().is_ok_and(Vault::is_obsidian),
        folder: vault
            .as_ref()
            .ok()
            .and_then(|v| v.root().file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        vault_error: vault.err(),
        shortcut_error: state.shortcut_error(),
    }
}

#[tauri::command(async)]
pub fn pick_vault(app: AppHandle) -> Option<PathBuf> {
    let picked = app.dialog().file().set_title("Choose your Obsidian vault").blocking_pick_folder()?;
    picked.into_path().ok()
}

#[tauri::command(async)]
pub fn set_vault(app: AppHandle, state: State<AppState>, path: PathBuf) -> CommandResult<()> {
    if !path.is_absolute() {
        return Err(CommandError::new("invalid", "Enter the full path of the vault folder."));
    }
    Vault::open(&path)?.prepare()?;
    state.change(|s| {
        s.vault = Some(path);
        s.reviewed = None;
        s.carried = None;
        Ok(())
    })?;
    state::start_vault(&app);
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureOptions {
    projects: Vec<String>,
    categories: Vec<String>,
    last_project: Option<String>,
    last_category: Option<String>,
}

#[tauri::command(async)]
pub fn capture_options(state: State<AppState>) -> CommandResult<CaptureOptions> {
    let projects = projects::list(&state.vault()?).into_iter().filter(|p| !p.archived).map(|p| p.name).collect();
    let s = state.settings();
    Ok(CaptureOptions {
        projects,
        categories: s.categories.iter().filter(|c| !c.archived).map(|c| c.name.clone()).collect(),
        last_project: s.last_project.clone(),
        last_category: s.last_category.clone(),
    })
}

#[tauri::command(async)]
pub fn capture(app: AppHandle, state: State<AppState>, entry: NewEntry) -> CommandResult<Saved> {
    let vault = state.vault()?;
    let now = Local::now().naive_local();
    let saved = daily::append_entry(&vault, now, &entry)?;
    // The entry is on disk. The rest must not make the user wait.
    std::thread::spawn(move || {
        let named = |v: Option<String>| v.filter(|s| !s.trim().is_empty());
        let project = named(entry.project).and_then(|p| projects::ensure(&vault, &p, now.date()).ok());
        let _ = app.state::<AppState>().change(|s| {
            s.last_project = project;
            s.last_category = named(entry.category);
            Ok(())
        });
        state::auto_carryover(&app);
    });
    Ok(saved)
}

#[tauri::command(async)]
pub fn update_entry(
    state: State<AppState>,
    date: NaiveDate,
    line: usize,
    key: String,
    entry: NewEntry,
) -> CommandResult<()> {
    let vault = state.vault()?;
    daily::update_entry(&vault, date, line, &key, &entry)?;
    // The entry is saved. A missing project note only means the name is not suggested yet.
    if let Some(project) = entry.project.filter(|p| !p.trim().is_empty()) {
        let _ = projects::ensure(&vault, &project, today());
    }
    Ok(())
}

#[tauri::command(async)]
pub fn delete_entry(state: State<AppState>, date: NaiveDate, line: usize, key: String) -> CommandResult<()> {
    Ok(daily::delete_entry(&state.vault()?, date, line, &key)?)
}

#[tauri::command(async)]
pub fn dashboard(app: AppHandle, state: State<AppState>) -> CommandResult<Dashboard> {
    state::catch_up_reviews(&app);
    let settings = state.settings().clone();
    Ok(dashboard::build(&state.vault()?, &settings, today())?)
}

#[tauri::command(async)]
pub fn add_item(
    app: AppHandle,
    state: State<AppState>,
    date: NaiveDate,
    section: String,
    item: NewItem,
) -> CommandResult<()> {
    daily::add_item(&state.vault()?, date, &section, &item)?;
    state::auto_carryover(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn set_task_done(
    state: State<AppState>,
    date: NaiveDate,
    line: usize,
    raw: String,
    done: bool,
) -> CommandResult<()> {
    Ok(daily::set_task_done(&state.vault()?, date, line, &raw, done)?)
}

#[tauri::command(async)]
pub fn carry_over(state: State<AppState>) -> CommandResult<usize> {
    Ok(carryover::run(&state.vault()?, today())?)
}

#[tauri::command(async)]
pub fn logs(state: State<AppState>, query: String, skip: usize) -> CommandResult<LogPage> {
    Ok(dashboard::logs(&state.vault()?, &query, skip, 60))
}

#[tauri::command(async)]
pub fn day_text(state: State<AppState>, date: NaiveDate) -> CommandResult<Option<String>> {
    Ok(fsx::read(&state.vault()?.daily(date))?)
}

#[tauri::command(async)]
pub fn project_create(state: State<AppState>, name: String) -> CommandResult<String> {
    let vault = state.vault()?;
    let clean = projects::clean_name(&name);
    if projects::list(&vault).iter().any(|p| p.name.to_lowercase() == clean.to_lowercase()) {
        return Err(CommandError::new("invalid", format!("A project named {clean} already exists.")));
    }
    Ok(projects::ensure(&vault, &name, today())?)
}

#[tauri::command(async)]
pub fn project_rename(state: State<AppState>, from: String, to: String) -> CommandResult<usize> {
    let changed = projects::rename(&state.vault()?, &from, &to);
    if state.settings().last_project.as_deref() == Some(&from) {
        state.change(|s| {
            s.last_project = Some(projects::clean_name(&to));
            Ok(())
        })?;
    }
    Ok(changed?)
}

#[tauri::command(async)]
pub fn project_archive(state: State<AppState>, name: String, archived: bool) -> CommandResult<()> {
    projects::set_archived(&state.vault()?, &name, archived)?;
    state.change(|s| {
        if archived && s.last_project.as_deref() == Some(&name) {
            s.last_project = None;
        }
        Ok(())
    })
}

#[tauri::command(async)]
pub fn category_add(state: State<AppState>, name: String) -> CommandResult<()> {
    state.change(|s| s.add_category(&name))
}

#[tauri::command(async)]
pub fn category_rename(state: State<AppState>, from: String, to: String) -> CommandResult<()> {
    state.change(|s| s.rename_category(&from, &to))
}

#[tauri::command(async)]
pub fn category_archive(state: State<AppState>, name: String, archived: bool) -> CommandResult<()> {
    state.change(|s| s.archive_category(&name, archived))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    id: String,
    title: String,
    start: NaiveDate,
    end: NaiveDate,
    markdown: String,
    empty: bool,
    exists: bool,
}

#[tauri::command(async)]
pub fn review_preview(state: State<AppState>, kind: Kind, date: NaiveDate) -> CommandResult<Preview> {
    let vault = state.vault()?;
    let settings = state.settings().clone();
    let review = reviews::build(&vault, &settings, kind, date);
    Ok(Preview {
        title: review.title(),
        start: review.start,
        end: review.end,
        markdown: review.markdown(),
        empty: review.is_empty(),
        exists: reviews::path(&vault, kind, date).exists(),
        id: review.id,
    })
}

#[tauri::command(async)]
pub fn review_write(
    state: State<AppState>,
    kind: Kind,
    date: NaiveDate,
    replace_edits: bool,
) -> CommandResult<Outcome> {
    let vault = state.vault()?;
    let settings = state.settings().clone();
    let review = reviews::build(&vault, &settings, kind, date);
    let backups = state.folder.join("backups");
    Ok(reviews::write(&vault, &review, Local::now().naive_local(), replace_edits.then_some(backups.as_path()))?)
}

#[tauri::command(async)]
pub fn review_reflect(state: State<AppState>, kind: Kind, date: NaiveDate, text: String) -> CommandResult<()> {
    Ok(reviews::add_reflection(&state.vault()?, kind, date, &text)?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Note {
    Review { kind: Kind, date: NaiveDate },
    Project { name: String },
}

/// Open a note in Obsidian. Today's log is created first if there is none.
#[tauri::command(async)]
pub fn open_note(state: State<AppState>, note: Note) -> CommandResult<()> {
    let vault = state.vault()?;
    let path = match note {
        Note::Review { kind: Kind::Daily, date } if date == today() => daily::create(&vault, date)?,
        Note::Review { kind, date } => reviews::path(&vault, kind, date),
        Note::Project { name } => projects::path(&vault, &projects::clean_name(&name)),
    };
    if !path.is_file() {
        return Err(CommandError::new("invalid", "That note does not exist yet."));
    }
    let url = format!("obsidian://open?path={}", encode(&on_disk(&path).to_string_lossy()));
    tauri_plugin_opener::open_url(url, None::<&str>)
        .or_else(|_| tauri_plugin_opener::reveal_item_in_dir(&path))
        .map_err(|e| CommandError::new("io", format!("Could not open Obsidian: {e}")))
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    theme: Option<String>,
    density: Option<String>,
    sidebar_collapsed: Option<bool>,
    shortcut: Option<String>,
    auto_carryover: Option<bool>,
    auto_reviews: Option<bool>,
    autostart: Option<bool>,
}

/// Fields that are left out keep their value.
#[tauri::command(async)]
pub fn save_preferences(app: AppHandle, state: State<AppState>, preferences: Preferences) -> CommandResult<()> {
    if let Some(keys) = &preferences.shortcut {
        windows::register_shortcut(&app, keys).map_err(|e| CommandError::new("invalid", e))?;
        state.set_shortcut_error(None);
    }
    if let Some(on) = preferences.autostart {
        let autostart = app.autolaunch();
        if on != autostart.is_enabled().unwrap_or(false) {
            let result = if on { autostart.enable() } else { autostart.disable() };
            result.map_err(|e| CommandError::new("io", format!("Could not change the startup setting: {e}")))?;
        }
    }
    let themed = preferences.theme.is_some();
    state.change(|s| {
        s.theme = preferences.theme.unwrap_or_else(|| s.theme.clone());
        s.density = preferences.density.unwrap_or_else(|| s.density.clone());
        s.sidebar_collapsed = preferences.sidebar_collapsed.unwrap_or(s.sidebar_collapsed);
        s.shortcut = preferences.shortcut.unwrap_or_else(|| s.shortcut.clone());
        s.auto_carryover = preferences.auto_carryover.unwrap_or(s.auto_carryover);
        s.auto_reviews = preferences.auto_reviews.unwrap_or(s.auto_reviews);
        Ok(())
    })?;
    if themed {
        windows::apply_theme(&app);
    }
    Ok(())
}

#[tauri::command]
pub fn hide_capture(app: AppHandle) {
    if let Some(window) = app.get_webview_window(windows::CAPTURE) {
        windows::conceal(&window);
    }
}

/// A point in time reported by the UI, for `npm run perf`.
#[tauri::command(async)]
pub fn mark(event: String) {
    state::perf(&event);
}

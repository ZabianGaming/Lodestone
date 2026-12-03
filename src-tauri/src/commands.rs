//! Tauri commands: the only surface the front end talks to.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

use crate::icons::import_icon;
use crate::library::Library;
use crate::model::*;
use crate::settings::{load_settings, save_settings, AppSettings, Theme};

pub struct AppState {
    pub library: Mutex<Option<Library>>,
    pub config_dir: PathBuf,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenResult {
    pub snapshot: Snapshot,
    pub issues: Vec<LoadIssue>,
    pub library_path: String,
}

type CmdResult<T> = Result<T, String>;

const NO_LIBRARY: &str = "No library open";

fn with_library<T>(state: &State<AppState>, f: impl FnOnce(&mut Library) -> CmdResult<T>) -> CmdResult<T> {
    let mut guard = state.library.lock().map_err(|e| e.to_string())?;
    let lib = guard.as_mut().ok_or(NO_LIBRARY)?;
    f(lib)
}

fn open_at(app: &AppHandle, state: &State<AppState>, path: &Path) -> CmdResult<OpenResult> {
    let (lib, issues) = Library::open(path).map_err(|e| e.to_string())?;
    app.asset_protocol_scope()
        .allow_directory(lib.root().join("icons"), false)
        .map_err(|e| e.to_string())?;
    let result = OpenResult {
        snapshot: lib.snapshot(),
        issues,
        library_path: lib.root().display().to_string(),
    };
    *state.library.lock().map_err(|e| e.to_string())? = Some(lib);
    Ok(result)
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> AppSettings {
    load_settings(&state.config_dir)
}

#[tauri::command]
pub fn set_theme(state: State<AppState>, theme: Theme) -> CmdResult<()> {
    let mut s = load_settings(&state.config_dir);
    s.theme = theme;
    save_settings(&state.config_dir, &s).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn open_library(app: AppHandle, state: State<AppState>, path: String) -> CmdResult<OpenResult> {
    let result = open_at(&app, &state, Path::new(&path))?;
    let mut s = load_settings(&state.config_dir);
    s.library_path = Some(PathBuf::from(&result.library_path));
    save_settings(&state.config_dir, &s).map_err(|e| e.to_string())?;
    Ok(result)
}

/// `Ok(None)` when no library has been chosen yet; `Err` when the saved one can't be opened.
#[tauri::command(async)]
pub fn reopen_last_library(app: AppHandle, state: State<AppState>) -> CmdResult<Option<OpenResult>> {
    match load_settings(&state.config_dir).library_path {
        None => Ok(None),
        Some(p) => open_at(&app, &state, &p).map(Some),
    }
}

#[tauri::command]
pub fn get_snapshot(state: State<AppState>) -> CmdResult<Snapshot> {
    with_library(&state, |lib| Ok(lib.snapshot()))
}

#[tauri::command(async)]
pub fn add_links(state: State<AppState>, parent_id: Option<Uuid>, text: String) -> CmdResult<AddLinksResult> {
    with_library(&state, |lib| lib.add_links_from_text(parent_id, &text).map_err(|e| e.to_string()))
}

#[tauri::command]
pub fn create_folder(state: State<AppState>, parent_id: Option<Uuid>, title: String) -> CmdResult<Folder> {
    with_library(&state, |lib| lib.create_folder(parent_id, &title).map_err(|e| e.to_string()))
}

#[tauri::command]
pub fn update_entry(state: State<AppState>, id: Uuid, patch: EntryPatch) -> CmdResult<Entry> {
    with_library(&state, |lib| lib.update_entry(id, patch).map_err(|e| e.to_string()))
}

#[tauri::command]
pub fn move_entry(state: State<AppState>, id: Uuid, new_parent_id: Option<Uuid>, index: usize) -> CmdResult<()> {
    with_library(&state, |lib| lib.move_entry(id, new_parent_id, index).map_err(|e| e.to_string()))
}

#[tauri::command]
pub fn delete_entry(state: State<AppState>, id: Uuid) -> CmdResult<Vec<Uuid>> {
    with_library(&state, |lib| lib.delete_entry(id).map_err(|e| e.to_string()))
}

#[tauri::command(async)]
pub fn set_icon_from_file(state: State<AppState>, id: Uuid, source_path: String) -> CmdResult<Entry> {
    // Decode/resize without holding the library lock; it can take a while for big photos.
    let root = with_library(&state, |lib| Ok(lib.root().to_path_buf()))?;
    let name = import_icon(&root, Path::new(&source_path)).map_err(|e| e.to_string())?;
    with_library(&state, |lib| lib.set_icon(id, Some(name)).map_err(|e| e.to_string()))
}

#[tauri::command]
pub fn clear_icon(state: State<AppState>, id: Uuid) -> CmdResult<Entry> {
    with_library(&state, |lib| lib.set_icon(id, None).map_err(|e| e.to_string()))
}

#[tauri::command]
pub fn icon_path(state: State<AppState>, file_name: String) -> CmdResult<String> {
    if file_name.is_empty() || file_name.contains(['/', '\\']) || file_name.contains("..") {
        return Err("invalid icon name".into());
    }
    with_library(&state, |lib| Ok(lib.root().join("icons").join(&file_name).display().to_string()))
}

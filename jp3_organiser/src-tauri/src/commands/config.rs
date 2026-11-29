//! Configuration commands for persistent storage.
//!
//! Handles saving/loading the library path and the last scanned folder
//! using tauri-plugin-store.

use std::path::Path;
use tauri_plugin_store::StoreExt;

const STORE_FILENAME: &str = "config.json";
const LIBRARY_PATH_KEY: &str = "library_path";
const SCAN_DEFAULT_PATH_KEY: &str = "scan_default_path";

fn get_path(app: &tauri::AppHandle, key: &str) -> Result<Option<String>, String> {
    let store = app
        .store(STORE_FILENAME)
        .map_err(|e| format!("Failed to open store: {}", e))?;

    Ok(store.get(key).and_then(|v| v.as_str().map(|s| s.to_string())))
}

/// Saves a directory path. Validates that it exists and is a directory.
fn set_path(app: &tauri::AppHandle, key: &str, path: String) -> Result<(), String> {
    let path_ref = Path::new(&path);

    if !path_ref.exists() {
        return Err("Path does not exist".to_string());
    }
    if !path_ref.is_dir() {
        return Err("Path is not a directory".to_string());
    }

    let store = app
        .store(STORE_FILENAME)
        .map_err(|e| format!("Failed to open store: {}", e))?;

    store.set(key, serde_json::json!(path));
    store.save().map_err(|e| format!("Failed to save store: {}", e))
}

fn clear_path(app: &tauri::AppHandle, key: &str) -> Result<(), String> {
    let store = app
        .store(STORE_FILENAME)
        .map_err(|e| format!("Failed to open store: {}", e))?;

    store.delete(key);
    store.save().map_err(|e| format!("Failed to save store: {}", e))
}

/// Get the saved library path from persistent storage.
#[tauri::command]
pub fn get_library_path(app: tauri::AppHandle) -> Result<Option<String>, String> {
    get_path(&app, LIBRARY_PATH_KEY)
}

/// Save the library path to persistent storage.
///
/// Validates that the path exists and is a directory.
#[tauri::command]
pub fn set_library_path(app: tauri::AppHandle, path: String) -> Result<(), String> {
    set_path(&app, LIBRARY_PATH_KEY, path)
}

/// Clear the library path from persistent storage.
#[tauri::command]
pub fn clear_library_path(app: tauri::AppHandle) -> Result<(), String> {
    clear_path(&app, LIBRARY_PATH_KEY)
}

/// Get the last folder scanned with "Add folder"; the picker opens there next time.
#[tauri::command]
pub fn get_scan_default_path(app: tauri::AppHandle) -> Result<Option<String>, String> {
    get_path(&app, SCAN_DEFAULT_PATH_KEY)
}

/// Remember the folder just scanned with "Add folder".
#[tauri::command]
pub fn set_scan_default_path(app: tauri::AppHandle, path: String) -> Result<(), String> {
    set_path(&app, SCAN_DEFAULT_PATH_KEY, path)
}

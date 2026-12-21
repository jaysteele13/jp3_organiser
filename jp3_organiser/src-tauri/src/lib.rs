//! JP3 Organiser - Tauri Backend
//!
//! This is the main entry point for the Tauri application.
//! It wires together all modules and registers commands.
//!
//! # Module Structure
//!
//! - `commands/` - Tauri command handlers
//!   - `audio` - Audio file processing and metadata extraction
//!   - `config` - Library path persistence
//!   - `library` - Library initialization and info
//!   - `playlist` - Playlist management
//! - `models/` - Data structures
//!   - `audio` - TrackedAudioFile, MetadataStatus, AudioMetadata
//!   - `library` - LibraryHeader, LibraryInfo
//!   - `playlist` - PlaylistHeader, ParsedPlaylist
//! - `services/` - Business logic services
//!   - `fingerprint_service` - Audio fingerprinting with fpcalc
//!   - `metadata_ranking_service` - AcoustID response ranking
use tauri::{AppHandle, Manager};
use dotenv::dotenv;
use std::env;

pub mod commands;
pub mod models;
pub mod services;
mod genre_catalog;
mod genre_review;
mod logging;

// Splash Function
#[tauri::command]
fn splash_screen(app: AppHandle) -> Result<(), String> {
    if let Some(splash) = app.get_webview_window("splash_screen") {
        let _ = splash.close();
    }
    else {
        println!("Splash Screen Window not found");
    }

    // show main
    if let Some(main) = app.get_webview_window("main") {
        main.maximize().map_err(|e| e.to_string())?;
        main.set_decorations(true).map_err(|e| e.to_string())?;
        main.show().map_err(|e | e.to_string())?;
    } else {
        return Err("main window not found".into());
    }
    Ok(())
}


use commands::{
    // Audio commands
    backfill_fingerprints,
    fingerprint_audio_file,
    list_audio_files,
    process_audio_files,
    process_single_audio_file,
    // Config commands
    clear_library_path,
    get_library_path,
    get_scan_default_path,
    set_library_path,
    set_scan_default_path,
    // Cover art commands
    clear_cover_cache,
    fetch_album_cover,
    fetch_artist_cover,
    fetch_deezer_album_cover,
    get_album_cover_path,
    read_album_cover,
    read_artist_cover,
    read_cover,
    remove_cover,
    search_album_mbid,
    search_album_mbids_batch,
    search_cover_candidates,
    set_cover_from_bytes,
    set_cover_from_url,
    // Library commands
    compact_library,
    delete_album,
    delete_artist,
    delete_songs,
    edit_album,
    move_songs_to_album,
    move_songs_to_new_album,
    edit_artist,
    edit_song_metadata,
    get_library_info,
    get_library_stats,
    initialize_library,
    load_library,
    save_to_library,
    // Playlist commands
    add_songs_to_playlist,
    create_playlist,
    delete_playlist_by_name,
    list_playlists,
    load_playlist,
    remove_songs_from_playlist,
    rename_playlist,
    save_to_playlist,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    dotenv().ok();

    tauri::Builder::default()
        .plugin(logging::plugin())
        .manage(commands::audio::UploadGenreBatches::default())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_upload::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            // Audio commands
            process_audio_files,
            process_single_audio_file,
            fingerprint_audio_file,
            commands::audio::lookup_audio_metadata,
            commands::audio::finish_genre_batch,
            backfill_fingerprints,
            list_audio_files,
            commands::library::get_genre_catalog,
            commands::library::add_custom_genre,
            commands::library::remove_custom_genre,
            genre_review::get_genre_review,
            genre_review::set_genre_review_sampling,
            genre_review::set_genre_suggestion_hidden,
            // Config commands
            get_library_path,
            set_library_path,
            clear_library_path,
            get_scan_default_path,
            set_scan_default_path,
            // Cover art commands
            clear_cover_cache,
            fetch_album_cover,
            fetch_artist_cover,
            fetch_deezer_album_cover,
            get_album_cover_path,
            read_album_cover,
            read_artist_cover,
            read_cover,
            remove_cover,
            search_album_mbid,
            search_album_mbids_batch,
            search_cover_candidates,
            set_cover_from_bytes,
            set_cover_from_url,
            // Library commands
            initialize_library,
            get_library_info,
            save_to_library,
            load_library,
            delete_songs,
            delete_album,
            delete_artist,
            edit_song_metadata,
            edit_album,
            move_songs_to_album,
            move_songs_to_new_album,
            edit_artist,
            get_library_stats,
            compact_library,
            // Playlist commands
            create_playlist,
            load_playlist,
            list_playlists,
            delete_playlist_by_name,
            rename_playlist,
            save_to_playlist,
            add_songs_to_playlist,
            remove_songs_from_playlist,
            splash_screen
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

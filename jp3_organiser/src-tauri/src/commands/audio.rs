//! Audio file processing commands.
//!
//! Handles:
//! - Processing selected audio files via metadata enrichment pipeline
//! - Assigning tracking IDs
//! - Rate limiting between API calls
//! - Recognising files already in the library by fingerprint
//! - Listing the audio files in a folder

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::Serialize;
use uuid::Uuid;

use crate::commands::library::{load_library, metadata_dir, music_dir};
use crate::logging::file_name;
use crate::models::{DuplicateInfo, DuplicateKind, ProcessedFilesResult, TrackedAudioFile};
use crate::services::fingerprint_service::{process_audio_fingerprint, rate_limit_delay};
use crate::services::fingerprint_store::{
    self, make_fingerprint, DuplicateMatch, FingerprintEntry,
};
use crate::services::metadata_enrichment_service::{self, GenreCache, SUPPORTED_EXTENSIONS};

#[derive(Default)]
pub(crate) struct UploadGenreBatches(std::sync::Mutex<HashMap<Uuid, GenreCache>>);

/// Process a list of audio file paths.
///
/// For each file:
/// 1. Assigns a unique tracking ID
/// 2. Runs the full enrichment pipeline (fingerprint → AcoustID → ranking)
/// 3. Rate limits API calls (500ms between files)
///
/// Returns all files with their tracking info and metadata status.
#[tauri::command]
pub async fn process_audio_files(app: tauri::AppHandle, file_paths: Vec<String>) -> Result<ProcessedFilesResult, String> {
    let mut tracked_files: Vec<TrackedAudioFile> = Vec::with_capacity(file_paths.len());
    let total_files = file_paths.len();
    let genre_cache = GenreCache::default();

    for (index, file_path) in file_paths.into_iter().enumerate() {
        log::info!(
            target: "jp3_fingerprint",
            "Processing file {}/{}: {}",
            index + 1,
            total_files,
            file_name(Path::new(&file_path))
        );

        if index > 0 {
            rate_limit_delay().await;
        }

        let tracking_id = Uuid::new_v4().to_string();
        let tracked_file = TrackedAudioFile::new(tracking_id, file_path);
        let enriched = metadata_enrichment_service::enrich_with_genres(tracked_file, &genre_cache, Some(&app)).await;
        tracked_files.push(enriched);
    }

    log::info!(
        target: "jp3_fingerprint",
        "Finished processing {} files",
        tracked_files.len()
    );

    Ok(ProcessedFilesResult::from_files(tracked_files))
}

/// Process a single audio file with fingerprinting and AcoustID lookup.
///
/// This command is designed to be called repeatedly from the frontend,
/// allowing files to be displayed as they are processed rather than
/// waiting for all files to complete.
///
/// The frontend is responsible for rate limiting between calls.
/// Recommended: wait 500ms between calls to stay under AcoustID's 3/sec limit.
#[tauri::command]
pub async fn process_single_audio_file(app: tauri::AppHandle, file_path: String) -> Result<TrackedAudioFile, String> {
    log::info!(target: "jp3_fingerprint", "Processing single file: {}", file_name(Path::new(&file_path)));

    let tracking_id = Uuid::new_v4().to_string();
    let tracked_file = TrackedAudioFile::new(tracking_id, file_path);
    let enriched = metadata_enrichment_service::enrich_with_genres(tracked_file, &GenreCache::default(), Some(&app)).await;

    log::info!(target: "jp3_fingerprint", "Finished processing file: {}", enriched.file_name);
    Ok(enriched)
}

/// Find the library song with the same fingerprint as an incoming file, if any.
///
/// Returns `None` when there is no match or the library cannot be read.
pub fn find_duplicate(base_path: &str, fingerprint: &str, size: u64) -> Option<DuplicateInfo> {
    let library = load_library(base_path.to_string()).ok()?;
    let active_songs: HashMap<String, u32> =
        library.songs.iter().map(|s| (s.path.clone(), s.id)).collect();
    let store = fingerprint_store::load(&metadata_dir(base_path));

    let (kind, song_id) = match fingerprint_store::classify(&store, &active_songs, fingerprint, size)
    {
        DuplicateMatch::Exact { song_id } => (DuplicateKind::Exact, song_id),
        DuplicateMatch::Possible { song_id } => (DuplicateKind::Possible, song_id),
        DuplicateMatch::None => return None,
    };
    let song = library.songs.iter().find(|s| s.id == song_id)?;

    Some(DuplicateInfo {
        kind,
        song_id,
        title: song.title.clone(),
        artist: song.artist_name.clone(),
        album: song.album_name.clone(),
    })
}

/// Fingerprint one file (no network) and check it against the library.
///
/// The returned file has `fingerprint` set, and `duplicate` set when a library
/// song has the same fingerprint. Call `lookup_audio_metadata` only for files
/// that are not duplicates, so known songs cost no AcoustID request.
#[tauri::command]
pub async fn fingerprint_audio_file(
    file_path: String,
    base_path: String,
) -> Result<TrackedAudioFile, String> {
    let tracked_file = TrackedAudioFile::new(Uuid::new_v4().to_string(), file_path);
    let mut file = metadata_enrichment_service::fingerprint_file(tracked_file);

    if let Some(fingerprint) = &file.fingerprint {
        file.duplicate = find_duplicate(&base_path, fingerprint, file.file_size);
    }
    Ok(file)
}

/// Look up a fingerprinted file in AcoustID and fill in its metadata.
///
/// The frontend is responsible for rate limiting between calls.
#[tauri::command]
pub(crate) async fn lookup_audio_metadata(
    app: tauri::AppHandle,
    file: TrackedAudioFile,
    batch_id: Option<String>,
    batches: tauri::State<'_, UploadGenreBatches>,
) -> Result<TrackedAudioFile, String> {
    let cache = batch_id.and_then(|id| Uuid::parse_str(&id).ok()).and_then(|id| {
        let mut batches = batches.0.lock().unwrap();
        if batches.len() >= 16 && !batches.contains_key(&id) { return None; }
        Some(batches.entry(id).or_default().clone())
    }).unwrap_or_default();
    Ok(metadata_enrichment_service::lookup_metadata_with_genres(file, &cache, Some(&app)).await)
}

#[tauri::command]
pub(crate) fn finish_genre_batch(batch_id: String, batches: tauri::State<'_, UploadGenreBatches>) {
    if let Ok(id) = Uuid::parse_str(&batch_id) {
        batches.0.lock().unwrap().remove(&id);
    }
}

/// Progress of one `backfill_fingerprints` call.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackfillResult {
    /// Songs fingerprinted by this call
    pub fingerprinted: u32,
    /// Songs this call tried but could not fingerprint
    pub failed: u32,
    /// Songs still without a fingerprint after this call (includes failed ones)
    pub remaining: u32,
}

/// Fingerprint library songs that have no stored fingerprint (no network).
///
/// Works through at most `limit` songs per call so the caller can show progress.
/// `skip` is the number of songs that already failed in earlier calls; they stay
/// without a fingerprint, so the caller skips past them and they are retried on
/// the next run.
#[tauri::command]
pub async fn backfill_fingerprints(
    base_path: String,
    skip: u32,
    limit: u32,
) -> Result<BackfillResult, String> {
    let library = load_library(base_path.clone())?;
    let active_songs: HashMap<String, u32> =
        library.songs.iter().map(|s| (s.path.clone(), s.id)).collect();
    let metadata_path = metadata_dir(&base_path);
    let music_path = music_dir(&base_path);

    let mut store = fingerprint_store::load(&metadata_path);
    let missing = fingerprint_store::missing_paths(&store, &active_songs);

    let mut fingerprinted = 0u32;
    let mut failed = 0u32;
    for path in missing.iter().skip(skip as usize).take(limit as usize) {
        let audio_path = music_path.join(path);
        let result = process_audio_fingerprint(&audio_path, String::new());
        let size = fs::metadata(&audio_path).map(|m| m.len());

        match (result.error_message, size) {
            (None, Ok(size)) => {
                let fingerprint =
                    make_fingerprint(result.duration_seconds, &result.fingerprint_id);
                store.insert(path.clone(), FingerprintEntry { fingerprint, size });
                fingerprinted += 1;
            }
            (None, Err(e)) => {
                log::warn!(target: "jp3_fingerprint", "Could not read size of {}: {}", file_name(&audio_path), e);
                failed += 1;
            }
            // fpcalc failures are already logged by the fingerprint service
            _ => failed += 1,
        }
    }

    if fingerprinted > 0 {
        fingerprint_store::save(&metadata_path, &store)?;
    }

    let remaining = missing.len() as u32 - fingerprinted;
    log::info!(
        target: "jp3_fingerprint",
        "Fingerprint backfill: {} fingerprinted, {} failed, {} remaining",
        fingerprinted, failed, remaining
    );

    Ok(BackfillResult {
        fingerprinted,
        failed,
        remaining,
    })
}

fn collect_audio_files(dir: &Path, found: &mut Vec<String>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }

        let path = entry.path();
        // file_type() does not follow symlinks, so a link loop cannot recurse forever
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            collect_audio_files(&path, found)?;
        } else if file_type.is_file() {
            let extension = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            if SUPPORTED_EXTENSIONS.contains(&extension.as_str()) {
                found.push(path.to_string_lossy().to_string());
            }
        }
    }
    Ok(())
}

/// List supported audio files in a folder and all of its subfolders, sorted by path.
///
/// Hidden files and folders (names starting with ".") are ignored.
#[tauri::command]
pub fn list_audio_files(dir: String) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    collect_audio_files(Path::new(&dir), &mut found)
        .map_err(|e| format!("Failed to read folder: {}", e))?;
    found.sort();
    Ok(found)
}

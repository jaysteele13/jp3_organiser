//! Stored audio fingerprints, used to recognise songs already in the library.
//!
//! Kept in `jp3/metadata/fingerprints.json`, beside `library.bin` but separate from it,
//! so the ESP32 never has to read it.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

const FINGERPRINTS_JSON: &str = "fingerprints.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FingerprintEntry {
    pub fingerprint: String,
    /// Audio file size in bytes; tells an identical file from one that only sounds the same
    pub size: u64,
}

/// Fingerprints keyed by the song's audio path inside `jp3/music/` (e.g. "00/001.mp3").
pub type FingerprintStore = HashMap<String, FingerprintEntry>;

/// How an incoming file relates to songs already in the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateMatch {
    /// Same audio and same file size: the same file
    Exact { song_id: u32 },
    /// Same audio but a different file: the user decides
    Possible { song_id: u32 },
    None,
}

/// The identity stored for a song. Duration is included because fpcalc
/// only fingerprints the first 30 seconds of a file.
pub fn make_fingerprint(duration_secs: u32, chromaprint: &str) -> String {
    format!("{}:{}", duration_secs, chromaprint)
}

/// Splits a stored fingerprint back into (duration_secs, chromaprint).
pub fn split_fingerprint(fingerprint: &str) -> Option<(u32, &str)> {
    let (duration, chromaprint) = fingerprint.split_once(':')?;
    Some((duration.parse().ok()?, chromaprint))
}

/// A missing or unreadable file is treated as empty: only duplicate detection is lost.
pub fn load(metadata_path: &Path) -> FingerprintStore {
    fs::read_to_string(metadata_path.join(FINGERPRINTS_JSON))
        .ok()
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

pub fn save(metadata_path: &Path, store: &FingerprintStore) -> Result<(), String> {
    let json = serde_json::to_string(store)
        .map_err(|e| format!("Failed to serialize fingerprints: {}", e))?;
    fs::write(metadata_path.join(FINGERPRINTS_JSON), json)
        .map_err(|e| format!("Failed to write fingerprints: {}", e))
}

/// Compare an incoming file with the stored fingerprints.
///
/// `active_songs` maps audio path to song ID for songs that are not deleted;
/// entries left behind by deleted songs are ignored.
pub fn classify(
    store: &FingerprintStore,
    active_songs: &HashMap<String, u32>,
    fingerprint: &str,
    size: u64,
) -> DuplicateMatch {
    let mut same_audio: Vec<(u32, bool)> = store
        .iter()
        .filter(|(_, entry)| entry.fingerprint == fingerprint)
        .filter_map(|(path, entry)| Some((*active_songs.get(path)?, entry.size == size)))
        .collect();
    // Lowest song ID first, so the result does not depend on map order
    same_audio.sort();

    match same_audio.iter().find(|(_, same_size)| *same_size).or(same_audio.first()) {
        Some(&(song_id, true)) => DuplicateMatch::Exact { song_id },
        Some(&(song_id, false)) => DuplicateMatch::Possible { song_id },
        None => DuplicateMatch::None,
    }
}

/// Audio paths of active songs that have no stored fingerprint yet, in path order.
pub fn missing_paths(store: &FingerprintStore, active_songs: &HashMap<String, u32>) -> Vec<String> {
    let mut paths: Vec<String> = active_songs
        .keys()
        .filter(|path| !store.contains_key(*path))
        .cloned()
        .collect();
    paths.sort();
    paths
}

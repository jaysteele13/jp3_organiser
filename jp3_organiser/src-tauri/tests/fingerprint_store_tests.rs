//! Tests for the fingerprint store: the match rule, and loading/saving fingerprints.json.

use std::collections::HashMap;

use jp3_organiser_lib::services::fingerprint_store::{
    classify, load, missing_paths, save, DuplicateMatch, FingerprintEntry, FingerprintStore,
};

fn store_with(entries: &[(&str, &str, u64)]) -> FingerprintStore {
    entries
        .iter()
        .map(|(path, fingerprint, size)| {
            (
                path.to_string(),
                FingerprintEntry {
                    fingerprint: fingerprint.to_string(),
                    size: *size,
                },
            )
        })
        .collect()
}

fn active(songs: &[(&str, u32)]) -> HashMap<String, u32> {
    songs.iter().map(|(path, id)| (path.to_string(), *id)).collect()
}

#[test]
fn same_fingerprint_and_size_is_exact() {
    let store = store_with(&[("00/001.mp3", "180:AQAD", 5000)]);
    let songs = active(&[("00/001.mp3", 7)]);

    assert_eq!(classify(&store, &songs, "180:AQAD", 5000), DuplicateMatch::Exact { song_id: 7 });
}

#[test]
fn same_fingerprint_different_size_is_possible() {
    let store = store_with(&[("00/001.mp3", "180:AQAD", 5000)]);
    let songs = active(&[("00/001.mp3", 7)]);

    assert_eq!(classify(&store, &songs, "180:AQAD", 5200), DuplicateMatch::Possible { song_id: 7 });
}

#[test]
fn unknown_fingerprint_is_none() {
    let store = store_with(&[("00/001.mp3", "180:AQAD", 5000)]);
    let songs = active(&[("00/001.mp3", 7)]);

    assert_eq!(classify(&store, &songs, "200:ZZZZ", 5000), DuplicateMatch::None);
}

#[test]
fn entry_of_a_deleted_song_never_matches() {
    let store = store_with(&[("00/001.mp3", "180:AQAD", 5000)]);

    assert_eq!(classify(&store, &active(&[]), "180:AQAD", 5000), DuplicateMatch::None);
}

#[test]
fn exact_match_wins_over_possible_match() {
    let store = store_with(&[
        ("00/001.mp3", "180:AQAD", 5200),
        ("00/002.mp3", "180:AQAD", 5000),
    ]);
    let songs = active(&[("00/001.mp3", 1), ("00/002.mp3", 2)]);

    assert_eq!(classify(&store, &songs, "180:AQAD", 5000), DuplicateMatch::Exact { song_id: 2 });
}

#[test]
fn missing_paths_lists_active_songs_without_an_entry_in_order() {
    let store = store_with(&[("00/002.mp3", "180:AQAD", 5000)]);
    let songs = active(&[("00/003.mp3", 3), ("00/001.mp3", 1), ("00/002.mp3", 2)]);

    assert_eq!(missing_paths(&store, &songs), vec!["00/001.mp3", "00/003.mp3"]);
}

#[test]
fn save_then_load_round_trips() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = store_with(&[("00/001.mp3", "180:AQAD", 5000)]);

    save(dir.path(), &store).unwrap();

    assert_eq!(load(dir.path()), store);
}

#[test]
fn missing_or_unreadable_file_loads_as_empty() {
    let dir = tempfile::TempDir::new().unwrap();
    assert!(load(dir.path()).is_empty());

    std::fs::write(dir.path().join("fingerprints.json"), "not json").unwrap();
    assert!(load(dir.path()).is_empty());
}

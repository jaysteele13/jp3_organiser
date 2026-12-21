//! Integration tests for library management commands.
//!
//! Tests cover:
//! - Library initialization and structure
//! - Saving files with string deduplication
//! - Duplicate song detection (across batches and within batch)
//! - Soft delete operations
//! - Metadata editing
//! - Library compaction
//! - Edit with playlist remapping
//! - No duplicate albums (same artist and name)
//! - No duplicate artists (same name in a different case)
//! - Moving songs between albums

use jp3_organiser_lib::commands::library::{
    compact_library, delete_songs, edit_album, edit_artist, edit_song_metadata, get_library_stats, initialize_library,
    load_library, move_songs_to_album, move_songs_to_new_album, save_to_library, FileToSave,
};
use jp3_organiser_lib::commands::audio::{backfill_fingerprints, find_duplicate, list_audio_files};
use jp3_organiser_lib::commands::playlist::{
    create_playlist, load_playlist, save_to_playlist, FileToSaveWithPlaylist,
};
use jp3_organiser_lib::models::{AudioMetadata, DuplicateKind};

#[test]
fn custom_genre_is_reusable_only_in_its_library() {
    use jp3_organiser_lib::commands::library::{add_custom_genre, get_genre_catalog};

    let (temp, base) = setup_test_library();
    let (_other_temp, other_base) = setup_test_library();
    assert!(add_custom_genre(base.clone(), "   ".into()).is_err());
    assert_eq!(add_custom_genre(base.clone(), "ALT_ROCK".into()).unwrap(), "alternative-rock");
    let genre = add_custom_genre(base.clone(), "  Dream Pop  ".into()).unwrap();
    assert_eq!(add_custom_genre(base.clone(), "dream_pop".into()).unwrap(), genre);

    let catalog = serde_json::to_value(get_genre_catalog(Some(base.clone())).unwrap()).unwrap();
    let matches: Vec<_> = catalog.as_array().unwrap().iter().filter(|option| option["id"] == genre).collect();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0]["label"], "Dream Pop");

    let source = create_dummy_audio_file(&temp, "dream.mp3");
    let upload = || {
        let mut file = create_file_to_save(source.clone(), "Dream", "Artist", "Album", 2020, 1);
        file.metadata.genre = Some(Some(genre.clone()));
        vec![file]
    };
    assert!(save_to_library(other_base, upload()).unwrap_err().contains("Unknown genre ID"));
    save_to_library(base.clone(), upload()).unwrap();
    assert_eq!(load_library(base).unwrap().songs[0].genre.as_deref(), Some(genre.as_str()));
}

#[test]
fn remove_custom_genre_preserves_built_in_and_assigned_genres() {
    use jp3_organiser_lib::commands::library::{add_custom_genre, get_genre_catalog, remove_custom_genre};

    let (temp, base) = setup_test_library();
    let assigned = add_custom_genre(base.clone(), "Dream Pop".into()).unwrap();
    let typo = add_custom_genre(base.clone(), "Drem Pop".into()).unwrap();
    let source = create_dummy_audio_file(&temp, "dream.mp3");
    let mut file = create_file_to_save(source, "Dream", "Artist", "Album", 2020, 1);
    file.metadata.genre = Some(Some(assigned.clone()));
    save_to_library(base.clone(), vec![file]).unwrap();

    assert!(remove_custom_genre(base.clone(), "pop".into()).is_err());
    assert!(remove_custom_genre(base.clone(), assigned.clone()).unwrap_err().contains("Reassign"));
    remove_custom_genre(base.clone(), typo.clone()).unwrap();

    let catalog = serde_json::to_value(get_genre_catalog(Some(base.clone())).unwrap()).unwrap();
    let options = catalog.as_array().unwrap();
    assert!(!options.iter().any(|option| option["id"] == typo));
    assert!(options.iter().any(|option| option["id"] == "pop"));
    assert!(options.iter().any(|option| option["id"] == assigned));
    assert_eq!(load_library(base).unwrap().songs[0].genre.as_deref(), Some(assigned.as_str()));
}

#[test]
fn song_genre_survives_edit_and_compaction_until_explicitly_cleared() {
    let (temp, base) = setup_test_library();
    let path = create_dummy_audio_file(&temp, "genre.mp3");
    let mut upload = create_file_to_save(path, "Song", "Artist", "Album", 2020, 1);
    let mut edit = serde_json::to_value(&upload.metadata).unwrap();
    edit.as_object_mut().unwrap().remove("genre");
    let mut metadata = edit.clone();
    metadata["genre"] = "alternative-rock".into();
    upload.metadata = serde_json::from_value(metadata).unwrap();
    save_to_library(base.clone(), vec![upload]).unwrap();
    let loaded = serde_json::to_value(load_library(base.clone()).unwrap()).unwrap();
    assert_eq!(loaded["songs"][0]["genre"], "alternative-rock");

    edit_song_metadata(base.clone(), 0, serde_json::from_value(edit.clone()).unwrap()).unwrap();
    compact_library(base.clone()).unwrap();
    let loaded = serde_json::to_value(load_library(base.clone()).unwrap()).unwrap();
    assert_eq!(loaded["songs"][0]["genre"], "alternative-rock");

    edit["genre"] = serde_json::Value::Null;
    edit_song_metadata(base.clone(), 0, serde_json::from_value(edit).unwrap()).unwrap();
    let loaded = serde_json::to_value(load_library(base).unwrap()).unwrap();
    assert!(loaded["songs"][0].as_object().unwrap().contains_key("genre"));
    assert!(loaded["songs"][0]["genre"].is_null());
}

#[test]
fn song_genre_saved_through_playlist_does_not_transfer_to_reused_path() {
    let (temp, base) = setup_test_library();
    let source = create_dummy_audio_file(&temp, "playlist.mp3");
    let mut upload = create_file_to_save(source, "First", "Artist", "Album", 2020, 1);
    upload.metadata.genre = Some(Some("jazz".into()));
    save_to_playlist(base.clone(), "Test".into(), vec![FileToSaveWithPlaylist {
        source_path: upload.source_path, metadata: upload.metadata, fingerprint: None,
    }], None).unwrap();
    let previous = load_library(base.clone()).unwrap().songs.remove(0);
    assert_eq!(previous.genre.as_deref(), Some("jazz"));
    delete_songs(base.clone(), vec![previous.id]).unwrap();
    let source = create_dummy_audio_file(&temp, "replacement.mp3");
    save_to_library(base.clone(), vec![create_file_to_save(source, "Replacement", "Artist", "Album", 2020, 1)]).unwrap();
    let replacement = load_library(base).unwrap().songs.remove(0);
    assert_eq!(replacement.path, previous.path);
    assert_eq!(replacement.genre, None);
}

#[test]
fn song_genre_save_error_leaves_upload_retryable() {
    let (temp, base) = setup_test_library();
    let source = create_dummy_audio_file(&temp, "retry.mp3");
    let sidecar = temp.path().join("jp3/metadata/genres.json");
    std::fs::create_dir(&sidecar).unwrap();
    let upload = || {
        let mut file = create_file_to_save(source.clone(), "Retry", "Artist", "Album", 2020, 1);
        file.metadata.genre = Some(Some("rock".into()));
        vec![file]
    };
    assert!(save_to_library(base.clone(), upload()).unwrap_err().contains("song genres"));
    std::fs::remove_dir(sidecar).unwrap();
    assert_eq!(save_to_library(base.clone(), upload()).unwrap().files_saved, 1);
    let songs = load_library(base).unwrap().songs;
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[0].genre.as_deref(), Some("rock"));
}

/// Helper to create a test environment with initialized library.
fn setup_test_library() -> (tempfile::TempDir, String) {
    let temp_dir = tempfile::TempDir::new().unwrap();
    let base_path = temp_dir.path().to_string_lossy().to_string();
    initialize_library(base_path.clone()).unwrap();
    (temp_dir, base_path)
}

/// Helper to create a dummy audio file and return its path.
fn create_dummy_audio_file(temp_dir: &tempfile::TempDir, name: &str) -> String {
    let file_path = temp_dir.path().join(name);
    std::fs::write(&file_path, format!("fake audio data for {}", name)).unwrap();
    file_path.to_string_lossy().to_string()
}

/// Helper to create a FileToSave with common defaults.
fn create_file_to_save(
    source_path: String,
    title: &str,
    artist: &str,
    album: &str,
    year: i32,
    track: u32,
) -> FileToSave {
    FileToSave {
        source_path,
        metadata: AudioMetadata {
            title: Some(title.to_string()),
            artist: Some(artist.to_string()),
            album: Some(album.to_string()),
            year: Some(year),
            track_number: Some(track),
            duration_secs: Some(180),
            release_mbid: None,
            artist_mbid: None,
            genre: None,
        },
        fingerprint: None,
    }
}

fn with_fingerprint(mut file: FileToSave, fingerprint: &str) -> FileToSave {
    file.fingerprint = Some(fingerprint.to_string());
    file
}

// =============================================================================
// String Deduplication Tests
// =============================================================================

#[test]
fn test_string_deduplication_across_batches() {
    let (temp_dir, base_path) = setup_test_library();

    // First batch: add one song
    let file1 = create_dummy_audio_file(&temp_dir, "test1.mp3");
    let files1 = vec![create_file_to_save(
        file1,
        "Song One",
        "Test Artist",
        "Test Album",
        2020,
        1,
    )];

    let result1 = save_to_library(base_path.clone(), files1).unwrap();
    assert_eq!(result1.files_saved, 1);
    assert_eq!(result1.artists_added, 1);
    assert_eq!(result1.albums_added, 1);

    // Second batch: add another song with SAME artist and album
    let file2 = create_dummy_audio_file(&temp_dir, "test2.mp3");
    let files2 = vec![create_file_to_save(
        file2,
        "Song Two",
        "Test Artist", // Same artist
        "Test Album",  // Same album
        2020,
        2,
    )];

    let result2 = save_to_library(base_path.clone(), files2).unwrap();

    // Should reuse existing artist/album, not create duplicates
    assert_eq!(result2.artists_added, 0, "Should add 0 new artists");
    assert_eq!(result2.albums_added, 0, "Should add 0 new albums");

    // Verify library state
    let library = load_library(base_path).unwrap();
    assert_eq!(library.songs.len(), 2, "Should have 2 songs");
    assert_eq!(
        library.artists.len(),
        1,
        "Should have 1 artist (deduplicated)"
    );
    assert_eq!(
        library.albums.len(),
        1,
        "Should have 1 album (deduplicated)"
    );
}

// =============================================================================
// Duplicate Song Detection Tests
// =============================================================================

#[test]
fn test_duplicate_song_detection_across_batches() {
    let (temp_dir, base_path) = setup_test_library();

    // First save: add a song
    let file1 = create_dummy_audio_file(&temp_dir, "test1.mp3");
    let files1 = vec![create_file_to_save(
        file1,
        "Unique Song",
        "Test Artist",
        "Test Album",
        2020,
        1,
    )];

    let result1 = save_to_library(base_path.clone(), files1).unwrap();
    assert_eq!(result1.files_saved, 1, "First save should save 1 file");
    assert_eq!(result1.songs_added, 1, "First save should add 1 song");
    assert_eq!(
        result1.duplicates_skipped, 0,
        "First save should skip 0 duplicates"
    );

    // Second save: try to add the SAME song (same title/artist/album)
    let file2 = create_dummy_audio_file(&temp_dir, "test2.mp3");
    let files2 = vec![create_file_to_save(
        file2,
        "Unique Song", // Same title
        "Test Artist", // Same artist
        "Test Album",  // Same album
        2020,
        1,
    )];

    let result2 = save_to_library(base_path.clone(), files2).unwrap();
    assert_eq!(
        result2.files_saved, 0,
        "Second save should save 0 files (duplicate)"
    );
    assert_eq!(
        result2.songs_added, 0,
        "Second save should add 0 songs (duplicate)"
    );
    assert_eq!(
        result2.duplicates_skipped, 1,
        "Second save should skip 1 duplicate"
    );

    // Verify library still has only 1 song
    let library = load_library(base_path.clone()).unwrap();
    assert_eq!(library.songs.len(), 1, "Library should have exactly 1 song");

    // Verify only 1 file in music directory
    let music_path = temp_dir.path().join("jp3/music/00");
    let file_count = std::fs::read_dir(&music_path)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
        .count();
    assert_eq!(file_count, 1, "Music directory should have exactly 1 file");
}

#[test]
fn test_duplicate_detection_within_same_batch() {
    let (temp_dir, base_path) = setup_test_library();

    // Try to add the same song twice in ONE batch
    let file1 = create_dummy_audio_file(&temp_dir, "test1.mp3");
    let file2 = create_dummy_audio_file(&temp_dir, "test2.mp3");

    let files = vec![
        create_file_to_save(file1, "Same Song", "Same Artist", "Same Album", 2020, 1),
        create_file_to_save(file2, "Same Song", "Same Artist", "Same Album", 2020, 2), // Duplicate!
    ];

    let result = save_to_library(base_path.clone(), files).unwrap();
    assert_eq!(result.files_saved, 1, "Should save 1 file");
    assert_eq!(result.songs_added, 1, "Should add 1 song");
    assert_eq!(
        result.duplicates_skipped, 1,
        "Should skip 1 duplicate in batch"
    );

    // Verify library has only 1 song
    let library = load_library(base_path).unwrap();
    assert_eq!(library.songs.len(), 1, "Library should have exactly 1 song");
}

// =============================================================================
// Soft Delete Tests
// =============================================================================

#[test]
fn test_soft_delete_songs() {
    let (temp_dir, base_path) = setup_test_library();

    // Add two songs
    let file1 = create_dummy_audio_file(&temp_dir, "test1.mp3");
    let file2 = create_dummy_audio_file(&temp_dir, "test2.mp3");

    let files = vec![
        create_file_to_save(file1, "Song One", "Artist", "Album", 2020, 1),
        create_file_to_save(file2, "Song Two", "Artist", "Album", 2020, 2),
    ];

    save_to_library(base_path.clone(), files).unwrap();

    // Verify we have 2 songs
    let library = load_library(base_path.clone()).unwrap();
    assert_eq!(library.songs.len(), 2, "Should have 2 songs before delete");

    // Verify audio files exist before delete
    let music_path = temp_dir.path().join("jp3/music");
    let audio_file_1 = music_path.join("00/001.mp3");
    let audio_file_2 = music_path.join("00/002.mp3");
    assert!(
        audio_file_1.exists(),
        "Audio file 1 should exist before delete"
    );
    assert!(
        audio_file_2.exists(),
        "Audio file 2 should exist before delete"
    );

    // Delete song 0
    let delete_result = delete_songs(base_path.clone(), vec![0]).unwrap();
    assert_eq!(delete_result.songs_deleted, 1, "Should delete 1 song");
    assert_eq!(delete_result.files_deleted, 1, "Should delete 1 audio file");
    assert!(
        delete_result.not_found.is_empty(),
        "Should not have any not_found"
    );

    // Verify audio file was deleted
    assert!(!audio_file_1.exists(), "Audio file 1 should be deleted");
    assert!(audio_file_2.exists(), "Audio file 2 should still exist");

    // Verify we now have 1 song (deleted one is filtered out)
    let library = load_library(base_path.clone()).unwrap();
    assert_eq!(library.songs.len(), 1, "Should have 1 song after delete");
    assert_eq!(
        library.songs[0].title, "Song Two",
        "Remaining song should be Song Two"
    );

    // Check stats show 1 deleted
    let stats = get_library_stats(base_path).unwrap();
    assert_eq!(stats.total_songs, 2, "Total songs should still be 2");
    assert_eq!(stats.active_songs, 1, "Active songs should be 1");
    assert_eq!(stats.deleted_songs, 1, "Deleted songs should be 1");
}

#[test]
fn test_delete_nonexistent_song() {
    let (temp_dir, base_path) = setup_test_library();

    // Add one song
    let file = create_dummy_audio_file(&temp_dir, "test.mp3");
    let files = vec![create_file_to_save(
        file, "Song One", "Artist", "Album", 2020, 1,
    )];
    save_to_library(base_path.clone(), files).unwrap();

    // Try to delete nonexistent song IDs
    let delete_result = delete_songs(base_path, vec![5, 10, 100]).unwrap();
    assert_eq!(delete_result.songs_deleted, 0, "Should delete 0 songs");
    assert_eq!(delete_result.not_found.len(), 3, "Should have 3 not_found");
}

#[test]
fn test_upload_after_delete_does_not_overwrite_existing_audio() {
    let (temp_dir, base_path) = setup_test_library();
    let music_path = temp_dir.path().join("jp3/music");

    let files = ["one.mp3", "two.mp3", "three.mp3"]
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let file = create_dummy_audio_file(&temp_dir, name);
            create_file_to_save(file, name, "Artist", "Album", 2020, i as u32 + 1)
        })
        .collect();
    save_to_library(base_path.clone(), files).unwrap();
    let third_before = std::fs::read(music_path.join("00/003.mp3")).unwrap();

    // Deleting the first song leaves 2 files; the next upload must not become 003.mp3
    delete_songs(base_path.clone(), vec![0]).unwrap();
    let file4 = create_dummy_audio_file(&temp_dir, "four.mp3");
    save_to_library(
        base_path.clone(),
        vec![create_file_to_save(file4, "four.mp3", "Artist", "Album", 2020, 4)],
    )
    .unwrap();

    let library = load_library(base_path).unwrap();
    let fourth = library.songs.iter().find(|s| s.title == "four.mp3").unwrap();
    assert_eq!(fourth.path, "00/004.mp3", "New song should get a new file name");
    assert_eq!(
        std::fs::read(music_path.join("00/003.mp3")).unwrap(),
        third_before,
        "Existing song's audio should be unchanged"
    );
}

#[test]
fn test_deleting_a_deleted_song_again_keeps_reused_file() {
    let (temp_dir, base_path) = setup_test_library();

    let file1 = create_dummy_audio_file(&temp_dir, "one.mp3");
    save_to_library(
        base_path.clone(),
        vec![create_file_to_save(file1, "One", "Artist", "Album", 2020, 1)],
    )
    .unwrap();
    delete_songs(base_path.clone(), vec![0]).unwrap();

    // The bucket is empty again, so the new song reuses 00/001.mp3
    let file2 = create_dummy_audio_file(&temp_dir, "two.mp3");
    save_to_library(
        base_path.clone(),
        vec![create_file_to_save(file2, "Two", "Artist", "Album", 2020, 2)],
    )
    .unwrap();

    let result = delete_songs(base_path, vec![0]).unwrap();
    assert_eq!(result.songs_deleted, 0, "Already deleted song is skipped");
    assert_eq!(result.files_deleted, 0, "No audio file should be removed");
    assert!(temp_dir.path().join("jp3/music/00/001.mp3").exists());
}

// =============================================================================
// Edit Metadata Tests
// =============================================================================

#[test]
fn test_edit_deleted_song_is_rejected() {
    let (temp_dir, base_path) = setup_test_library();

    let file = create_dummy_audio_file(&temp_dir, "one.mp3");
    let song = create_file_to_save(file, "One", "Artist", "Album", 2020, 1);
    let metadata = song.metadata.clone();
    save_to_library(base_path.clone(), vec![song]).unwrap();
    delete_songs(base_path.clone(), vec![0]).unwrap();

    assert!(edit_song_metadata(base_path.clone(), 0, metadata).is_err());
    assert!(
        load_library(base_path).unwrap().songs.is_empty(),
        "Editing a deleted song must not bring it back"
    );
}

#[test]
fn test_edit_song_metadata() {
    let (temp_dir, base_path) = setup_test_library();

    // Add one song with incorrect metadata
    let file = create_dummy_audio_file(&temp_dir, "test.mp3");
    let files = vec![create_file_to_save(
        file,
        "Wrong Title",
        "Wrong Artist",
        "Wrong Album",
        2020,
        1,
    )];
    save_to_library(base_path.clone(), files).unwrap();

    // Edit the song with correct metadata
    let new_metadata = AudioMetadata {
        title: Some("Correct Title".to_string()),
        artist: Some("Correct Artist".to_string()),
        album: Some("Correct Album".to_string()),
        year: Some(2021),
        track_number: Some(1),
        duration_secs: Some(180),
        release_mbid: None,
        artist_mbid: None,
        genre: None,
    };

    let edit_result = edit_song_metadata(base_path.clone(), 0, new_metadata).unwrap();

    assert!(edit_result.artist_created, "Should create new artist");
    assert!(edit_result.album_created, "Should create new album");

    // Verify the library now shows the corrected metadata
    let library = load_library(base_path.clone()).unwrap();
    assert_eq!(library.songs.len(), 1, "Should have 1 active song");
    assert_eq!(library.songs[0].title, "Correct Title");
    assert_eq!(library.songs[0].artist_name, "Correct Artist");
    assert_eq!(library.songs[0].album_name, "Correct Album");

    // Stats should show the old one as deleted
    let stats = get_library_stats(base_path).unwrap();
    assert_eq!(stats.total_songs, 2, "Total songs should be 2 (old + new)");
    assert_eq!(stats.active_songs, 1, "Active songs should be 1");
    assert_eq!(stats.deleted_songs, 1, "Deleted songs should be 1");
}

// =============================================================================
// Compaction Tests
// =============================================================================

#[test]
fn test_compact_library() {
    let (temp_dir, base_path) = setup_test_library();

    // Add three songs with different artists/albums
    let file1 = create_dummy_audio_file(&temp_dir, "test1.mp3");
    let file2 = create_dummy_audio_file(&temp_dir, "test2.mp3");
    let file3 = create_dummy_audio_file(&temp_dir, "test3.mp3");

    let files = vec![
        create_file_to_save(file1, "Song One", "Artist One", "Album One", 2020, 1),
        create_file_to_save(file2, "Song Two", "Artist Two", "Album Two", 2021, 1),
        create_file_to_save(file3, "Song Three", "Artist One", "Album One", 2020, 2), // Same as song 1
    ];

    save_to_library(base_path.clone(), files).unwrap();

    // Verify initial state
    let stats_before = get_library_stats(base_path.clone()).unwrap();
    assert_eq!(stats_before.total_artists, 2, "Should have 2 artists");
    assert_eq!(stats_before.total_albums, 2, "Should have 2 albums");

    // Delete song 1 (Song Two with Artist Two / Album Two)
    delete_songs(base_path.clone(), vec![1]).unwrap();

    // Check stats before compaction
    let stats_deleted = get_library_stats(base_path.clone()).unwrap();
    assert_eq!(stats_deleted.deleted_songs, 1);
    assert_eq!(
        stats_deleted.total_artists, 2,
        "Artists still 2 before compact"
    );

    // Compact
    let compact_result = compact_library(base_path.clone()).unwrap();

    assert_eq!(compact_result.songs_removed, 1, "Should remove 1 song");
    assert_eq!(
        compact_result.artists_removed, 1,
        "Should remove orphaned Artist Two"
    );
    assert_eq!(
        compact_result.albums_removed, 1,
        "Should remove orphaned Album Two"
    );
    assert!(compact_result.bytes_saved > 0, "Should save some bytes");

    // Verify final state
    let stats_after = get_library_stats(base_path.clone()).unwrap();
    assert_eq!(stats_after.total_songs, 2, "Should have 2 songs");
    assert_eq!(stats_after.deleted_songs, 0, "Should have 0 deleted");
    assert_eq!(stats_after.total_artists, 1, "Should have 1 artist");
    assert_eq!(stats_after.total_albums, 1, "Should have 1 album");

    // Verify the remaining songs are correct
    let library = load_library(base_path).unwrap();
    assert_eq!(library.songs.len(), 2);
    let titles: Vec<_> = library.songs.iter().map(|s| s.title.as_str()).collect();
    assert!(titles.contains(&"Song One"));
    assert!(titles.contains(&"Song Three"));
    assert!(!titles.contains(&"Song Two")); // This was deleted
}

// =============================================================================
// Edit with Playlist Remapping Tests
// =============================================================================

#[test]
fn test_edit_song_remaps_playlist_ids() {
    let (temp_dir, base_path) = setup_test_library();

    // Add three songs
    let file1 = create_dummy_audio_file(&temp_dir, "song1.mp3");
    let file2 = create_dummy_audio_file(&temp_dir, "song2.mp3");
    let file3 = create_dummy_audio_file(&temp_dir, "song3.mp3");

    let files = vec![
        create_file_to_save(file1, "Song One", "Artist", "Album", 2020, 1),
        create_file_to_save(file2, "Song Two", "Artist", "Album", 2020, 2),
        create_file_to_save(file3, "Song Three", "Artist", "Album", 2020, 3),
    ];

    let save_result = save_to_library(base_path.clone(), files).unwrap();
    assert_eq!(save_result.songs_added, 3);

    // Create a playlist with songs [0, 1, 2]
    let playlist_result =
        create_playlist(base_path.clone(), "My Playlist".to_string(), vec![0, 1, 2]).unwrap();
    let playlist_id = playlist_result.playlist_id;

    // Verify playlist has [0, 1, 2]
    let playlist_before = load_playlist(base_path.clone(), playlist_id).unwrap();
    assert_eq!(playlist_before.song_ids, vec![0, 1, 2]);

    // Edit song 1 (Song Two) - this should create a new song ID (3) and remap playlist
    let new_metadata = AudioMetadata {
        title: Some("Song Two (Edited)".to_string()),
        artist: Some("Artist".to_string()),
        album: Some("Album".to_string()),
        year: Some(2020),
        track_number: Some(2),
        duration_secs: Some(180),
        release_mbid: None,
        artist_mbid: None,
        genre: None,
    };

    let edit_result = edit_song_metadata(base_path.clone(), 1, new_metadata).unwrap();

    // Should have created new song ID 3
    assert_eq!(edit_result.new_song_id, 3, "New song should have ID 3");
    // Should have updated 1 playlist
    assert_eq!(edit_result.playlists_updated, 1, "Should update 1 playlist");

    // Verify playlist now has [0, 3, 2] (1 replaced with 3)
    let playlist_after = load_playlist(base_path.clone(), playlist_id).unwrap();
    assert_eq!(
        playlist_after.song_ids,
        vec![0, 3, 2],
        "Playlist should have remapped ID 1 to 3"
    );

    // Verify the library shows the edited song
    let library = load_library(base_path).unwrap();
    assert_eq!(library.songs.len(), 3, "Should have 3 active songs");

    let edited_song = library
        .songs
        .iter()
        .find(|s| s.id == 3)
        .expect("Should find song with ID 3");
    assert_eq!(edited_song.title, "Song Two (Edited)");
}

#[test]
fn test_edit_song_no_playlists_affected() {
    let (temp_dir, base_path) = setup_test_library();

    // Add a song
    let file = create_dummy_audio_file(&temp_dir, "test.mp3");
    let files = vec![create_file_to_save(
        file,
        "Test Song",
        "Artist",
        "Album",
        2020,
        1,
    )];
    save_to_library(base_path.clone(), files).unwrap();

    // Create a playlist with song ID 0
    create_playlist(base_path.clone(), "Playlist".to_string(), vec![0]).unwrap();

    // Add another song (ID 1)
    let file2 = create_dummy_audio_file(&temp_dir, "test2.mp3");
    let files2 = vec![create_file_to_save(
        file2,
        "Another Song",
        "Artist",
        "Album",
        2020,
        2,
    )];
    save_to_library(base_path.clone(), files2).unwrap();

    // Edit song 1 (not in any playlist)
    let new_metadata = AudioMetadata {
        title: Some("Another Song (Edited)".to_string()),
        artist: Some("Artist".to_string()),
        album: Some("Album".to_string()),
        year: Some(2020),
        track_number: Some(2),
        duration_secs: Some(180),
        release_mbid: None,
        artist_mbid: None,
        genre: None,
    };

    let edit_result = edit_song_metadata(base_path, 1, new_metadata).unwrap();

    // No playlists should be updated
    assert_eq!(
        edit_result.playlists_updated, 0,
        "No playlists should be updated"
    );
}

// =============================================================================
// Edit + Compact Audio File Preservation Test
// =============================================================================

/// Test that editing a song and then compacting preserves the audio file.
/// This tests the scenario where:
/// 1. Song is edited (old entry marked DELETED, new entry created with same path)
/// 2. Compact runs and should NOT delete the audio file since it's still in use
#[test]
fn test_edit_then_compact_preserves_audio_file() {
    let (temp_dir, base_path) = setup_test_library();

    // Create a real audio file
    let audio_content = b"fake mp3 content for testing";
    let source_file = temp_dir.path().join("test_song.mp3");
    std::fs::write(&source_file, audio_content).unwrap();

    // Save the song to library
    let files = vec![create_file_to_save(
        source_file.to_string_lossy().to_string(),
        "Original Title",
        "Original Artist",
        "Original Album",
        2020,
        1,
    )];
    let save_result = save_to_library(base_path.clone(), files).unwrap();
    assert_eq!(save_result.songs_added, 1);

    // Verify the audio file was copied to the library
    let library = load_library(base_path.clone()).unwrap();
    let song_path = &library.songs[0].path;
    let music_path = std::path::Path::new(&base_path)
        .join("jp3")
        .join("music")
        .join(song_path);
    assert!(music_path.exists(), "Audio file should exist in library");

    // Edit the song (changes album)
    let new_metadata = AudioMetadata {
        title: Some("Original Title".to_string()),
        artist: Some("Original Artist".to_string()),
        album: Some("New Album".to_string()), // Changed album
        year: Some(2021),
        track_number: Some(1),
        duration_secs: Some(180),
        release_mbid: None,
        artist_mbid: None,
        genre: None,
    };
    let edit_result = edit_song_metadata(base_path.clone(), 0, new_metadata).unwrap();
    assert!(edit_result.album_created, "Should create new album");

    // Audio file should still exist after edit
    assert!(
        music_path.exists(),
        "Audio file should still exist after edit"
    );

    // Verify we now have 2 songs (old deleted, new active)
    let stats_before_compact = get_library_stats(base_path.clone()).unwrap();
    assert_eq!(stats_before_compact.total_songs, 2);
    assert_eq!(stats_before_compact.deleted_songs, 1);
    assert_eq!(stats_before_compact.active_songs, 1);

    // Now compact the library
    let compact_result = compact_library(base_path.clone()).unwrap();
    assert_eq!(compact_result.songs_removed, 1, "Should remove 1 deleted song");

    // CRITICAL: Audio file should STILL exist because the new song uses the same path
    assert!(
        music_path.exists(),
        "Audio file should still exist after compact - it's used by the edited song!"
    );

    // Verify the new song still has the correct path and can be loaded
    let library_after = load_library(base_path.clone()).unwrap();
    assert_eq!(library_after.songs.len(), 1);
    assert_eq!(library_after.songs[0].path, *song_path);
    assert_eq!(library_after.songs[0].album_name, "New Album");
}

// =============================================================================
// Duplicate Album Tests
// =============================================================================

#[test]
fn test_same_artist_and_album_name_is_one_album() {
    let (temp_dir, base_path) = setup_test_library();

    // Same album with different case, spacing and year
    let files = vec![
        create_file_to_save(create_dummy_audio_file(&temp_dir, "a.mp3"), "One", "Artist", "SOUR", 2021, 1),
        create_file_to_save(create_dummy_audio_file(&temp_dir, "b.mp3"), "Two", "Artist", " sour ", 2022, 2),
    ];
    let result = save_to_library(base_path.clone(), files).unwrap();
    assert_eq!(result.albums_added, 1);

    // A later upload reuses it too
    let later = vec![create_file_to_save(
        create_dummy_audio_file(&temp_dir, "c.mp3"), "Three", "Artist", "Sour", 2021, 3,
    )];
    assert_eq!(save_to_library(base_path.clone(), later).unwrap().albums_added, 0);
    assert_eq!(load_library(base_path).unwrap().albums.len(), 1);
}

#[test]
fn test_edit_album_rejects_duplicate_name_for_same_artist() {
    let (temp_dir, base_path) = setup_test_library();

    let files = vec![
        create_file_to_save(create_dummy_audio_file(&temp_dir, "a.mp3"), "One", "Artist", "First", 2020, 1),
        create_file_to_save(create_dummy_audio_file(&temp_dir, "b.mp3"), "Two", "Artist", "Second", 2021, 1),
        create_file_to_save(create_dummy_audio_file(&temp_dir, "c.mp3"), "Three", "Other", "Third", 2021, 1),
    ];
    save_to_library(base_path.clone(), files).unwrap();

    // Renaming "Second" to "first" would give Artist two albums with the same name
    let err = edit_album(base_path.clone(), 1, "first".into(), "Artist".into(), Some(1999)).unwrap_err();
    assert!(err.contains("already has an album"), "{}", err);

    // Moving "Third" to Artist under the taken name is rejected as well
    assert!(edit_album(base_path.clone(), 2, "First".into(), "Artist".into(), None).is_err());

    // Still allowed: the same name for another artist, and changing only case or year
    assert!(edit_album(base_path.clone(), 1, "First".into(), "Other".into(), None).is_ok());
    assert!(edit_album(base_path.clone(), 0, "FIRST".into(), "Artist".into(), Some(2001)).is_ok());

    let library = load_library(base_path).unwrap();
    let names: Vec<&str> = library.albums.iter().map(|album| album.name.as_str()).collect();
    assert_eq!(names, ["FIRST", "First", "Third"]);
}

// =============================================================================
// Move Songs Between Albums Tests
// =============================================================================

#[test]
fn test_move_songs_to_album() {
    let (temp_dir, base_path) = setup_test_library();

    let files = vec![
        create_file_to_save(create_dummy_audio_file(&temp_dir, "a.mp3"), "drivers license", "Olivia", "drivers license", 2021, 1),
        create_file_to_save(create_dummy_audio_file(&temp_dir, "b.mp3"), "good 4 u", "Olivia Rodrigo", "SOUR", 2021, 6),
        create_file_to_save(create_dummy_audio_file(&temp_dir, "c.mp3"), "good 4 u", "Olivia", "Single", 2021, 1),
    ];
    save_to_library(base_path.clone(), files).unwrap();
    let playlist_id = create_playlist(base_path.clone(), "Mix".into(), vec![0, 1]).unwrap().playlist_id;

    // Song 2 is skipped: SOUR (album 1) already has a song with that title
    let result = move_songs_to_album(base_path.clone(), vec![0, 2], 1).unwrap();
    assert_eq!((result.songs_moved, result.songs_skipped), (1, 1));
    assert_eq!(result.album_name, "SOUR");

    // The moved song keeps its ID and file, and takes the album's artist
    let library = load_library(base_path.clone()).unwrap();
    let moved = library.songs.iter().find(|song| song.id == 0).unwrap();
    assert_eq!(moved.album_name, "SOUR");
    assert_eq!(moved.artist_name, "Olivia Rodrigo");
    assert_eq!(load_playlist(base_path.clone(), playlist_id).unwrap().song_ids, vec![0, 1]);

    // The emptied album is hidden, then removed from library.bin by compaction
    let names: Vec<&str> = library.albums.iter().map(|album| album.name.as_str()).collect();
    assert_eq!(names, ["SOUR", "Single"]);
    assert_eq!(compact_library(base_path.clone()).unwrap().albums_removed, 1);
    assert_eq!(load_library(base_path.clone()).unwrap().songs.len(), 3);

    // Unknown songs or albums are rejected
    assert!(move_songs_to_album(base_path.clone(), vec![99], 0).is_err());
    assert!(move_songs_to_album(base_path, vec![0], 99).is_err());
}

#[test]
fn test_move_songs_to_new_album() {
    let (temp_dir, base_path) = setup_test_library();

    let files = vec![
        create_file_to_save(create_dummy_audio_file(&temp_dir, "a.mp3"), "drivers license", "Olivia", "drivers license", 2021, 1),
        create_file_to_save(create_dummy_audio_file(&temp_dir, "b.mp3"), "deja vu", "Olivia", "deja vu", 2021, 1),
    ];
    save_to_library(base_path.clone(), files).unwrap();

    // Creates both the album and the artist, with surrounding spaces ignored
    let result = move_songs_to_new_album(
        base_path.clone(), vec![0], " SOUR ".into(), "Olivia Rodrigo".into(), Some(2021),
    ).unwrap();
    assert_eq!((result.songs_moved, result.album_name.as_str()), (1, "SOUR"));

    // The same artist and album name again reuses that album instead of adding a second
    move_songs_to_new_album(base_path.clone(), vec![1], "sour".into(), "Olivia Rodrigo".into(), None).unwrap();

    let library = load_library(base_path.clone()).unwrap();
    assert_eq!(library.albums.len(), 1);
    assert_eq!((library.albums[0].name.as_str(), library.albums[0].year), ("SOUR", 2021));
    assert!(library.songs.iter().all(|song| song.album_name == "SOUR" && song.artist_name == "Olivia Rodrigo"));

    assert!(move_songs_to_new_album(base_path, vec![0], " ".into(), "Olivia".into(), None).is_err());
}

// =============================================================================
// Duplicate Artist Tests
// =============================================================================

#[test]
fn test_artist_name_in_different_case_is_one_artist() {
    let (temp_dir, base_path) = setup_test_library();

    let files = vec![
        create_file_to_save(create_dummy_audio_file(&temp_dir, "a.mp3"), "One", "tricot", "THE", 2013, 1),
        create_file_to_save(create_dummy_audio_file(&temp_dir, "b.mp3"), "Two", " Tricot ", "the", 2013, 2),
        create_file_to_save(create_dummy_audio_file(&temp_dir, "c.mp3"), "Three", "Other", "Album", 2020, 1),
    ];
    let result = save_to_library(base_path.clone(), files).unwrap();
    assert_eq!((result.artists_added, result.albums_added), (2, 2));

    // Moving to a new album and editing an album reuse the artist too
    move_songs_to_new_album(base_path.clone(), vec![2], "New".into(), "TRICOT".into(), None).unwrap();
    assert!(!edit_album(base_path.clone(), 0, "THE".into(), "Tricot".into(), None).unwrap().artist_created);

    let library = load_library(base_path.clone()).unwrap();
    assert_eq!(library.artists.len(), 1);
    assert!(library.songs.iter().all(|song| song.artist_name == "tricot"));

    // Renaming another artist to a taken name is rejected; fixing the case of your own is allowed
    let other = vec![create_file_to_save(create_dummy_audio_file(&temp_dir, "d.mp3"), "Four", "Other", "Album", 2020, 2)];
    save_to_library(base_path.clone(), other).unwrap();
    assert!(edit_artist(base_path.clone(), 1, "TRICOT".into()).is_err());
    assert!(edit_artist(base_path.clone(), 0, "Tricot".into()).is_ok());
    assert_eq!(load_library(base_path).unwrap().artists[0].name, "Tricot");
}

// =============================================================================
// Fingerprint Duplicate Tests
// =============================================================================

/// Size in bytes of the dummy audio written by `create_dummy_audio_file`.
fn dummy_size(name: &str) -> u64 {
    format!("fake audio data for {}", name).len() as u64
}

#[test]
fn test_saved_song_is_found_as_exact_duplicate() {
    let (temp_dir, base_path) = setup_test_library();
    let source = create_dummy_audio_file(&temp_dir, "song.mp3");
    let file = with_fingerprint(create_file_to_save(source, "Song", "Artist", "Album", 2020, 1), "180:AQAD");
    let saved = save_to_library(base_path.clone(), vec![file]).unwrap();

    let duplicate = find_duplicate(&base_path, "180:AQAD", dummy_size("song.mp3")).unwrap();

    assert_eq!(duplicate.kind, DuplicateKind::Exact);
    assert_eq!(duplicate.song_id, saved.song_ids[0]);
    assert_eq!(duplicate.title, "Song");
}

#[test]
fn test_same_fingerprint_with_different_size_is_possible_duplicate() {
    let (temp_dir, base_path) = setup_test_library();
    let source = create_dummy_audio_file(&temp_dir, "song.mp3");
    let file = with_fingerprint(create_file_to_save(source, "Song", "Artist", "Album", 2020, 1), "180:AQAD");
    save_to_library(base_path.clone(), vec![file]).unwrap();

    let duplicate = find_duplicate(&base_path, "180:AQAD", dummy_size("song.mp3") + 1).unwrap();

    assert_eq!(duplicate.kind, DuplicateKind::Possible);
}

#[test]
fn test_unknown_fingerprint_and_uninitialised_library_have_no_duplicate() {
    let (temp_dir, base_path) = setup_test_library();
    let source = create_dummy_audio_file(&temp_dir, "song.mp3");
    let file = with_fingerprint(create_file_to_save(source, "Song", "Artist", "Album", 2020, 1), "180:AQAD");
    save_to_library(base_path.clone(), vec![file]).unwrap();

    assert!(find_duplicate(&base_path, "200:ZZZZ", dummy_size("song.mp3")).is_none());
    assert!(find_duplicate("/no/such/library", "180:AQAD", 1).is_none());
}

#[test]
fn test_deleted_song_is_not_a_duplicate_and_can_be_readded() {
    let (temp_dir, base_path) = setup_test_library();
    let source = create_dummy_audio_file(&temp_dir, "song.mp3");
    let file = with_fingerprint(create_file_to_save(source, "Song", "Artist", "Album", 2020, 1), "180:AQAD");
    let saved = save_to_library(base_path.clone(), vec![file.clone()]).unwrap();

    delete_songs(base_path.clone(), saved.song_ids).unwrap();
    assert!(find_duplicate(&base_path, "180:AQAD", dummy_size("song.mp3")).is_none());

    let result = save_to_library(base_path.clone(), vec![file]).unwrap();
    assert_eq!(result.files_saved, 1);
    assert!(find_duplicate(&base_path, "180:AQAD", dummy_size("song.mp3")).is_some());
}

#[test]
fn test_reused_audio_path_drops_the_old_fingerprint() {
    let (temp_dir, base_path) = setup_test_library();
    let first = create_dummy_audio_file(&temp_dir, "first.mp3");
    let second = create_dummy_audio_file(&temp_dir, "second.mp3");

    let saved = save_to_library(
        base_path.clone(),
        vec![with_fingerprint(create_file_to_save(first, "First", "Artist", "Album", 2020, 1), "180:AQAD")],
    )
    .unwrap();
    delete_songs(base_path.clone(), saved.song_ids).unwrap();

    // Saved without a fingerprint into the path the deleted song used
    save_to_library(
        base_path.clone(),
        vec![create_file_to_save(second, "Second", "Artist", "Album", 2020, 2)],
    )
    .unwrap();

    assert!(find_duplicate(&base_path, "180:AQAD", dummy_size("first.mp3")).is_none());
}

#[test]
fn test_backfill_only_attempts_songs_without_a_fingerprint() {
    let (temp_dir, base_path) = setup_test_library();
    let known = create_dummy_audio_file(&temp_dir, "known.mp3");
    let unknown = create_dummy_audio_file(&temp_dir, "unknown.mp3");
    save_to_library(
        base_path.clone(),
        vec![
            with_fingerprint(create_file_to_save(known, "Known", "Artist", "Album", 2020, 1), "180:AQAD"),
            create_file_to_save(unknown, "Unknown", "Artist", "Album", 2020, 2),
        ],
    )
    .unwrap();

    // The dummy file is not real audio, so the one song that is attempted fails
    let result = tauri::async_runtime::block_on(backfill_fingerprints(base_path.clone(), 0, 10)).unwrap();
    assert_eq!((result.fingerprinted, result.failed, result.remaining), (0, 1, 1));

    // Skipping past the failed song leaves nothing to attempt
    let result = tauri::async_runtime::block_on(backfill_fingerprints(base_path.clone(), 1, 10)).unwrap();
    assert_eq!((result.fingerprinted, result.failed, result.remaining), (0, 0, 1));
}

#[test]
fn test_list_audio_files_finds_nested_audio_and_ignores_the_rest() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    let root = temp_dir.path();
    std::fs::create_dir_all(root.join("b/deep")).unwrap();
    std::fs::create_dir_all(root.join(".hidden")).unwrap();
    for file in ["a.mp3", "b/deep/c.FLAC", "b/notes.txt", ".hidden/d.mp3", ".e.mp3"] {
        std::fs::write(root.join(file), "x").unwrap();
    }

    let found = list_audio_files(root.to_string_lossy().to_string()).unwrap();

    let expected: Vec<String> = ["a.mp3", "b/deep/c.FLAC"]
        .iter()
        .map(|f| root.join(f).to_string_lossy().to_string())
        .collect();
    assert_eq!(found, expected);
    assert!(list_audio_files("/no/such/folder".to_string()).is_err());
}

#[test]
fn test_save_to_playlist_includes_existing_songs_without_copying_them() {
    let (temp_dir, base_path) = setup_test_library();
    let source = create_dummy_audio_file(&temp_dir, "song.mp3");
    let saved = save_to_library(
        base_path.clone(),
        vec![create_file_to_save(source, "Song", "Artist", "Album", 2020, 1)],
    )
    .unwrap();
    let existing_id = saved.song_ids[0];

    let files: Vec<FileToSaveWithPlaylist> = Vec::new();
    let result = save_to_playlist(
        base_path.clone(),
        "Matches".to_string(),
        files,
        Some(vec![existing_id, existing_id]),
    )
    .unwrap();

    assert_eq!(result.files_saved, 0);
    assert_eq!(load_playlist(base_path.clone(), result.playlist_id).unwrap().song_ids, vec![existing_id]);
    assert_eq!(load_library(base_path).unwrap().songs.len(), 1);
}

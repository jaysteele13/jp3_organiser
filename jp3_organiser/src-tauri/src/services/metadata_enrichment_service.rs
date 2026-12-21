//! Metadata enrichment service for audio files.
//!
//! The metadata enrichment pipeline, in two halves:
//! - `fingerprint_file` (local): validate the extension, then fingerprint with fpcalc
//! - `lookup_metadata` (network): look the fingerprint up in AcoustID and rank the results
//!
//! They are separate so a file already in the library can be recognised by its
//! fingerprint without paying for the AcoustID lookup.
//!
//! # Extensibility
//!
//! To add a new enrichment step (e.g., genre lookup, additional APIs):
//! 1. Create a new service in `services/`
//! 2. Add a step in `lookup_metadata()` after the existing steps
//! 3. No changes needed in the command layer (`commands/audio.rs`)
//!
//! # Rate Limiting
//!
//! Rate limiting is handled by the caller (command layer), not this service.
//! The service processes a single file and returns immediately.

use crate::models::{MetadataSource, MetadataStatus, ProcessedAudioFingerprint, TrackedAudioFile};
use crate::services::fingerprint_service;
use crate::services::fingerprint_store::{make_fingerprint, split_fingerprint};
use super::musicbrainz_service::GenreVote;
use crate::services::metadata_ranking_service;
use std::{collections::HashMap, sync::{Arc, Mutex}};

#[derive(Clone, Default)]
/// MusicBrainz genre votes by artist or release-group MBID, shared across one upload.
pub(crate) struct GenreCache(Arc<Mutex<HashMap<String, Vec<GenreVote>>>>);

impl GenreCache {
    async fn lookup_with(
        &self,
        id: &str,
        request: impl std::future::Future<Output = Result<Vec<GenreVote>, String>>,
    ) -> Result<Vec<GenreVote>, String> {
        if let Some(votes) = self.0.lock().unwrap().get(id).cloned() {
            log::debug!(target: "jp3_genre", "Reusing cached genres mbid={id} votes={votes:?}");
            return Ok(votes);
        }
        let votes = request.await?;
        self.0.lock().unwrap().insert(id.to_owned(), votes.clone());
        Ok(votes)
    }
}

/// File extensions supported for metadata enrichment.
pub const SUPPORTED_EXTENSIONS: &[&str] = &["mp3", "wav", "flac", "m4a", "ogg", "opus"];

/// Validate the extension and fingerprint the file with fpcalc (no network).
///
/// On success `fingerprint` is set. On failure `error_message` is set and
/// `fingerprint` stays `None`.
pub fn fingerprint_file(tracked_file: TrackedAudioFile) -> TrackedAudioFile {
    let mut file = tracked_file;

    if !SUPPORTED_EXTENSIONS.contains(&file.file_extension.as_str()) {
        log::warn!(target: "jp3_fingerprint", "Unsupported file format: {} ({})", file.file_extension, file.file_name);
        file.metadata_status = MetadataStatus::Error;
        file.error_message = Some(format!("Unsupported file format: .{}", file.file_extension));
        return file;
    }

    log::debug!(target: "jp3_fingerprint", "Fingerprinting file: {}", file.file_name);

    let audio_fingerprint =
        fingerprint_service::process_audio_fingerprint(&file.file_path, file.tracking_id.clone());

    if audio_fingerprint.fingerprint_status == MetadataStatus::Failed {
        log::warn!(target: "jp3_fingerprint", "Fingerprint failed for {}", file.file_name);
        file.error_message = audio_fingerprint.error_message;
        return file;
    }

    file.fingerprint = Some(make_fingerprint(
        audio_fingerprint.duration_seconds,
        &audio_fingerprint.fingerprint_id,
    ));
    file
}

/// Look up a fingerprinted file in AcoustID and fill in the best metadata match.
///
/// On any failure, sets the error_message field and returns the file as it was.
pub async fn lookup_metadata(tracked_file: TrackedAudioFile) -> TrackedAudioFile {
    lookup_metadata_with_genres(tracked_file, &GenreCache::default(), None).await
}

pub(crate) async fn lookup_metadata_with_genres(tracked_file: TrackedAudioFile, cache: &GenreCache, app: Option<&tauri::AppHandle>) -> TrackedAudioFile {
    let mut file = tracked_file;

    let Some((duration_seconds, chromaprint)) =
        file.fingerprint.as_deref().and_then(split_fingerprint)
    else {
        file.error_message = Some("File has no fingerprint to look up".to_string());
        return file;
    };
    let audio_fingerprint = ProcessedAudioFingerprint {
        fingerprint_id: chromaprint.to_string(),
        tracking_id: file.tracking_id.clone(),
        fingerprint_status: MetadataStatus::Success,
        error_message: None,
        duration_seconds,
    };

    log::debug!(target: "jp3_acoustid", "Looking up {} in AcoustID", file.file_name);

    match fingerprint_service::lookup_acoustid(&audio_fingerprint).await {
        Ok(result_json) => {
            match metadata_ranking_service::extract_selected_match(&result_json) {
                Ok((mut extracted_metadata, selected)) => {
                    log::debug!(target: "jp3_genre", "Genre match title={:?} artist={:?} recording_mbid={:?} artist_mbid={:?} eligible_release_group_mbid={:?}", extracted_metadata.title, extracted_metadata.artist, selected.recording_id, selected.artist_id, selected.release_group_id);
                    extracted_metadata.genre = match file.metadata.genre.take() {
                        Some(genre) => {
                            log::debug!(target: "jp3_genre", "Keeping explicit genre={genre:?}; skipping lookup");
                            Some(genre)
                        }
                        None => {
                            let mut votes = Vec::new();
                            let genre = match tokio::time::timeout(
                                std::time::Duration::from_secs(5),
                                suggest_genre(&selected, cache, &mut votes, |entity, id| async move {
                                    super::musicbrainz_service::lookup_genres(&id, entity).await.inspect_err(|error| {
                                        log::debug!(target: "jp3_genre", "MusicBrainz lookup failed {entity}_mbid={id} error={error:?}");
                                    })
                                }),
                            ).await {
                                Ok(genre) => genre,
                                Err(_) => {
                                    log::debug!(target: "jp3_genre", "Genre lookup exceeded the 5-second budget (including rate-limit wait)");
                                    None
                                }
                            };
                            log::debug!(target: "jp3_genre", "Genre result recording_mbid={:?} genre={genre:?}", selected.recording_id);
                            if let (Some(app), Some(recording)) = (app, selected.recording_id.as_deref()) {
                                crate::genre_review::record_sample(app, recording, &votes);
                            }
                            genre.map(Some)
                        }
                    };
                    file.metadata = extracted_metadata;
                    file.metadata_source = MetadataSource::Fingerprint;
                    file.update_status();
                    log::info!(
                        target: "jp3_acoustid",
                        "Matched {}: {:?} by {:?}",
                        file.file_name,
                        file.metadata.title,
                        file.metadata.artist
                    );
                }
                Err(e) => {
                    log::warn!(
                        target: "jp3_acoustid",
                        "No usable AcoustID match for {}: {}",
                        file.file_name,
                        e
                    );
                    file.error_message = Some(format!("Metadata extraction failed: {}", e));
                }
            }
        }
        Err(e) => {
            log::warn!(target: "jp3_acoustid", "AcoustID lookup failed for {}: {}", file.file_name, e);
            file.error_message = Some(format!("AcoustID lookup failed: {}", e));
        }
    }

    file
}

async fn suggest_genre<F: std::future::Future<Output = Result<Vec<GenreVote>, String>>>(
    selected: &metadata_ranking_service::GenreMatch,
    cache: &GenreCache,
    sample: &mut Vec<GenreVote>,
    lookup: impl Fn(&'static str, String) -> F,
) -> Option<String> {
    use super::musicbrainz_service::select_genre;

    // Artist first: artist genres are far better populated on MusicBrainz and cover compilations.
    for (entity, id) in [("artist", &selected.artist_id), ("release-group", &selected.release_group_id)] {
        let Some(id) = id.as_deref() else { continue };
        let Ok(votes) = cache.lookup_with(id, lookup(entity, id.to_owned())).await else { continue };
        let genre = select_genre(&votes).map(str::to_owned);
        sample.extend(votes);
        if genre.is_some() {
            log::debug!(target: "jp3_genre", "Genre {genre:?} from {entity} mbid={id}");
            return genre;
        }
    }
    None
}

/// Run both halves: fingerprint the file, then look it up in AcoustID.
pub async fn enrich_from_fingerprint(tracked_file: TrackedAudioFile) -> TrackedAudioFile {
    enrich_with_genres(tracked_file, &GenreCache::default(), None).await
}

pub(crate) async fn enrich_with_genres(tracked_file: TrackedAudioFile, cache: &GenreCache, app: Option<&tauri::AppHandle>) -> TrackedAudioFile {
    let file = fingerprint_file(tracked_file);
    if file.fingerprint.is_none() {
        return file;
    }
    lookup_metadata_with_genres(file, cache, app).await
}

#[cfg(test)]
#[test]
fn genre_cache_keeps_definitive_misses_but_not_errors() {
    tauri::async_runtime::block_on(async {
        let cache = GenreCache::default();
        assert!(cache.lookup_with("album", async { Err("503".into()) }).await.is_err());
        assert!(cache.lookup_with("album", async { Ok(vec![]) }).await.unwrap().is_empty());
        let votes = cache.lookup_with("album", async { panic!("cached miss must not request again") }).await.unwrap();
        assert!(votes.is_empty());
    });
}

#[cfg(test)]
#[test]
fn genre_suggestion_tries_artist_then_album_and_caches_each() {
    use metadata_ranking_service::GenreMatch;
    use std::cell::RefCell;

    fn song(artist: Option<&str>, album: Option<&str>) -> GenreMatch {
        GenreMatch { recording_id: Some("song".into()), artist_id: artist.map(Into::into), release_group_id: album.map(Into::into) }
    }
    fn votes(name: &str) -> Vec<GenreVote> {
        vec![GenreVote { name: name.into(), count: 5 }]
    }

    tauri::async_runtime::block_on(async {
        let cache = GenreCache::default();
        let mut sample = Vec::new();
        let calls = RefCell::new(Vec::new());
        // Only the returned future is a network request; it runs only on a cache miss.
        let record = |entity: &'static str, id: String| {
            let calls = &calls;
            async move { calls.borrow_mut().push((entity, id)) }
        };

        // Artist genre wins; the second song reuses the cached artist and never asks for the album.
        for _ in 0..2 {
            assert_eq!(suggest_genre(&song(Some("artist"), Some("album")), &cache, &mut sample, |entity, id| {
                let call = record(entity, id);
                async { call.await; Ok(votes("ALT_ROCK")) }
            }).await.as_deref(), Some("alternative-rock"));
        }
        assert_eq!(*calls.borrow(), [("artist", "artist".to_owned())]);

        // No artist genre (or a failed artist request) falls back to the album.
        calls.borrow_mut().clear();
        assert_eq!(suggest_genre(&song(Some("quiet"), Some("album-2")), &cache, &mut sample, |entity, id| {
            let call = record(entity, id);
            async move { call.await; Ok(if entity == "artist" { vec![] } else { votes("jazz") }) }
        }).await.as_deref(), Some("jazz"));
        assert_eq!(*calls.borrow(), [("artist", "quiet".to_owned()), ("release-group", "album-2".to_owned())]);
        assert_eq!(suggest_genre(&song(Some("down"), Some("album-3")), &cache, &mut sample, |entity, _| async move {
            if entity == "artist" { Err("503".into()) } else { Ok(votes("rock")) }
        }).await.as_deref(), Some("rock"));

        assert_eq!(suggest_genre(&song(None, None), &cache, &mut sample, |_, _| async { panic!("nothing to look up") }).await, None);
        assert!(tokio::time::timeout(std::time::Duration::from_millis(1), suggest_genre(&song(Some("slow"), None), &cache, &mut sample, |_, _| std::future::pending())).await.is_err());
    });
}

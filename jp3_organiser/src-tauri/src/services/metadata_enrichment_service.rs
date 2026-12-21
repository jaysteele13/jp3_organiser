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
pub(crate) struct AlbumGenreCache(Arc<Mutex<HashMap<String, Vec<GenreVote>>>>);

impl AlbumGenreCache {
    async fn lookup_with(
        &self,
        id: &str,
        request: impl std::future::Future<Output = Result<Vec<GenreVote>, String>>,
    ) -> Result<Vec<GenreVote>, String> {
        if let Some(votes) = self.0.lock().unwrap().get(id).cloned() {
            log::debug!(target: "jp3_genre", "Reusing cached release-group genres mbid={id} votes={votes:?}");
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
        log::warn!("Unsupported file format: {}", file.file_extension);
        file.metadata_status = MetadataStatus::Error;
        file.error_message = Some(format!("Unsupported file format: .{}", file.file_extension));
        return file;
    }

    log::info!("Fingerprinting file: {} (ext: {})", file.file_name, file.file_extension);

    let audio_fingerprint =
        fingerprint_service::process_audio_fingerprint(&file.file_path, file.tracking_id.clone());

    if audio_fingerprint.fingerprint_status == MetadataStatus::Failed {
        log::error!("Fingerprint processing failed for file: {}", file.file_path);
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
    lookup_metadata_with_genres(tracked_file, &AlbumGenreCache::default(), None).await
}

pub(crate) async fn lookup_metadata_with_genres(tracked_file: TrackedAudioFile, cache: &AlbumGenreCache, app: Option<&tauri::AppHandle>) -> TrackedAudioFile {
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

    log::info!("Calling AcoustID API for file: {}", file.file_name);

    match fingerprint_service::lookup_acoustid(&audio_fingerprint).await {
        Ok(result_json) => {
            match metadata_ranking_service::extract_selected_match(&result_json) {
                Ok((mut extracted_metadata, selected)) => {
                    log::debug!(target: "jp3_genre", "Genre match title={:?} artist={:?} recording_mbid={:?} eligible_release_group_mbid={:?}", extracted_metadata.title, extracted_metadata.artist, selected.recording_id, selected.release_group_id);
                    extracted_metadata.genre = match file.metadata.genre.take() {
                        Some(genre) => {
                            log::debug!(target: "jp3_genre", "Keeping explicit genre={genre:?}; skipping lookup");
                            Some(genre)
                        }
                        None => {
                            let mut votes = Vec::new();
                            let genre = match tokio::time::timeout(
                                std::time::Duration::from_secs(5),
                                suggest_genre(&selected, cache, &mut votes, |id, album| async move {
                                    super::musicbrainz_service::lookup_genres(&id, album).await.inspect_err(|error| {
                                        log::debug!(target: "jp3_genre", "MusicBrainz lookup failed mbid={id} release_group={album} error={error:?}");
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
                    log::info!("Final metadata: {:?}", file.metadata);
                }
                Err(e) => {
                    log::error!(
                        "Failed to extract metadata from AcoustID for file: {}: {}",
                        file.file_name,
                        e
                    );
                    file.error_message = Some(format!("Metadata extraction failed: {}", e));
                }
            }
        }
        Err(e) => {
            log::error!("AcoustID lookup failed for file: {}: {}", file.file_name, e);
            file.error_message = Some(format!("AcoustID lookup failed: {}", e));
        }
    }

    file
}

async fn suggest_genre<F: std::future::Future<Output = Result<Vec<GenreVote>, String>>>(
    selected: &metadata_ranking_service::GenreMatch,
    cache: &AlbumGenreCache,
    sample: &mut Vec<GenreVote>,
    mut lookup: impl FnMut(String, bool) -> F,
) -> Option<String> {
    use super::musicbrainz_service::select_genre;

    let Some(recording_id) = selected.recording_id.as_deref() else {
        log::debug!(target: "jp3_genre", "Skipping genre lookup: AcoustID match had no recording MBID");
        return None;
    };
    let recording_votes = lookup(recording_id.to_owned(), false).await.ok()?;
    let genre = select_genre(&recording_votes);
    sample.extend(recording_votes);
    if let Some(genre) = genre {
        return Some(genre.to_owned());
    }
    log::debug!(target: "jp3_genre", "No catalogued positive-vote genre on recording mbid={recording_id}");
    let Some(release_group_id) = selected.release_group_id.as_deref() else {
        log::debug!(target: "jp3_genre", "Skipping fallback: AcoustID match had no eligible release group MBID");
        return None;
    };
    let album_votes = cache.lookup_with(release_group_id, lookup(release_group_id.to_owned(), true)).await.ok()?;
    let genre = select_genre(&album_votes);
    sample.extend(album_votes);
    genre.map(str::to_owned)
}

/// Run both halves: fingerprint the file, then look it up in AcoustID.
pub async fn enrich_from_fingerprint(tracked_file: TrackedAudioFile) -> TrackedAudioFile {
    enrich_with_genres(tracked_file, &AlbumGenreCache::default(), None).await
}

pub(crate) async fn enrich_with_genres(tracked_file: TrackedAudioFile, cache: &AlbumGenreCache, app: Option<&tauri::AppHandle>) -> TrackedAudioFile {
    let file = fingerprint_file(tracked_file);
    if file.fingerprint.is_none() {
        return file;
    }
    lookup_metadata_with_genres(file, cache, app).await
}

#[cfg(test)]
#[test]
fn genre_album_cache_keeps_definitive_misses_but_not_errors() {
    tauri::async_runtime::block_on(async {
        let cache = AlbumGenreCache::default();
        assert!(cache.lookup_with("album", async { Err("503".into()) }).await.is_err());
        assert!(cache.lookup_with("album", async { Ok(vec![]) }).await.unwrap().is_empty());
        let votes = cache.lookup_with("album", async { panic!("cached miss must not request again") }).await.unwrap();
        assert!(votes.is_empty());
    });
}

#[cfg(test)]
#[test]
fn genre_suggestion_uses_recording_then_reuses_only_matched_album() {
    use metadata_ranking_service::GenreMatch;

    tauri::async_runtime::block_on(async {
        let cache = AlbumGenreCache::default();
        let mut sample = Vec::new();
        let selected = GenreMatch { recording_id: Some("recording".into()), release_group_id: Some("release-group".into()) };
        let vote = |name: &str| GenreVote { name: name.into(), count: 5 };
        assert_eq!(suggest_genre(&selected, &cache, &mut sample, |id, album| async move {
            assert_eq!(id, "recording");
            assert!(!album);
            Ok(vec![vote("ALT_ROCK")])
        }).await.as_deref(), Some("alternative-rock"));

        for recording_id in ["first", "second"] {
            let selected = GenreMatch { recording_id: Some(recording_id.into()), release_group_id: selected.release_group_id.clone() };
            assert_eq!(suggest_genre(&selected, &cache, &mut sample, |id, album| async move {
                if album {
                    assert_eq!(recording_id, "first");
                    assert_eq!(id, "release-group");
                    Ok(vec![vote("jazz")])
                } else {
                    Ok(vec![vote("uncatalogued")])
                }
            }).await.as_deref(), Some("jazz"));
        }

        assert_eq!(suggest_genre(&selected, &cache, &mut sample, |_, album| async move {
            assert!(!album);
            Err("503".into())
        }).await, None);
        let missing = GenreMatch { recording_id: None, release_group_id: selected.release_group_id.clone() };
        assert_eq!(suggest_genre(&missing, &cache, &mut sample, |_, _| async { panic!("no recording to look up") }).await, None);
        assert!(tokio::time::timeout(std::time::Duration::from_millis(1), suggest_genre(&selected, &cache, &mut sample, |_, _| std::future::pending())).await.is_err());
    });
}

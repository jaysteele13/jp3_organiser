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
use crate::services::metadata_ranking_service;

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
            match metadata_ranking_service::extract_metadata_from_acoustic_json(&result_json) {
                Ok(extracted_metadata) => {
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

/// Run both halves: fingerprint the file, then look it up in AcoustID.
pub async fn enrich_from_fingerprint(tracked_file: TrackedAudioFile) -> TrackedAudioFile {
    let file = fingerprint_file(tracked_file);
    if file.fingerprint.is_none() {
        return file;
    }
    lookup_metadata(file).await
}

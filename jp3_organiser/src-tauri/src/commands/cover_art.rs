//! Cover art Tauri commands.
//!
//! Commands for fetching and managing album and artist cover art.
//! 
//! Album covers are fetched from Cover Art Archive using MusicBrainz Release IDs.
//! Artist covers are fetched from Deezer API by searching artist name (no API key required).
//! 
//! Cover files are named using a hash for stability across library compaction:
//! - Albums: hash of "artist|||album"
//! - Artists: hash of "artist|||artist" (uses "artist" as second component)

use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::Emitter;

use crate::logging::file_name;

use crate::services::cover_art_service::{self, CoverCandidate, CoverKind};
use crate::services::musicbrainz_service;

/// Result of fetching cover art
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchCoverResult {
    /// Whether the fetch was successful
    pub success: bool,
    /// Path to the cached cover image (if successful)
    pub path: Option<String>,
    /// Error message (if failed)
    pub error: Option<String>,
    /// Whether the cover was already cached
    pub was_cached: bool,
}

/// Result of getting cover path
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetCoverPathResult {
    /// Whether cover exists
    pub exists: bool,
    /// Path to cover (if exists)
    pub path: Option<String>,
}

/// Fetch and cache cover art for an album.
///
/// If cover already exists in cache, returns the cached path.
/// Otherwise, fetches from Cover Art Archive using the MBID.
/// If the primary MBID returns no cover art and a fallback MBID is provided,
/// retries with the fallback (typically the AcoustID release MBID).
/// Cover files are named using a hash of artist+album for stability.
///
/// # Arguments
/// * `base_path` - Library base path
/// * `artist` - Artist name (for stable filename generation)
/// * `album` - Album name (for stable filename generation)
/// * `mbid` - Primary MusicBrainz Release ID (from MusicBrainz search)
/// * `fallback_mbid` - Optional AcoustID Release ID (fallback if primary has no cover)
#[tauri::command]
pub async fn fetch_album_cover(
    base_path: String,
    artist: String,
    album: String,
    mbid: String,
    fallback_mbid: Option<String>,
) -> Result<FetchCoverResult, String> {
    log::debug!(
        target: "jp3_cover",
        "fetch_album_cover called: artist=\"{}\", album=\"{}\", mbid={}, fallback_mbid={:?}",
        artist,
        album,
        mbid,
        fallback_mbid
    );

    let albums_dir = Path::new(&base_path).join("jp3").join("assets").join("albums");

    // Check if already cached (using artist+album hash)
    if let Some(path) = cover_art_service::get_cover_path_by_name(&albums_dir, &artist, &album) {
        log::debug!(target: "jp3_cover", "Album cover already cached: {}", file_name(Path::new(&path)));
        return Ok(FetchCoverResult {
            success: true,
            path: Some(path),
            error: None,
            was_cached: true,
        });
    }

    // Ensure albums directory exists
    if !albums_dir.exists() {
        std::fs::create_dir_all(&albums_dir).map_err(|e| {
            log::error!(target: "jp3_cover", "Failed to create albums directory: {}", e);
            format!("Failed to create albums directory: {}", e)
        })?;
    }

    // Fetch and save album cover from Cover Art Archive
    match cover_art_service::fetch_and_save_album_cover(
        &mbid,
        fallback_mbid.as_deref(),
        &albums_dir,
        &artist,
        &album,
    ).await {
        Ok(result) => Ok(FetchCoverResult {
            success: true,
            path: Some(result.path),
            error: None,
            was_cached: false,
        }),
        Err(cover_art_service::CoverArtError::NotFound) => {
            log::info!(target: "jp3_cover", "No album cover art available for MBID: {}", mbid);
            Ok(FetchCoverResult {
                success: false,
                path: None,
                error: Some("No cover art available".to_string()),
                was_cached: false,
            })
        }
        Err(e) => {
            log::error!(target: "jp3_cover", "Failed to fetch album cover art: {}", e);
            Ok(FetchCoverResult {
                success: false,
                path: None,
                error: Some(e.to_string()),
                was_cached: false,
            })
        }
    }
}

/// Fetch and cache cover art for an artist.
///
/// If cover already exists in cache, returns the cached path.
/// Otherwise, fetches from Deezer API by searching the artist name.
/// No MBID or API key required.
/// Cover files are named using a hash of artist name for stability.
///
/// # Arguments
/// * `base_path` - Library base path
/// * `artist` - Artist name (used for search and for stable filename generation)
#[tauri::command]
pub async fn fetch_artist_cover(
    base_path: String,
    artist: String,
) -> Result<FetchCoverResult, String> {
    log::debug!(
        target: "jp3_cover",
        "fetch_artist_cover called: artist=\"{}\"",
        artist,
    );

    let artists_dir = Path::new(&base_path).join("jp3").join("assets").join("artists");

    // Check if already cached (using artist hash - we use "artist" as the album component)
    if let Some(path) = cover_art_service::get_cover_path_by_name(&artists_dir, &artist, "artist") {
        log::debug!(target: "jp3_cover", "Artist cover already cached: {}", file_name(Path::new(&path)));
        return Ok(FetchCoverResult {
            success: true,
            path: Some(path),
            error: None,
            was_cached: true,
        });
    }

    // Ensure artists directory exists
    if !artists_dir.exists() {
        std::fs::create_dir_all(&artists_dir).map_err(|e| {
            log::error!(target: "jp3_cover", "Failed to create artists directory: {}", e);
            format!("Failed to create artists directory: {}", e)
        })?;
    }

    // Fetch and save artist cover from Deezer
    match cover_art_service::fetch_and_save_artist_cover(&artists_dir, &artist).await {
        Ok(result) => Ok(FetchCoverResult {
            success: true,
            path: Some(result.path),
            error: None,
            was_cached: false,
        }),
        Err(cover_art_service::CoverArtError::NotFound) => {
            log::info!(target: "jp3_cover", "No artist cover art available for: {}", artist);
            Ok(FetchCoverResult {
                success: false,
                path: None,
                error: Some("No artist cover available".to_string()),
                was_cached: false,
            })
        }
        Err(e) => {
            log::error!(target: "jp3_cover", "Failed to fetch artist cover art: {}", e);
            Ok(FetchCoverResult {
                success: false,
                path: None,
                error: Some(e.to_string()),
                was_cached: false,
            })
        }
    }
}

/// Fetch and cache album cover art from Deezer as a fallback.
///
/// This is used when CoverArtArchive is unavailable (5xx errors).
/// Searches Deezer by artist + album name — no MBID required.
///
/// # Arguments
/// * `base_path` - Library base path
/// * `artist` - Artist name
/// * `album` - Album name
#[tauri::command]
pub async fn fetch_deezer_album_cover(
    base_path: String,
    artist: String,
    album: String,
) -> Result<FetchCoverResult, String> {
    log::debug!(
        target: "jp3_cover",
        "fetch_deezer_album_cover called: artist=\"{}\", album=\"{}\"",
        artist,
        album
    );

    let albums_dir = Path::new(&base_path).join("jp3").join("assets").join("albums");

    // Check if already cached (using artist+album hash)
    if let Some(path) = cover_art_service::get_cover_path_by_name(&albums_dir, &artist, &album) {
        log::debug!(target: "jp3_cover", "Album cover already cached (Deezer fallback): {}", file_name(Path::new(&path)));
        return Ok(FetchCoverResult {
            success: true,
            path: Some(path),
            error: None,
            was_cached: true,
        });
    }

    // Ensure albums directory exists
    if !albums_dir.exists() {
        std::fs::create_dir_all(&albums_dir).map_err(|e| {
            log::error!(target: "jp3_cover", "Failed to create albums directory: {}", e);
            format!("Failed to create albums directory: {}", e)
        })?;
    }

    // Fetch from Deezer
    match cover_art_service::fetch_and_save_deezer_album_cover(
        &albums_dir,
        &artist,
        &album,
    ).await {
        Ok(result) => Ok(FetchCoverResult {
            success: true,
            path: Some(result.path),
            error: None,
            was_cached: false,
        }),
        Err(cover_art_service::CoverArtError::NotFound) => {
            log::info!(target: "jp3_cover", "No Deezer album cover available for: {} - {}", artist, album);
            Ok(FetchCoverResult {
                success: false,
                path: None,
                error: Some("No cover art available on Deezer".to_string()),
                was_cached: false,
            })
        }
        Err(e) => {
            log::error!(target: "jp3_cover", "Failed to fetch Deezer album cover: {}", e);
            Ok(FetchCoverResult {
                success: false,
                path: None,
                error: Some(e.to_string()),
                was_cached: false,
            })
        }
    }
}

/// Get the cached cover path for an album.
///
/// Returns the path if the cover exists in cache, None otherwise.
/// Uses artist+album hash for stable filename lookup.
///
/// # Arguments
/// * `base_path` - Library base path
/// * `artist` - Artist name
/// * `album` - Album name
#[tauri::command]
pub fn get_album_cover_path(
    base_path: String,
    artist: String,
    album: String,
) -> GetCoverPathResult {
    let album_dir = Path::new(&base_path).join("jp3/assets").join("albums");

    match cover_art_service::get_cover_path_by_name(&album_dir
, &artist, &album) {
        Some(path) => GetCoverPathResult {
            exists: true,
            path: Some(path),
        },
        None => GetCoverPathResult {
            exists: false,
            path: None,
        },
    }
}

/// Read cover image bytes for displaying in frontend.
///
/// This is useful when the frontend needs the raw image data
/// rather than a file path (e.g., for blob URLs).
/// Uses artist+album hash for stable filename lookup.
///
/// # Arguments
/// * `base_path` - Library base path  
/// * `artist` - Artist name
/// * `album` - Album name
#[tauri::command]
pub fn read_album_cover(
    base_path: String,
    artist: String,
    album: String,
) -> Result<Vec<u8>, String> {
    let album_dir = Path::new(&base_path).join("jp3/assets").join("albums");
    let filename = cover_art_service::cover_filename(&artist, &album);
    let cover_path = album_dir.join(format!("{}.jpg", filename));

    if !cover_path.exists() {
        return Err("Cover not found".to_string());
    }

    std::fs::read(&cover_path).map_err(|e| {
        log::error!(target: "jp3_cover", "Failed to read cover file: {}", e);
        format!("Failed to read cover: {}", e)
    })
}

/// Read artist cover image bytes for displaying in frontend.
///
/// This is useful when the frontend needs the raw image data
/// rather than a file path (e.g., for blob URLs).
/// Uses artist hash for stable filename lookup.
///
/// # Arguments
/// * `base_path` - Library base path  
/// * `artist` - Artist name
#[tauri::command]
pub fn read_artist_cover(
    base_path: String,
    artist: String,
) -> Result<Vec<u8>, String> {
    let artist_dir = Path::new(&base_path).join("jp3/assets").join("artists");
    // Use "artist" as the second component for consistency with fetch_artist_cover
    let filename = cover_art_service::cover_filename(&artist, "artist");
    let cover_path = artist_dir.join(format!("{}.jpg", filename));

    if !cover_path.exists() {
        return Err("Artist cover not found".to_string());
    }

    std::fs::read(&cover_path).map_err(|e| {
        log::error!(target: "jp3_cover", "Failed to read artist cover file: {}", e);
        format!("Failed to read artist cover: {}", e)
    })
}


/// Result of searching for a release MBID
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchReleaseMbidResult {
    /// Whether a release was found
    pub found: bool,
    /// MusicBrainz Release ID (MBID)
    pub mbid: Option<String>,
    /// Matched release title
    pub title: Option<String>,
    /// Matched artist name
    pub artist: Option<String>,
    /// Search score (0-100)
    pub score: Option<u32>,
}

/// Search for a release MBID using MusicBrainz API.
///
/// This searches the MusicBrainz database by artist and album name,
/// returning the best matching release MBID for use with Cover Art Archive.
///
/// This is more accurate than using AcoustID's MBID because it uses
/// the user-confirmed album metadata rather than fingerprint matching.
///
/// # Arguments
/// * `artist` - Artist name
/// * `album` - Album/release name
///
/// # Rate Limiting
/// This command respects MusicBrainz's rate limit of 1 request per second.
/// Multiple concurrent calls will be queued automatically.
#[tauri::command]
pub async fn search_album_mbid(artist: String, album: String) -> SearchReleaseMbidResult {
    log::debug!(
        target: "jp3_cover",
        "search_album_mbid called: artist=\"{}\", album=\"{}\"",
        artist,
        album
    );

    match musicbrainz_service::search_release(&artist, &album).await {
        Ok(Some(result)) => {
            log::info!(
                target: "jp3_cover",
                "Found release: \"{}\" by {:?} (MBID: {}, score: {})",
                result.title,
                result.artist,
                result.release_mbid,
                result.score
            );
            SearchReleaseMbidResult {
                found: true,
                mbid: Some(result.release_mbid),
                title: Some(result.title),
                artist: result.artist,
                score: Some(result.score),
            }
        }
        Ok(None) => {
            log::info!(target: "jp3_cover", "No release found for \"{}\" - \"{}\"", artist, album);
            SearchReleaseMbidResult {
                found: false,
                mbid: None,
                title: None,
                artist: None,
                score: None,
            }
        }
        Err(e) => {
            log::error!(target: "jp3_cover", "Search failed: {}", e);
            SearchReleaseMbidResult {
                found: false,
                mbid: None,
                title: None,
                artist: None,
                score: None,
            }
        }
    }
}

/// Batch search for multiple release MBIDs using MusicBrainz API.
///
/// Processes each search sequentially with proper rate limiting.
/// This is more efficient than calling search_album_mbid multiple times
/// as it manages rate limiting internally.
///
/// # Arguments
/// * `queries` - Array of {artist, album} objects to search
///
/// # Returns
/// Array of results in the same order as input queries.
/// Emits `cover-batch-progress` `{ done, total, failed }` after each query.
#[tauri::command]
pub async fn search_album_mbids_batch(
    app: tauri::AppHandle,
    queries: Vec<AlbumQuery>,
) -> Vec<SearchReleaseMbidResult> {
    log::info!(
        target: "jp3_cover",
        "search_album_mbids_batch called with {} queries",
        queries.len()
    );

    let query_tuples: Vec<(String, String)> = queries
        .into_iter()
        .map(|q| (q.artist, q.album))
        .collect();

    let total = query_tuples.len();
    let results = musicbrainz_service::search_releases_batch(&query_tuples, |done, failed| {
        let _ = app.emit("cover-batch-progress", CoverBatchProgress { done, total, failed });
    })
    .await;

    results
        .into_iter()
        .map(|opt| match opt {
            Some(result) => SearchReleaseMbidResult {
                found: true,
                mbid: Some(result.release_mbid),
                title: Some(result.title),
                artist: result.artist,
                score: Some(result.score),
            },
            None => SearchReleaseMbidResult {
                found: false,
                mbid: None,
                title: None,
                artist: None,
                score: None,
            },
        })
        .collect()
}

/// Query structure for batch album MBID search
#[derive(Debug, Clone, serde::Deserialize)]
pub struct AlbumQuery {
    pub artist: String,
    pub album: String,
}

#[derive(Debug, Clone, Serialize)]
struct CoverBatchProgress {
    done: usize,
    total: usize,
    failed: usize,
}

/// Result of clearing cover cache
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearCoverCacheResult {
    /// Whether the operation was successful
    pub success: bool,
    /// Number of album covers cleared
    pub albums_cleared: u32,
    /// Number of artist covers cleared  
    pub artists_cleared: u32,
    /// Error message (if failed)
    pub error: Option<String>,
}

/// Search online for cover images the user can choose from.
///
/// # Arguments
/// * `kind` - "album" or "artist"
/// * `artist` - Artist name
/// * `album` - Album name (ignored for artists)
#[tauri::command]
pub async fn search_cover_candidates(
    kind: String,
    artist: String,
    album: Option<String>,
) -> Result<Vec<CoverCandidate>, String> {
    let kind = CoverKind::parse(&kind)?;
    Ok(cover_art_service::search_cover_candidates(kind, &artist, album.as_deref().unwrap_or("")).await)
}

/// Where the cover for this album or artist is cached.
fn cover_path(base_path: &str, kind: &str, artist: &str, album: Option<&str>) -> Result<PathBuf, String> {
    Ok(CoverKind::parse(kind)?.cover_path(Path::new(base_path), artist, album.unwrap_or("")))
}

/// Save a picked image as the cover, replacing the current one.
///
/// Only `https` URLs from the image hosts the picker offers are accepted.
///
/// # Arguments
/// * `base_path` - Library base path
/// * `kind` - "album" or "artist"
/// * `artist` - Artist name
/// * `album` - Album name (ignored for artists)
/// * `url` - Image URL from `search_cover_candidates` or DiceBear
#[tauri::command]
pub async fn set_cover_from_url(
    base_path: String,
    kind: String,
    artist: String,
    album: Option<String>,
    url: String,
) -> Result<(), String> {
    let cover_path = cover_path(&base_path, &kind, &artist, album.as_deref())?;
    cover_art_service::save_cover_from_url(&cover_path, &url)
        .await
        .map_err(|e| e.to_string())
}

/// Save image bytes as the cover, replacing the current one.
///
/// Used for the placeholder images bundled with the app, which have no web address.
///
/// # Arguments
/// * `base_path` - Library base path
/// * `kind` - "album" or "artist"
/// * `artist` - Artist name
/// * `album` - Album name (ignored for artists)
/// * `bytes` - The image file's contents
#[tauri::command]
pub fn set_cover_from_bytes(
    base_path: String,
    kind: String,
    artist: String,
    album: Option<String>,
    bytes: Vec<u8>,
) -> Result<(), String> {
    let cover_path = cover_path(&base_path, &kind, &artist, album.as_deref())?;
    cover_art_service::write_cover(&cover_path, &bytes).map_err(|e| e.to_string())
}

/// Read a cover's image bytes, for any kind of cover.
///
/// # Arguments
/// * `base_path` - Library base path
/// * `kind` - "album", "artist" or "playlist"
/// * `artist` - Artist name, or the playlist ID for playlists
/// * `album` - Album name (albums only)
#[tauri::command]
pub fn read_cover(
    base_path: String,
    kind: String,
    artist: String,
    album: Option<String>,
) -> Result<Vec<u8>, String> {
    let cover_path = cover_path(&base_path, &kind, &artist, album.as_deref())?;
    std::fs::read(&cover_path).map_err(|e| format!("Failed to read cover: {}", e))
}

/// Remove the cover so the generic placeholder shows again ("No cover").
///
/// # Arguments
/// * `base_path` - Library base path
/// * `kind` - "album" or "artist"
/// * `artist` - Artist name
/// * `album` - Album name (ignored for artists)
#[tauri::command]
pub fn remove_cover(
    base_path: String,
    kind: String,
    artist: String,
    album: Option<String>,
) -> Result<(), String> {
    let cover_path = cover_path(&base_path, &kind, &artist, album.as_deref())?;
    cover_art_service::remove_cover(&cover_path).map_err(|e| e.to_string())
}

/// Clear all cached cover art for albums and artists, and uploaded playlist pictures.
///
/// This safely removes all cached cover images from:
/// - {library_path}/jp3/assets/albums/
/// - {library_path}/jp3/assets/artists/
/// - {library_path}/jp3/assets/playlists/ (not counted in the result)
///
/// The directories are preserved (only .jpg files are deleted).
/// This is useful when API keys were incorrect or corrupted cache needs clearing.
///
/// # Arguments
/// * `base_path` - Library base path
#[tauri::command]
pub fn clear_cover_cache(base_path: String) -> ClearCoverCacheResult {
    log::info!(target: "jp3_cover", "Clearing cover cache");

    let albums_dir = Path::new(&base_path).join("jp3").join("assets").join("albums");
    let artists_dir = Path::new(&base_path).join("jp3").join("assets").join("artists");

    let mut albums_cleared = 0u32;
    let mut artists_cleared = 0u32;

    // Clear album covers
    if albums_dir.exists() {
        match std::fs::read_dir(&albums_dir) {
            Ok(entries) => {
                for entry in entries {
                    if let Ok(entry) = entry {
                        let path = entry.path();
                        if path.is_file() {
                            if let Some(extension) = path.extension() {
                                if extension == "jpg" {
                                    match std::fs::remove_file(&path) {
                                        Ok(_) => {
                                            albums_cleared += 1;
                                            log::debug!(target: "jp3_cover", "Removed album cover: {}", file_name(&path));
                                        }
                                        Err(e) => {
                                            log::error!(target: "jp3_cover", "Failed to remove album cover {}: {}", file_name(&path), e);
                                            return ClearCoverCacheResult {
                                                success: false,
                                                albums_cleared: 0,
                                                artists_cleared: 0,
                                                error: Some(format!("Failed to remove album cover: {}", e)),
                                            };
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                log::info!(target: "jp3_cover", "Cleared {} album covers", albums_cleared);
            }
            Err(e) => {
                log::error!(target: "jp3_cover", "Failed to read albums directory: {}", e);
                return ClearCoverCacheResult {
                    success: false,
                    albums_cleared: 0,
                    artists_cleared: 0,
                    error: Some(format!("Failed to read albums directory: {}", e)),
                };
            }
        }
    } else {
        log::info!(target: "jp3_cover", "No albums cover directory yet");
    }

    // Clear artist covers
    if artists_dir.exists() {
        match std::fs::read_dir(&artists_dir) {
            Ok(entries) => {
                for entry in entries {
                    if let Ok(entry) = entry {
                        let path = entry.path();
                        if path.is_file() {
                            if let Some(extension) = path.extension() {
                                if extension == "jpg" {
                                    match std::fs::remove_file(&path) {
                                        Ok(_) => {
                                            artists_cleared += 1;
                                            log::debug!(target: "jp3_cover", "Removed artist cover: {}", file_name(&path));
                                        }
                                        Err(e) => {
                                            log::error!(target: "jp3_cover", "Failed to remove artist cover {}: {}", file_name(&path), e);
                                            return ClearCoverCacheResult {
                                                success: false,
                                                albums_cleared,
                                                artists_cleared,
                                                error: Some(format!("Failed to remove artist cover: {}", e)),
                                            };
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                log::info!(target: "jp3_cover", "Cleared {} artist covers", artists_cleared);
            }
            Err(e) => {
                log::error!(target: "jp3_cover", "Failed to read artists directory: {}", e);
                return ClearCoverCacheResult {
                    success: false,
                    albums_cleared,
                    artists_cleared: 0,
                    error: Some(format!("Failed to read artists directory: {}", e)),
                };
            }
        }
    } else {
        log::info!(target: "jp3_cover", "No artists cover directory yet");
    }

    // Uploaded playlist pictures are cleared too, so playlists go back to their song covers
    let playlists_dir = Path::new(&base_path).join("jp3").join("assets").join("playlists");
    for entry in std::fs::read_dir(&playlists_dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|extension| extension == "jpg") {
            if let Err(e) = std::fs::remove_file(&path) {
                log::warn!(target: "jp3_cover", "Failed to remove playlist cover {}: {}", file_name(&path), e);
            }
        }
    }

    let total_cleared = albums_cleared + artists_cleared;
    log::info!(target: "jp3_cover", "Cover cache clear complete: {} total files cleared", total_cleared);

    ClearCoverCacheResult {
        success: true,
        albums_cleared,
        artists_cleared,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_the_cover_cache_also_removes_uploaded_playlist_pictures() {
        let library = tempfile::tempdir().unwrap();
        let cover = CoverKind::Playlist.cover_path(library.path(), "1", "");
        cover_art_service::write_cover(&cover, b"jpg").unwrap();

        let result = clear_cover_cache(library.path().to_string_lossy().to_string());

        assert!(result.success);
        assert!(!cover.exists());
    }
}

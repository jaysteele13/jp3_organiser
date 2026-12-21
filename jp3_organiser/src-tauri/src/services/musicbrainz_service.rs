//! MusicBrainz API Service for searching releases and artists.
//!
//! Uses the MusicBrainz API (musicbrainz.org/ws/2) to search for release MBIDs
//! based on artist and album names. This provides more accurate album cover art
//! than relying solely on AcoustID fingerprinting.
//!
//! # Rate Limiting
//! MusicBrainz enforces strict rate limiting: max 1 request per second per IP.
//! Exceeding this will result in ALL requests being blocked (503 errors).
//! We use a global mutex to ensure compliance across all calls.
//!
//! # User-Agent Requirements
//! MusicBrainz requires a meaningful User-Agent header with contact info.
//! Format: "AppName/Version (contact-url-or-email)"

use std::time::{Duration, Instant};

use once_cell::sync::Lazy;
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::genre_catalog;

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct GenreVote {
    pub(crate) name: String,
    pub(crate) count: i32,
}

#[derive(Deserialize)]
struct GenreResponse {
    #[serde(default)]
    genres: Vec<GenreVote>,
    #[serde(default, rename = "secondary-types")]
    secondary_types: Vec<String>,
}

pub(crate) fn select_genre(votes: &[GenreVote]) -> Option<&'static str> {
    votes.iter()
        .filter(|vote| vote.count > 0)
        .filter_map(|vote| Some((vote.count, std::cmp::Reverse(genre_catalog::normalize(&vote.name)?))))
        .max()
        .map(|(_, std::cmp::Reverse(id))| id)
}

/// `entity` is a MusicBrainz entity type such as "artist" or "release-group".
pub(crate) async fn lookup_genres(id: &str, entity: &str) -> Result<Vec<GenreVote>, String> {
    let id = uuid::Uuid::parse_str(id).map_err(|error| error.to_string())?;
    let release_group = entity == "release-group";
    let client = build_client().map_err(|error| error.to_string())?;
    log::debug!(target: "jp3_genre", "MusicBrainz lookup entity={entity} mbid={id}");
    if !cooldown_remaining().is_zero() {
        return Err("MusicBrainz is rate limiting this IP; skipping genre lookup".into());
    }
    enforce_rate_limit().await;
    log::info!(target: "jp3_genre", "HTTP GET musicbrainz.org/ws/2/{entity}/{id}");
    let response = client.get(format!("https://musicbrainz.org/ws/2/{entity}/{id}"))
        .query(&[("inc", "genres"), ("fmt", "json")])
        .send().await.map_err(|error| error.without_url().to_string())?;
    log::debug!(target: "jp3_genre", "MusicBrainz response entity={entity} mbid={id} status={}", response.status().as_u16());
    if response.status() == reqwest::StatusCode::SERVICE_UNAVAILABLE {
        start_cooldown(&response);
        return Err("MusicBrainz rate limited (503)".into());
    }
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    let body: GenreResponse = response.error_for_status().map_err(|error| error.without_url().to_string())?
        .json().await.map_err(|error| error.without_url().to_string())?;
    log::debug!(target: "jp3_genre", "MusicBrainz genres entity={entity} mbid={id} votes={:?} secondary_types={:?}", body.genres, body.secondary_types);
    if release_group && body.secondary_types.iter().any(|kind| kind.eq_ignore_ascii_case("compilation")) {
        log::debug!(target: "jp3_genre", "Skipping compilation release group mbid={id}");
        return Ok(Vec::new());
    }
    Ok(body.genres)
}

#[cfg(test)]
#[test]
fn genre_votes_use_maximum_alias_vote_and_stable_tiebreak() {
    let response: GenreResponse = serde_json::from_str(r#"{"genres":[
        {"name":"alt-rock","count":3}, {"name":"Alternative Rock","count":3},
        {"name":"jazz","count":4}, {"name":"rock","count":4},
        {"name":"pop","count":0}, {"name":"uncatalogued","count":99}
    ]}"#).unwrap();
    assert_eq!(select_genre(&response.genres), Some("jazz"));
    assert_eq!(select_genre(&response.genres[4..]), None);
}

#[cfg(test)]
#[test]
fn cooldown_uses_retry_after_seconds_within_bounds() {
    assert_eq!(cooldown_for(Some("12")), Duration::from_secs(12));
    assert_eq!(cooldown_for(Some("0")), Duration::from_secs(1));
    assert_eq!(cooldown_for(Some("3600")), Duration::from_secs(MAX_COOLDOWN_SECS));
    assert_eq!(cooldown_for(Some("Wed, 21 Oct 2026 07:28:00 GMT")), Duration::from_secs(DEFAULT_COOLDOWN_SECS));
    assert_eq!(cooldown_for(None), Duration::from_secs(DEFAULT_COOLDOWN_SECS));
}

/// Minimum delay between API calls (1 second as per MusicBrainz rate limit)
const MIN_REQUEST_INTERVAL_MS: u64 = 1100; // 1.1 seconds for safety margin

/// Pause after a 503 that has no usable Retry-After header.
const DEFAULT_COOLDOWN_SECS: u64 = 5;
const MAX_COOLDOWN_SECS: u64 = 60;

/// Request timeout
const REQUEST_TIMEOUT_SECS: u64 = 30;

/// User-Agent string for MusicBrainz API requests
const USER_AGENT: &str = "JP3Organiser/1.0.0 (https://github.com/jp3-organiser)";

/// Global rate limiter - tracks last request time
static LAST_REQUEST_TIME: Lazy<Mutex<Option<Instant>>> = Lazy::new(|| Mutex::new(None));

// MusicBrainz counts rejected requests too, so every caller must pause after a 503.
static COOLDOWN_UNTIL: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

fn cooldown_for(retry_after: Option<&str>) -> Duration {
    let secs = retry_after
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(DEFAULT_COOLDOWN_SECS);
    Duration::from_secs(secs.clamp(1, MAX_COOLDOWN_SECS))
}

fn start_cooldown(response: &reqwest::Response) {
    let retry_after = response.headers().get(reqwest::header::RETRY_AFTER).and_then(|value| value.to_str().ok());
    let wait = cooldown_for(retry_after);
    log::warn!("[MusicBrainz] Rate limited (503); pausing requests for {wait:?}");
    let until = Instant::now() + wait;
    let mut cooldown = COOLDOWN_UNTIL.lock().unwrap();
    *cooldown = Some(cooldown.map_or(until, |current| current.max(until)));
}

fn cooldown_remaining() -> Duration {
    COOLDOWN_UNTIL.lock().unwrap()
        .map_or(Duration::ZERO, |until| until.saturating_duration_since(Instant::now()))
}

/// MusicBrainz API response structures
#[derive(Debug, Deserialize)]
pub struct MusicBrainzSearchResponse {
    pub releases: Option<Vec<MusicBrainzRelease>>,
    pub count: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct MusicBrainzRelease {
    pub id: String,
    pub title: String,
    pub score: Option<u32>,
    #[serde(rename = "artist-credit")]
    pub artist_credit: Option<Vec<ArtistCredit>>,
    pub date: Option<String>,
    #[serde(rename = "release-group")]
    pub release_group: Option<ReleaseGroup>,
}

#[derive(Debug, Deserialize)]
pub struct ArtistCredit {
    pub name: Option<String>,
    pub artist: Option<Artist>,
}

#[derive(Debug, Deserialize)]
pub struct Artist {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct ReleaseGroup {
    pub id: String,
    #[serde(rename = "primary-type")]
    pub primary_type: Option<String>,
}

/// Errors that can occur during MusicBrainz operations
#[derive(Debug)]
pub enum MusicBrainzError {
    /// Network or request error
    RequestError(String),
    /// Rate limit exceeded (should not happen with our limiter)
    RateLimitExceeded,
    /// No results found
    NotFound,
    /// Failed to parse response
    ParseError(String),
}

impl std::fmt::Display for MusicBrainzError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MusicBrainzError::RequestError(msg) => write!(f, "Request failed: {}", msg),
            MusicBrainzError::RateLimitExceeded => write!(f, "Rate limit exceeded"),
            MusicBrainzError::NotFound => write!(f, "No results found"),
            MusicBrainzError::ParseError(msg) => write!(f, "Parse error: {}", msg),
        }
    }
}

impl std::error::Error for MusicBrainzError {}

/// Result of a release search
#[derive(Debug, Clone)]
pub struct ReleaseSearchResult {
    /// MusicBrainz Release ID (MBID)
    pub release_mbid: String,
    /// Release title as returned by MusicBrainz
    pub title: String,
    /// Artist name as returned by MusicBrainz
    pub artist: Option<String>,
    /// Search score (0-100)
    pub score: u32,
    /// Release date if available
    pub date: Option<String>,
}

/// Enforce rate limiting by waiting if necessary.
/// This ensures we never exceed 1 request per second.
async fn enforce_rate_limit() {
    let mut last_time = LAST_REQUEST_TIME.lock().await;
    let interval_wait = last_time.map_or(Duration::ZERO, |last| {
        Duration::from_millis(MIN_REQUEST_INTERVAL_MS).saturating_sub(last.elapsed())
    });
    let wait = interval_wait.max(cooldown_remaining());
    if !wait.is_zero() {
        tokio::time::sleep(wait).await;
    }
    *last_time = Some(Instant::now());
}

/// Build the HTTP client with proper configuration
fn build_client() -> Result<reqwest::Client, MusicBrainzError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| MusicBrainzError::RequestError(e.to_string()))
}

/// Search for a release MBID by artist and album name.
///
/// This searches the MusicBrainz database using Lucene query syntax.
/// Returns the best matching release MBID for fetching cover art.
///
/// # Arguments
/// * `artist` - Artist name
/// * `album` - Album/release name
///
/// # Returns
/// * `Ok(Some(ReleaseSearchResult))` - Best matching release
/// * `Ok(None)` - No results found
/// * `Err(MusicBrainzError)` - If the search fails
pub async fn search_release(
    artist: &str,
    album: &str,
) -> Result<Option<ReleaseSearchResult>, MusicBrainzError> {
    log::debug!(
        target: "jp3_cover",
        "[MusicBrainz] Searching for release - artist: \"{}\", album: \"{}\"",
        artist,
        album
    );

    // Enforce rate limiting
    enforce_rate_limit().await;

    let client = build_client()?;

    // Build Lucene query: artist:"X" AND release:"Y"
    // We escape quotes in the search terms
    let escaped_artist = artist.replace('"', "");
    let escaped_album = album.replace('"', "");
    let query = format!(
        "artist:\"{}\" AND release:\"{}\"",
        escaped_artist, escaped_album
    );

    log::debug!(target: "jp3_cover", "[MusicBrainz] Query: {}", query);
    log::info!(target: "jp3_cover", "HTTP GET musicbrainz.org/ws/2/release");

    let response = client
        .get("https://musicbrainz.org/ws/2/release")
        .query(&[
            ("query", query.as_str()),
            ("fmt", "json"),
            ("limit", "5"),
        ])
        .send()
        .await
        .map_err(|e| {
            let e = e.without_url();
            log::error!(target: "jp3_cover", "[MusicBrainz] Request failed: {}", e);
            MusicBrainzError::RequestError(e.to_string())
        })?;

    let status = response.status();
    log::debug!(target: "jp3_cover", "[MusicBrainz] Response status: {}", status);

    // Handle rate limiting (503)
    if status == reqwest::StatusCode::SERVICE_UNAVAILABLE {
        log::warn!(target: "jp3_cover", "[MusicBrainz] HTTP 503: rate limited");
        start_cooldown(&response);
        return Err(MusicBrainzError::RateLimitExceeded);
    }

    if !status.is_success() {
        log::error!(target: "jp3_cover", "[MusicBrainz] HTTP {}", status);
        return Err(MusicBrainzError::RequestError(format!("HTTP {}", status)));
    }

    let body = response.text().await.map_err(|e| {
        let e = e.without_url();
        log::error!(target: "jp3_cover", "[MusicBrainz] Failed to read response body: {}", e);
        MusicBrainzError::RequestError(e.to_string())
    })?;

    let search_response: MusicBrainzSearchResponse =
        serde_json::from_str(&body).map_err(|e| {
            log::error!(target: "jp3_cover", "[MusicBrainz] Failed to parse response: {}", e);
            MusicBrainzError::ParseError(e.to_string())
        })?;

    let releases = match search_response.releases {
        Some(releases) if !releases.is_empty() => releases,
        _ => {
            log::info!(target: "jp3_cover", "[MusicBrainz] No release found for \"{}\" - \"{}\"", artist, album);
            return Ok(None);
        }
    };

    log::debug!(target: "jp3_cover", "[MusicBrainz] Found {} releases", releases.len());

    // Get the first (best) result
    let best = &releases[0];
    let artist_name = best
        .artist_credit
        .as_ref()
        .and_then(|ac| ac.first())
        .and_then(|c| c.artist.as_ref().map(|a| a.name.clone()));

    let result = ReleaseSearchResult {
        release_mbid: best.id.clone(),
        title: best.title.clone(),
        artist: artist_name,
        score: best.score.unwrap_or(0),
        date: best.date.clone(),
    };

    log::info!(
        target: "jp3_cover",
        "[MusicBrainz] Best match: \"{}\" by {:?} (score: {}, MBID: {})",
        result.title,
        result.artist,
        result.score,
        result.release_mbid
    );

    Ok(Some(result))
}

/// Search for multiple releases in batch, respecting rate limits.
///
/// Processes each search sequentially with proper rate limiting.
/// Returns results in the same order as input.
///
/// # Arguments
/// * `queries` - List of (artist, album) tuples to search
/// * `on_progress` - Called after each query with (done, failed) so far
///
/// # Returns
/// * Vector of Optional results (None if not found, Some if found)
pub async fn search_releases_batch(
    queries: &[(String, String)],
    mut on_progress: impl FnMut(usize, usize),
) -> Vec<Option<ReleaseSearchResult>> {
    log::info!(
        target: "jp3_cover",
        "[MusicBrainz] Batch searching {} releases",
        queries.len()
    );

    let mut results = Vec::with_capacity(queries.len());
    let mut failed = 0;

    for (artist, album) in queries {
        match search_release(artist, album).await {
            Ok(result) => results.push(result),
            Err(e) => {
                log::warn!(
                    target: "jp3_cover",
                    "[MusicBrainz] Search failed for \"{}\" - \"{}\": {}",
                    artist,
                    album,
                    e
                );
                failed += 1;
                results.push(None);
            }
        }
        on_progress(results.len(), failed);
    }

    log::info!(
        target: "jp3_cover",
        "[MusicBrainz] Batch complete: {} found, {} not found",
        results.iter().filter(|r| r.is_some()).count(),
        results.iter().filter(|r| r.is_none()).count()
    );

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_agent_format() {
        // User-Agent should follow MusicBrainz format requirements
        assert!(USER_AGENT.contains("JP3Organiser"));
        assert!(USER_AGENT.contains("/"));
        assert!(USER_AGENT.contains("("));
        assert!(USER_AGENT.contains(")"));
    }

    #[test]
    fn test_rate_limit_constant() {
        // Should be at least 1 second
        assert!(MIN_REQUEST_INTERVAL_MS >= 1000);
    }
}

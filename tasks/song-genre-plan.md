# Implementation Plan: Song genre

Implement the [song genre spec](../planning/song-genre-spec.md) using the [ordered task checklist](song-genre-todo.md). No changes to the ESP32 format, no new metadata providers, and no bulk backfill.

## Decisions

- Rust owns one static catalog of canonical IDs, display labels, and provider aliases. Expose read-only options through Tauri; never duplicate the list in React. Keep IDs stable as labels and aliases evolve.
- Proposed initial IDs: `alternative-rock`, `blues`, `classical`, `country`, `electronic`, `folk`, `hip-hop`, `jazz`, `metal`, `pop`, `punk`, `r-and-b`, `reggae`, `rock`, and `soul`. Review the starter list before implementation. Add aliases only for equivalent names (`alt-rock` -> `alternative-rock`, `hip hop` -> `hip-hop`); do not silently flatten distinct genres into broader categories.
- Normalize only at provider ingestion. At the save boundary, validate canonical IDs and represent absent values with `null`. On edit, distinguish an omitted genre field (leave it alone) from `null` (clear it).
- Store genres in a desktop metadata file keyed by the relative audio path. Use atomic replacement for writes and preserve entries on edits or compaction; remove stale entries before an audio path can be reused. Surface write failures and test that retrying an upload after one does not duplicate the song.
- Use the already-selected AcoustID match for MusicBrainz lookup. Apply the shared rate limit and a bounded lookup budget, including queue time, so bulk upload does not get stuck waiting. Cache definitive album results, including misses, for the batch; do not cache timeouts or 503s as misses.
- Review uncatalogued MusicBrainz tags with an opt-in local report over sampled lookup responses. No extra provider calls or automatic catalog writes. Use the report to distinguish a useful alias from a distinct genre worth adding in source.
- Keep explicit dismissals separate from the catalog and song metadata. Store normalized tag keys in local app settings and filter only the review report. Restore removes the key without making a provider request or changing existing songs.

## Order

Catalog -> MusicBrainz suggestions -> library persistence -> upload review and song editor. The catalog review report depends only on the catalog and lookup responses, not on storage or the UI. Verify suggestion quality before connecting it to storage. Verify save/reload and old library compatibility before relying on the picker. The MusicBrainz `Year Zero` lookup proved the endpoint works; it did not measure catalog coverage or provider uptime.

## Review Before Build

- Approve or revise the proposed starter list. New genres can be added later without changing stored IDs.
- Confirm whether the initial list should stay narrow or include specific subgenres from the library. Unknown tags stay unset until a catalog entry or explicit alias is added.
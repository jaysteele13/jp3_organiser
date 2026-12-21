# Spec: Song genre

## Objective

JP3 Organiser users can save a genre on any song, including songs already in their library. Upload suggests a genre from MusicBrainz as part of the existing metadata flow. A missing genre never prevents an upload.

## Proposed Flow

1. Keep the recording and release-group MusicBrainz IDs from the AcoustID match already selected for the upload. A release group is the album or single across its editions; its ID is not the release ID currently used for cover art. Do not add a separate text search or change match ranking for this feature.
2. Request `inc=genres` on the matched recording. Normalize provider tags against the catalog before choosing a winner. If there are no recognized tags with positive vote counts, fall back to the matched release group, unless it is a compilation. Choose the canonical genre with the highest positive vote count; if two aliases map to the same genre, keep the highest count rather than adding them together. Break ties alphabetically by canonical ID. Do not infer genre from the artist. Reuse MusicBrainz rate limiting, deduplicate album lookups in a batch, and leave the genre unset if enrichment fails or times out.
3. Carry the optional `genre` through upload review and both library and playlist saves. Use the same picker in upload review and the existing song editor so users can set, change, or clear genre. **Add genre** creates a reusable option in the current library and selects it for the current song. The song is only updated when the form is saved. Do not overwrite a manual value with a lookup result.

## Genre Catalog

One Rust constants module owns stable IDs, display labels, and explicit aliases. Store only the ID (for example, `alternative-rock`), display its label (`Alternative Rock`), and expose the same catalog to both pickers through Tauri. Normalize case, trim whitespace, and treat spaces, underscores, and hyphens as equivalent separators before looking up an ID or alias. For example, `Alternative Rock`, `alternative-rock`, and `alt-rock` all resolve to `alternative-rock`.

Unknown provider tags do not create new categories. Manual saves accept built-in IDs and IDs from the current library's `jp3/metadata/custom-genres.json`; an intentional clear is represented by `null`. Custom names reuse an existing ID when case or separators differ or the name matches a built-in alias. Only the built-in catalog participates in automatic matching; expand it in source with updated fixtures.

In **Settings > Genres > Custom genres**, remove an unused custom genre from the current library. Built-in genres cannot be removed. Reassign or clear any saved songs that use a custom genre before removing it.

## Review New Genres

Provide an opt-in, read-only report over a representative sample of MusicBrainz responses collected during normal lookups. List unmatched tags with positive vote counts, group spelling variants by the same normalization rules, and count distinct matched recordings rather than requests. Show the original spellings and highest vote count as review evidence. Frequency and votes help prioritize review; they never approve a category.

For each candidate, a maintainer can add an alias for an existing genre, add a new stable ID and display label for a meaningfully distinct genre, or leave it out. Approved additions to automatic matching change the Rust catalog and its fixtures; the next release makes them available to both pickers and future uploads. Saved songs are not changed automatically. Genre Suggestions does not promote tags into the manual picker.

Maintainer workflow: enable collection in Settings, upload a representative sample, and review the reported spellings and matched-recording counts. Add an equivalent normalized alias or a distinct ID and label to [the Rust catalog](../jp3_organiser/src-tauri/src/genre_catalog.rs), update the catalog's normalization tests, and run `cargo test --manifest-path jp3_organiser/src-tauri/Cargo.toml --lib genre`. Leave uncertain candidates out of the catalog.

In **Settings > Genre Suggestions**, show the local review candidates with a **Hide suggestion** action and a list of hidden suggestions with a **Restore** action. Leaving a candidate alone does not hide it. Hiding explicitly saves its normalized tag in local app settings, so spelling variants stay hidden from future review reports across restarts. Restoring removes that dismissal; the candidate can appear again if it is still uncatalogued and present in the report data. Neither action changes saved songs, the catalog, or which catalogued genres can be suggested during upload. Clearing a suggestion on one song does not add a dismissal.

## Storage And Compatibility

Keep `library.bin` unchanged for the ESP32. Follow the existing `fingerprints.json` pattern with a separate desktop metadata file in `jp3/metadata/`, keyed by the library-relative audio path, not the numeric song ID. Expose `genre` as nullable in the library response. Libraries without the metadata file must still load and their songs must be editable without migration.

Verify that metadata edits and compaction preserve the audio path or remap genre entries when it changes. Remove metadata for deleted audio so a reused path cannot inherit its old genre. A failure to save an explicitly entered genre must be surfaced, not silently reported as a successful edit.

## Verification

- Catalog and provider tests: cover separator and case normalization, aliases, collisions, unknown tags, canonical vote ordering, album fallback, compilation skip, missing IDs, and a timeout or 503. Check that several tracks from one album share one fallback lookup. Keep live requests out of automated tests.
- Library tests: save and reload a genre, including through playlist upload; edit and clear genre on an existing song; check that compaction preserves it and deleting then reusing an audio path does not transfer it. Verify an older library without the metadata file still loads.
- UI check: upload a matched song, override its suggested genre, save, reopen the library, and confirm the override. Repeat with an unmatched song; it should save without a genre and accept a manual value later.
- Live evidence: the MusicBrainz release-group lookup returned genres for Nine Inch Nails' *Year Zero*. Several MusicBrainz searches returned HTTP 503. A direct lookup returning data proves endpoint support, not coverage for this library. Before choosing broader fallback behavior, record coverage and questionable labels on a representative library sample.

Run from the repository root:

```sh
cargo test --manifest-path jp3_organiser/src-tauri/Cargo.toml --lib
cargo test --manifest-path jp3_organiser/src-tauri/Cargo.toml --test library_tests
npm --prefix jp3_organiser test
npm --prefix jp3_organiser run build
```

## Boundaries

MusicBrainz is the only online genre source in this version. No embedded-tag fallback, automatic backfill of old songs, genre filters, mandatory genre, or firmware format changes. Every song can hold a genre; not every song will get one automatically.
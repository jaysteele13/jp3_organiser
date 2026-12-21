# Tasks: Song genre

Run the commands below from the repository root unless noted otherwise.

## Task 1: Define the canonical catalog

**Description:** Create the Rust constants module and read-only Tauri catalog command. **Depends on:** approved starter list. **Scope:** small; Rust models/catalog module and Tauri command registration.

- [x] `Alternative Rock`, `alternative-rock`, `alt-rock`, and `ALT_ROCK` normalize to the same ID; unrecognized names do not resolve. Catalog tests catch duplicate IDs or aliases assigned to different genres.
- [x] The public options expose one stable ID and display label per genre, not aliases; a save validator accepts only canonical IDs.
- [x] Verify with `cargo test --manifest-path jp3_organiser/src-tauri/Cargo.toml --lib genre_catalog`.

## Task 2: Suggest a genre during upload

**Description:** Carry matched MusicBrainz IDs into genre lookup, then return an optional canonical ID on upload metadata. **Depends on:** Task 1. **Scope:** medium; metadata ranking/enrichment, MusicBrainz service, audio metadata, and colocated tests.

- [x] Choose the highest positive vote count for recognized recording tags, taking the maximum per canonical ID and breaking ties by ID. Unrecognized or nonpositive tags cannot win.
- [x] Fall back to the selected non-compilation release group when there is no usable recording genre. A batch reuses album results and returns normally when IDs are missing, rate limiting would exceed the budget, or the provider fails.
- [x] Verify with fixtures using `cargo test --manifest-path jp3_organiser/src-tauri/Cargo.toml --lib genre`; no live HTTP in automated tests.

## Checkpoint: Lookup

- [ ] Review the starter catalog and representative provider labels with the user; confirm at least one match, one fallback, and one unknown label in fixtures.

## Task 3: Persist genres for all songs

**Description:** Add the desktop genre metadata file, validate IDs at write boundaries, and join genre into the loaded song response. **Depends on:** Tasks 1-2. **Scope:** medium; library command, parsed song model, metadata storage module, and library integration tests.

- [x] Standard and playlist upload save and reload the canonical ID; an older library without the metadata file still loads. Editing an existing song can set or clear genre, and omitting the field preserves it.
- [x] Edit and compaction preserve the correct genre; deleting a song and reusing its path cannot transfer the old value. Explicit genre writes report failures, and retry does not duplicate the song. `library.bin` layout is unchanged.
- [x] Verify with `cargo test --manifest-path jp3_organiser/src-tauri/Cargo.toml --test library_tests`.

## Task 4: Use the catalog in song forms

**Description:** Add a shared picker to upload review and the existing song editor. **Depends on:** Tasks 1-3. **Scope:** medium; upload review and save payload, song editor, and shared picker or service.

- [ ] Both forms offer the same built-in and library-specific genres and an unset option, show display labels, and save IDs. An upload override survives saving and reopening; an unmatched song uploads without genre and can be edited later.
- [ ] Verify with `npm --prefix jp3_organiser test`, `npm --prefix jp3_organiser run build`, and a desktop smoke test started with `npm --prefix jp3_organiser run tauri dev`.

## Task 5: Review uncatalogued genres

**Description:** Generate a local candidate report from opt-in sampled MusicBrainz responses and document how to approve an alias or new ID. **Depends on:** Tasks 1-2. **Scope:** small; report code, colocated fixtures, and maintainer instructions.

- [x] Report only unknown tags with positive votes. Group normalized spellings, keep original spellings and highest vote count, and count a repeated recording only once per candidate.
- [x] Reporting makes no provider calls and changes neither the catalog nor saved songs. Approving a new ID or alias requires a source change and catalog tests.
- [ ] Verify with `cargo test --manifest-path jp3_organiser/src-tauri/Cargo.toml --lib genre`; run the report once on a local sample and review one alias or distinct-genre candidate with the user.

## Task 6: Restore hidden suggestions in Settings

**Description:** Add explicit hide and restore actions to Settings > Genre Suggestions. **Depends on:** Task 5. **Scope:** small to medium; Settings, local preferences, and review report filtering.

- [x] Hiding a candidate suppresses that normalized tag and its spelling variants in later reports, including reloading saved settings in fixtures. Doing nothing or clearing a genre on one song never hides a review candidate.
- [x] Restoring a hidden candidate allows it back into the report when it still qualifies. Neither action changes saved songs, catalogued suggestions, or the catalog itself.
- [ ] Verify with `npm --prefix jp3_organiser test`, `npm --prefix jp3_organiser run build`, and a desktop smoke test: hide, restart, restore, then regenerate the report from the same sample.

## Checkpoint: End To End

- [x] Run the Rust library and frontend verification commands; test saving through a playlist as well as a library upload.
- [ ] Confirm an override and an intentional clear survive a restart, and present the implementation for review.
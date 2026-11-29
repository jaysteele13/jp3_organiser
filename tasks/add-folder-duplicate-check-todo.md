# Tasks: Add Folder and Fingerprint Duplicate Check

Plan: `tasks/add-folder-duplicate-check-plan.md`. Spec: `planning/add-folder-duplicate-check-spec.md`.

Run from `jp3_organiser/`: `npm test`, `npm run tauri dev`, and `cd src-tauri && cargo test`. JS paths are under `jp3_organiser/src/`, Rust paths under `jp3_organiser/src-tauri/src/`. Rust tests run without `.env` via `TAURI_CONFIG='{"bundle":{"resources":[]}}' cargo test`. No staging, commits or PRs by the agent. Each task title doubles as its mini ticket title. Tests are written first.

## Phase 1: Recognise songs

- [x] **Task 1: Fingerprint store and match rule** (S)
  - Does: new `services/fingerprint_store.rs` with `FingerprintEntry { fingerprint, size }`, `load` / `save` for `jp3/metadata/fingerprints.json`, and the pure `classify(entries, active_songs, fingerprint, size) -> DuplicateMatch` (`Exact`, `Possible`, `None`).
  - Acceptance:
    - Same fingerprint and size gives `Exact`; same fingerprint, different size gives `Possible`; otherwise `None`.
    - Entries whose path is not an active song never match.
    - A missing or unreadable file loads as empty.
  - Verify: `cargo test fingerprint_store`.
  - Depends on: none.
  - Files: `services/fingerprint_store.rs`, `services/mod.rs`, `tests/fingerprint_store_tests.rs`.

- [x] **Task 2: Save the fingerprint with each song** (M)
  - Does: `TrackedAudioFile` carries `fingerprint` (`"{durationSecs}:{chromaprint}"`); the frontend passes it back in `FileToSave`; `save_to_library` writes fingerprint and size for each saved song.
  - Acceptance:
    - After a save, `fingerprints.json` has one entry per newly saved song, keyed by its audio path.
    - A path reused after a delete has its entry replaced; a file without a fingerprint leaves no stale entry.
    - `library.bin` output is unchanged; all existing `library_tests` pass.
  - Verify: `cargo test --test library_tests`; manual: save one song, open `fingerprints.json`.
  - Depends on: Task 1.
  - Files: `models/audio.rs`, `services/metadata_enrichment_service.rs`, `commands/library.rs`, `commands/playlist.rs`, `tests/library_tests.rs`, `pages/Upload/components/SaveToLibrary/SaveToLibrary.jsx`.

- [x] **Task 3: Check for a match before the AcoustID lookup** (M)
  - Does: adds commands `fingerprint_audio_file(filePath, basePath)` (runs `fpcalc`, returns the file with `fingerprint` and `duplicate: { kind, songId, title, artist } | null`) and `lookup_audio_metadata(file)` (AcoustID + ranking). The frontend processor calls the lookup only when there is no match, waits 0.5s only after a lookup, and uses a pure helper to catch repeats inside the batch.
  - Acceptance:
    - A file matching a saved song returns `duplicate` set and triggers no AcoustID call.
    - A new file ends with the same metadata as before this change.
    - The second of two same-fingerprint files in one batch is reported as a match of the first.
  - Verify: `cargo test`; `npm test` (batch helper); manual: re-select a saved file and watch the log for no AcoustID request.
  - Depends on: Task 2.
  - Files: `commands/audio.rs`, `services/metadata_enrichment_service.rs`, `lib.rs`, `services/audioService.js`, `pages/Upload/components/ProcessFile/hooks/useFileProcessor.js`, `utils/batchDuplicates.js` (+ test).

- [x] **Task 4: Show skipped count and possible duplicates with "Add anyway"** (M)
  - Does: matched files go into a separate `matchedFiles` list in the upload cache; a new `DuplicateSummary` component shows "N already in library" and lists possible duplicates (file name and matched song) with **Add anyway**, which runs the lookup and moves the file into the normal list.
  - Acceptance:
    - Exact matches are counted, never listed, and never saved.
    - Add anyway moves that file into the review list with looked-up metadata; saving adds it as a new song.
    - Start Over clears the matched list.
  - Verify: `npm test`; manual: re-select a saved file (count shows); select a re-tagged copy (listed, Add anyway works).
  - Depends on: Task 3.
  - Files: `hooks/useUploadCache.jsx`, `pages/Upload/components/ProcessFile/ProcessFile.jsx`, `pages/Upload/components/ProcessFile/hooks/useFileProcessor.js`, new `pages/Upload/components/DuplicateSummary/`.

### Checkpoint A (review with Jay)
- [ ] `cargo test` and `npm test` pass.
- [ ] Hand-picking an already saved file shows "1 already in library" with no AcoustID call.

## Phase 2: Whole library, whole folders

- [x] **Task 5: Fingerprint songs already in the library (one-time)** (M)
  - Does: command `backfill_fingerprints(basePath, skip, limit)` fingerprints up to `limit` active songs that have no entry and returns `{ fingerprinted, failed, remaining }`. Before processing starts, the frontend loops until nothing is pending, showing progress; `skip` steps past songs that failed so the loop always ends.
  - Acceptance:
    - Only active songs without an entry are processed; no AcoustID calls are made.
    - A song whose `fpcalc` fails is skipped without failing the run.
    - A second run right after reports nothing to do.
  - Verify: `cargo test backfill` (selection logic); manual: delete `fingerprints.json`, select any file, watch progress, confirm the file is rebuilt.
  - Depends on: Task 2.
  - Files: `services/fingerprint_store.rs`, `commands/library.rs`, `lib.rs`, `services/libraryService.js`, `pages/Upload/components/ProcessFile/hooks/useFileProcessor.js`.

- [x] **Task 6: "Add folder" button** (M)
  - Does: command `list_audio_files(dir)` returns supported audio files from a folder and all subfolders (hidden entries ignored, sorted). An **Add folder** button beside "Select Audio Files" in Songs and both Playlist modes sends the found files through the same processing.
  - Acceptance:
    - Nested files are found; unsupported extensions and hidden files or folders are not.
    - The button is present in every upload mode (changed at Jay's request).
    - An empty folder shows a clear message and does nothing else.
  - Verify: `cargo test list_audio_files`; manual: scan a nested test folder.
  - Depends on: none (most useful after Task 4).
  - Files: `commands/audio.rs`, `lib.rs`, `services/audioService.js`, `pages/Upload/components/ProcessFile/hooks/useFileProcessor.js`, `pages/Upload/components/ProcessFile/ProcessFile.jsx`.

- [x] **Task 7: Playlist modes bring matched songs in from the library** (M)
  - Does: in Playlist modes, exact matches and possible duplicates marked **Use library song** contribute their existing song IDs to the playlist. Existing playlist: IDs go through `add_songs_to_playlist`. New playlist: `save_to_playlist` accepts extra `existingSongIds`. "Add anyway" is not shown in Playlist modes.
  - Acceptance:
    - An exact match ends up in the playlist; the library song count and audio file count do not change.
    - A possible duplicate is added only after Use library song.
    - A song already in the playlist is not added twice; a batch of only matched songs still saves.
  - Verify: `cargo test playlist`; manual: add a folder of known songs to a new and to an existing playlist.
  - Depends on: Tasks 4 and 6.
  - Files: `commands/playlist.rs`, `tests/library_tests.rs`, `services/libraryService.js`, `pages/Upload/components/DuplicateSummary/`, `pages/Upload/components/SaveToLibrary/` (new helper + `SaveToLibrary.jsx`).

### Checkpoint B (review with Jay)
- [ ] Scan a real folder twice: the second scan adds nothing and makes no AcoustID calls.
- [ ] Spec success criteria 1 to 8 and 11 hold.

## Phase 3: Convenience

- [x] **Task 8: "Confirm all"** (S)
  - Does: adds `confirmAllComplete` to the upload cache and a **Confirm all** button on the processing screen, which goes straight to the save screen when no file is incomplete. Clicking a song in the save screen's list opens it in the existing review screen, where it can be unconfirmed and edited.
  - Acceptance:
    - One click confirms every file with complete metadata; incomplete and error files are untouched.
    - Clicking a confirmed song opens that song in review, and unconfirming it works.
  - Verify: `npm test`; manual: confirm all, open one song, unconfirm, edit, re-confirm.
  - Depends on: none.
  - Files: `hooks/useUploadCache.jsx`, `pages/Upload/components/UploadFile/components/ActionButtons.jsx`, `pages/Upload/components/ProcessFile/ProcessFile.jsx`.

- [x] **Task 9: Remember the last scanned folder** (S)
  - Does: commands to get and set `scan_default_path` in `config.json` (same pattern as `library_path`). Add folder saves the folder it was given, and the picker opens there next time. No setting UI (changed at Jay's request).
  - Acceptance:
    - After scanning a folder, the next Add folder picker opens at that folder; the user can still choose another.
    - A remembered folder that no longer exists is ignored by the picker.
  - Verify: manual: Add folder, restart the app, Add folder again.
  - Depends on: Task 6.
  - Files: `commands/config.rs`, `lib.rs`, `services/libraryService.js`, `pages/Upload/components/ProcessFile/hooks/useFileProcessor.js`.

### Checkpoint C (review with Jay)
- [ ] All 12 spec success criteria hold.
- [ ] `AGENTS.md` documents the fingerprint store, the two processing commands and Add folder.

## Status

All nine tasks implemented 2026-11-29 (uncommitted). Automated tests pass; the manual checks and Checkpoints A to C are still to be done by Jay in the running app.

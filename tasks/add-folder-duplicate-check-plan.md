# Implementation Plan: Add Folder and Fingerprint Duplicate Check

Spec: `planning/add-folder-duplicate-check-spec.md` (approved 2026-11-29). Tasks: `tasks/add-folder-duplicate-check-todo.md`.

> `tasks/plan.md`, `tasks/todo.md` and the `find-cover-art` files hold other work with unchecked tasks, so this plan lives in its own files and those were not touched.

Status: APPROVED 2026-11-29; all nine tasks implemented (uncommitted). Manual checkpoints pending.

## Overview

Keep the audio fingerprint the app already computes, store it with the file size next to `library.bin`,
and use it to recognise songs before the AcoustID lookup. Then add an "Add folder" entry point,
playlist handling for matches, "Confirm all", and remembering the last scanned folder. Nine small tasks, each a mini ticket.

## Architecture Decisions

- **Processing is split into two backend steps.** Today one command does fingerprint + AcoustID lookup.
  It becomes `fingerprint_audio_file` (local: `fpcalc` + check the store) and `lookup_audio_metadata`
  (network: AcoustID). The frontend calls the second only for new songs and for "Add anyway".
  Why: this is what makes "490 known songs = 0 API calls" true, and "Add anyway" needs no special path.
- **The duplicate decision is a pure Rust function** in a new `services/fingerprint_store.rs`
  (`classify(...) -> DuplicateMatch`). Why: testable without the app, `fpcalc` or the network.
- **Save only writes fingerprints; it does not check them.** The check happens during processing, so by
  save time the user has already decided. The existing title/artist/album check at save is untouched.
  Why: no `allowDuplicate` flag is needed, and `save_to_library` changes stay small.
- **Same song twice in one batch is caught in the frontend** by a small pure helper that remembers the
  fingerprints seen so far in the batch. Why: the store only knows saved songs.
- **Matched files are kept in their own list in the upload cache**, not in `trackedFiles`.
  Why: `trackedFiles` drives stats, review and save; mixing in skipped files would touch all of them.
- **Backfill runs in chunks** (`backfill_fingerprints(basePath, skip, limit)` returns how many remain) and the
  frontend loops. Why: gives a progress bar and cancel without adding an event system.
- **JSON, no database.** `fingerprints.json` is read per file during processing. Simplified on purpose;
  see Risks.

## Dependency Graph

```
T1 store + classify
 └─ T2 fingerprint saved with each song
     ├─ T3 check before lookup ── T4 duplicate summary + Add anyway
     │                              └─ T7 playlist matches (also needs T6)
     └─ T5 backfill existing songs
T6 Add folder (independent)  ── T9 remember last folder
T8 Confirm all (independent)
```

## Task List

### Phase 1: Recognise songs (backend first, then visible)
- [x] Task 1: Fingerprint store and match rule
- [x] Task 2: Save the fingerprint with each song
- [x] Task 3: Check for a match before the AcoustID lookup
- [x] Task 4: Show skipped count and possible duplicates with "Add anyway"

### Checkpoint A
- [ ] Hand-picking a file already saved (after Task 2) shows "1 already in library" and makes no AcoustID call.

### Phase 2: Whole library, whole folders
- [x] Task 5: Fingerprint songs already in the library (one-time)
- [x] Task 6: "Add folder" button
- [x] Task 7: Playlist modes bring matched songs in from the library

### Checkpoint B
- [ ] Spec success criteria 1 to 8 and 11 hold on a real folder.

### Phase 3: Convenience
- [x] Task 8: "Confirm all"
- [x] Task 9: Remember the last scanned folder

### Checkpoint C
- [ ] All 12 spec success criteria hold; `AGENTS.md` updated.

## Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| The agent cannot read `src-tauri/.env` | Low | Resolved: tests run with `TAURI_CONFIG='{"bundle":{"resources":[]}}' cargo test`. The agent still cannot run the app itself |
| Splitting the processing command breaks the existing upload flow | High | Task 3 keeps the old command working until the frontend is switched; existing tests must pass |
| `fingerprints.json` and `library.bin` are re-read for every file in a scan | Low at 500 songs | Measure in Checkpoint B; cache in memory only if it is slow |
| Backfill is slow when the library is on an SD card | Med | Chunked with progress and cancel; safe to stop and resume |
| `SaveToLibrary.jsx` is already over the 250-line guideline | Low | Task 7 puts new logic in a helper, not in the component |
| `fpcalc` output differs between versions or machines | Low | Out of scope; a mismatch only means a song is treated as new |

## Open Questions

- None blocking. Jay commits after each task (the agent does not stage or commit).

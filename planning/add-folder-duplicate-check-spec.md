# Spec: Add Folder and Fingerprint Duplicate Check

Status: APPROVED 2026-11-29. Plan: `tasks/add-folder-duplicate-check-plan.md`.

## Objective

Every song added to the library is checked against the library first, and only songs
not already there are added. This applies to hand-picked songs and to a new
**Add folder** option that scans a folder and all of its subfolders.

- **User:** the app owner, with around 500 downloaded songs in nested folders, arranged in any way.
- **Why:** upload only takes hand-picked files today, and re-adding files risks duplicates.

### How a song is recognised

An **audio fingerprint** is a string computed from the sound by the `fpcalc` tool.
The app already computes it for every uploaded file (to look up metadata) and then discards it.
This feature keeps it.

| Incoming file compared with an active library song | Result |
|---|---|
| Same fingerprint and same file size | **Exact match.** Skipped, counted only. No AcoustID call. |
| Same fingerprint, different file size | **Possible duplicate.** Listed with "Add anyway". No AcoustID call unless added. |
| No fingerprint match | **New song.** AcoustID lookup, then review as today. |

"Fingerprint" here means `"{durationSecs}:{chromaprint}"`. Duration is included because
`fpcalc` only reads the first 30 seconds of a file.

## Assumptions

1. No database is added. Fingerprints live in a JSON file, as other app data does.
2. The ESP32 firmware opens `library.bin` by name and does not read other files in `jp3/metadata/`. Confirmed by the owner.
3. Add folder is offered in every upload mode. In Album and Artist modes the album/artist the user entered is applied to every file found, as it is for hand-picked files. (Changed 2026-11-29; originally Songs and Playlist modes only.)
4. The folder picker opens at the last folder scanned; the user still confirms the folder each time.
5. Library audio files are byte-for-byte copies of the originals, so file size is comparable between a download and its library copy.

## Capability Map

| Id | Responsibility | Depends on |
|---|---|---|
| `fingerprint-store` | Save fingerprint and file size for each song on save; load and look them up | none |
| `backfill` | One-time fingerprinting of songs already in the library | `fingerprint-store` |
| `duplicate-check` | During processing: fingerprint first, classify as exact / possible / new, skip AcoustID for matches | `fingerprint-store` |
| `possible-duplicates-ui` | Show the count of exact matches and the list of possible duplicates with "Add anyway" | `duplicate-check` |
| `folder-scan` | "Add folder" button and recursive listing of audio files | none (useful after `duplicate-check`) |
| `playlist-matches` | In Playlist modes, a matched song is added to the playlist from the library, without copying it again | `possible-duplicates-ui`, `folder-scan` |
| `confirm-all` | "Confirm all" button, then a list where clicking a song unconfirms and edits it | none |
| `default-folder` | The picker opens at the last folder scanned | `folder-scan` |

Build order: `fingerprint-store` → `duplicate-check` → `possible-duplicates-ui` → `backfill` → `folder-scan` → `playlist-matches` → `confirm-all` → `default-folder`.
Each id is one small change with its own mini ticket.

## Behaviour

### fingerprint-store
- File: `jp3/metadata/fingerprints.json`, separate from `library.bin`. The `library.bin` format does not change.
- Shape, keyed by the song's audio path inside `jp3/music/`:
  ```json
  { "00/001.mp3": { "fingerprint": "214:AQADtEmU...", "size": 5123456 } }
  ```
- Written when a save adds at least one song. A missing or unreadable file is treated as empty.
- Only **active** (not deleted) songs can match. A reused audio path overwrites its old entry.

### duplicate-check
- Processing a file becomes: validate extension → `fpcalc` → check the store → AcoustID lookup **only if no match**.
- Two files in the same batch with the same fingerprint: the first is treated normally, later ones as matches of the first.
- The 0.5s AcoustID rate-limit wait applies only after a file that actually called AcoustID.
- The existing save-time check (same title, artist and album) is unchanged and still applies.
- Files where `fpcalc` fails behave as today (shown as errors).

### possible-duplicates-ui
- Exact matches: a single line, e.g. "490 already in library". Not listed.
- Possible duplicates: a short list showing the file name and the library song it matched, each with **Add anyway**.
- Add anyway runs the AcoustID lookup for that file and moves it into the normal review list. It is then saved even though its fingerprint is known.

### backfill
- Runs automatically before the first duplicate check when active songs have no stored fingerprint.
- Runs `fpcalc` on files in `jp3/music/`. No AcoustID calls. Shows progress.
- Songs whose fingerprint fails are skipped and retried next time. Otherwise it has nothing to do on later runs.

### folder-scan
- New **Select Music Folder** button beside the existing file picker, in every upload mode.
- Finds files with supported extensions (`mp3, wav, flac, m4a, ogg, opus`) in the chosen folder and all subfolders. Hidden files and folders are ignored.
- The found files go through the same processing as hand-picked files. Folder names are not used as metadata.
- Processing shows progress and can be cancelled, as today.

### playlist-matches
- **Exact match:** the existing library song is added to the playlist. No audio file is copied and no new song is created. On the existing save screen it is listed with the new files, by title and artist, marked "already in library", with **Don't add** to leave it out and **Undo** to bring it back. In Playlist modes the save screen shows only the save button and **Cancel** (no Back to Review or Start Over). On the processing screen these songs are rows tagged **Retrieval**, in the same layout as the other file groups. When every file matched, the processing screen offers a button straight to that screen. (Changed 2026-11-29 from a bare count.)
- **Possible duplicate:** listed with **Use library song**, which adds the existing song to the playlist. Left alone, it is not added. There is no "Add anyway" in Playlist modes.
- A song already in the playlist is not added to it twice.
- New songs behave as today: saved to the library, then added to the playlist.

### confirm-all
- **Confirm all** marks every file with complete metadata as confirmed. Incomplete files still need editing.
- The user then sees the list of all songs; clicking one opens it, where it can be unconfirmed and edited (reusing the existing review screen).

### default-folder
- No setting and no extra UI. The last folder scanned with Add folder is remembered in the app config (`config.json`, next to `library_path`).
- The Add folder picker opens there next time. The folder is still chosen each time.
- (Changed 2026-11-29: replaced the manual "set default folder" control at the owner's request.)

## Tech Stack

Tauri 2, React (JavaScript, no TypeScript), Rust backend. Existing `fpcalc` CLI and AcoustID API.
No new dependencies expected; recursive listing uses Rust `std::fs`.

## Commands

```bash
cd jp3_organiser/src-tauri && cargo test --test library_tests   # Rust integration tests
cd jp3_organiser/src-tauri && cargo test                        # all Rust tests
cd jp3_organiser && npm test                                    # frontend unit tests (vitest)
cd jp3_organiser && npm run tauri dev                           # run the app
```

The Rust build needs `src-tauri/.env` to exist. The AI agent is blocked from that file, so Rust tests are run by the user.

## Project Structure

```
src-tauri/src/services/   fingerprint store and duplicate classification (pure logic)
src-tauri/src/commands/   audio.rs (processing), library.rs (save), config.rs (default folder)
src-tauri/src/models/     audio.rs, library.rs (new fields)
src-tauri/tests/          library_tests.rs plus tests for the new service
src/pages/Upload/         Add folder button, duplicate summary, Confirm all
src/services/             audioService.js, libraryService.js wrappers
planning/ (repo root)     this spec
```

## Code Style

Follow `AGENTS.md`. Tauri commands return `Result<T, String>`; pure logic lives in a service so it can be tested without the app:

```rust
/// How an incoming file relates to songs already in the library.
pub enum DuplicateMatch {
    Exact { song_id: u32 },
    Possible { song_id: u32 },
    None,
}
```

React: components under 250 lines, logic in hooks or `utils/`, CSS variables only.

## Testing Strategy

- **Rust integration tests** (`src-tauri/tests/`) for: store written on save, exact vs possible vs none, deleted songs never match, reused path overwrites, playlist match adds the existing song ID without a new audio file, recursive listing (nested, hidden, unsupported extensions), backfill only touches songs without an entry.
- **Vitest** for pure frontend helpers (e.g. grouping files into exact / possible / new).
- **Manual check** in the app for each UI slice, listed in the plan.
- Tests are written first for each slice and must fail before the change.

## Boundaries

- **Always:** keep `library.bin` format unchanged; one capability per change; a mini ticket per change; update `AGENTS.md` when behaviour changes.
- **Ask first:** adding a dependency; changing the save-time title/artist/album check; changing playlist-mode behaviour; storing anything outside `jp3/metadata/` or `config.json`.
- **Never:** `git add`, commit or open PRs; delete or overwrite a user's audio files; auto-delete a song on a match; touch `.env`.

## Success Criteria

1. Scanning a folder of 500 files, 490 of which are in the library (same files), makes exactly 10 AcoustID calls.
2. Those 490 appear only as a count; none are listed or added.
3. A file with a known fingerprint but a different size appears under possible duplicates, and Add anyway adds it as a new song (Songs mode).
4. Hand-picked files get the same three outcomes as folder-scanned files.
5. A deleted song can be re-added and is treated as new.
6. Scanning the same folder twice in a row adds nothing the second time.
7. After backfill, songs added before this feature are recognised as exact matches.
8. `library.bin` is byte-identical in format; `fingerprints.json` is the only new file under `jp3/`.
9. Confirm all confirms every complete file in one click; clicking a song lets it be unconfirmed and edited.
10. After a folder scan, the next Add folder picker opens at that same folder.
11. In a Playlist mode, an exact match ends up in the playlist as the existing song: the library's song count and the number of audio files do not change.
12. All existing Rust and frontend tests still pass.

## Out of Scope

- Using folder names as metadata.
- Matching the same song across formats or encodes (MP3 vs FLAC).
- "Add anyway" in playlist modes.
- Auto-syncing or watching a folder.
- Remembering which files were scanned (path/size cache to skip `fpcalc`).

## Decisions

- **Re-tagged files:** a file re-tagged after import changes size, so it shows as a possible duplicate rather than being skipped. Accepted: nothing is added, copied or deleted without a click, so the only cost is an extra entry in the short list.
- **ESP32:** the firmware opens `library.bin` by name, so `fingerprints.json` is ignored.
- **Playlist modes:** Add folder is available, and exact matches are brought into the playlist from the library.

- **Possible duplicates in Playlist modes:** only "Use library song" is offered there; no "Add anyway".

## Open Questions

None.

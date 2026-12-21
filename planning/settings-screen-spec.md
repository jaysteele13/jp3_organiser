# Spec: Settings screen, developer logs and background progress

Status: **intent approved in interview; spec awaiting approval.** Branch `103-new-settings-window-and-background-logs`.

## Objective

Background lookups (fingerprint backfill, AcoustID, MusicBrainz genres, cover art) run silently today; the only way to see them is `RUST_LOG` in a terminal. Replace the cramped Settings popup with a full Settings screen (**Theme**, **Genres**, **Developer logs**) and add a slim progress bar on every screen that shows what is running.

**Success:** during an upload the top of the screen shows "Looking up songs · 12 / 40"; clicking it opens Developer logs, where the AcoustID and genre lines for those songs can be filtered, read and copied.

## Layout

- Full screen at `/settings`, inside the normal layout (Navbar and PlayerBar stay). Sections are sub-routes: `/settings/theme`, `/settings/genres`, `/settings/logs`. `/settings` redirects to `/settings/theme`.
- A left-hand section list switches the right-hand panel. Reloading on any sub-route keeps the section.
- The Navbar cog becomes a link to `/settings` and shows as active there. The popup is removed.
- Leave the screen like any other page (Escape does nothing special).

## Theme and Genres

Moved as-is: same controls, storage, wording and behaviour (theme pick, add, delete, colour editing; Genre Suggestions and Custom genres). The popup's open state, click-outside and Escape handling, and the `showGenres` toggle go away. Layout may use the wider space; nothing is redesigned.

## Developer logs

### Where lines come from

- Rust only. Replace `env_logger` with `tauri-plugin-log`, targets **Stdout** (terminal, as today) and **Webview** (to the app). No log file.
- Levels: `warn` for everything, `debug` for this app's own log targets. Webview receives `debug` so the UI can switch to it and see earlier lines. Stdout shows `info` and above.
- `RUST_LOG` is no longer read. Debug detail that used to need `RUST_LOG=jp3_genre=debug` is in Developer logs instead. The README dev command is updated.

### Sources

Each log call in the four areas uses an explicit target, so the source never has to be guessed:

| Source (UI label) | Target | Covers |
|---|---|---|
| Genre | `jp3_genre` (exists) | MusicBrainz genre lookups, genre enrichment |
| AcoustID | `jp3_acoustid` | AcoustID API calls and results |
| Fingerprint | `jp3_fingerprint` | fpcalc runs, library fingerprint backfill |
| Cover art | `jp3_cover` | Cover Art Archive, Deezer, MusicBrainz release search for covers |
| Other | anything else | everything not above (warnings from libraries, other app logs) |

### API-call lines

Every outgoing request is logged once at `info` as `HTTP <METHOD> <host><path>` with no query string (the AcoustID key travels in the query). The UI marks lines that start with `HTTP ` with an "API" badge.

### Capture

- Listening starts once at app start, not when the screen opens, so lines from earlier in the session are there.
- Keep the last **500** lines in memory. Nothing is written to disk; closing the app clears them.
- Each line: time, level, source, message.

### View

- Newest at the bottom; auto-scrolls unless the user has scrolled up.
- Filters: source (checkboxes, all on) and level dropdown (`info` default, `debug`). Filters change what is shown, not what is captured. Filters reset each session.
- Highlights: `warn` lines amber, `error` lines red, API lines get the badge.
- **Copy** puts the currently visible lines on the clipboard as plain text (`HH:MM:SS LEVEL source message`, one per line). **Clear** empties the buffer.
- Empty state "No background activity yet"; a count such as "Showing 120 of 500".
- A **Running now** panel at the top lists the same jobs as the progress bar.
- Visible in every build, no toggle.

## Background progress bar

- A slim bar at the top of the content area on every screen except splash. One thin row per running job: a few words and a count, for example "Genre and AcoustID lookups · 12 / 40". Jobs without a known total show the label only.
- Hidden when nothing is running. A row disappears when its job finishes.
- A row turns amber if any item in that job failed.
- Clicking the bar opens `/settings/logs`.

### Jobs tracked

| Job | Label | Count source |
|---|---|---|
| Library fingerprint backfill | Fingerprinting library | Existing loop in `useFileProcessor.fingerprintLibrary` (done / total, failed) |
| Upload lookups (AcoustID + genre per file) | Looking up songs | Existing callbacks in `processAudioFilesIncremental` (one per file; `onFileError` counts as failed) |
| Album MBID batch on save | Finding album covers | New Rust event `cover-batch-progress` from `search_album_mbids_batch`, one per query |
| Single cover search (cover picker) | Searching covers | No total; row shows while `search_cover_candidates` runs |

### Job contract (frontend store)

`start({ kind, label, total? }) -> id`, `update(id, { done, failed })`, `finish(id)`. `kind` is `fingerprint | lookup | cover`. `finish` always runs (in `finally`), so a thrown error never leaves a stuck row.

Rust event `cover-batch-progress`: payload `{ done, total, failed }`, emitted after each query in the batch.

## Privacy and log tidy-up (in this change)

- No log line contains a full path, API key or query string. Use the file name.
- No response bodies in logs. On an HTTP error log the status code and a short reason (for example `AcoustID HTTP 429: rate limited`).
- Files to tidy: `cover_art_service.rs`, `fingerprint_service.rs`, `metadata_enrichment_service.rs`, `musicbrainz_service.rs`, `commands/cover_art.rs`, `commands/audio.rs`.
- `backfill_fingerprints` gains one `info` summary per chunk (fingerprinted, failed, remaining) and one `warn` per failed file (file name).
- Copy is user-initiated; nothing leaves the machine.

## Out of scope

Log file or export; per-source Rust log levels set from the UI; remembering filters; capturing frontend `console` output; plain-English rewrites of messages; redesigning Theme or Genres; cancelling jobs from the bar; any change to the ESP32 library format.

## Verification

- `cargo test` in `src-tauri`; `npx vitest run` and `npx vite build` in `jp3_organiser/`.
- Vitest: log buffer drops the oldest past 500; target-to-source mapping (each row plus unknown → Other); level and source filters; API detection; Copy text matches the visible lines; job store start/update/finish, failed flag, finish after error.
- Manual (`npm run tauri dev`):
  1. Cog opens `/settings`; all three sections switch; reload keeps the section.
  2. Theme add, delete, colour edit and genre hide, restore, custom remove behave as before.
  3. Upload a folder: the bar shows fingerprinting then "Looking up songs · n / N"; a failing file turns it amber; it disappears when done.
  4. Click the bar: Developer logs show earlier AcoustID and genre lines with API badges; warnings amber, errors red; `debug` shows extra genre detail.
  5. Save to library: "Finding album covers · n / N" counts up.
  6. Cover picker search shows "Searching covers".
  7. Copy pastes exactly the visible lines; Clear empties the list.
  8. Terminal still shows `info` logs; no line anywhere shows a full path, key or response body.

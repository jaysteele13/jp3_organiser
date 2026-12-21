# Todo: Settings screen, developer logs and background progress

Plan: [settings-screen-plan.md](settings-screen-plan.md). Start only after the spec is approved.

## 1. Rust logging swap
- [x] Add `tauri-plugin-log`; remove `env_logger` and `env_logger::init()` in `src-tauri/src/lib.rs`.
- [x] Builder: `clear_targets()`; Stdout (`info`+); Webview (format `target\u001fmessage`); global `warn`, app targets `debug`.
- [x] `log:default` in `capabilities/default.json`; `npm i @tauri-apps/plugin-log`.
- [x] Update the README dev command (no `RUST_LOG`). Nothing to change: neither README mentions `RUST_LOG`.
- [ ] Check: `cargo test` passes (76/76). Still to do: a manual dev run to confirm logs print in the terminal.

## 2. Log capture
- [x] `utils/devLogFormat.js`: `parseRecord`, `targetToSource`, `isApiLine`, `filterLines`, `toCopyText`.
- [x] `services/devLogStore.js`: 500-line ring buffer, `push`, `clear`, `subscribe`, `getSnapshot`.
- [x] `attachLogger` once in `main.jsx` (via `startDevLogCapture`); `hooks/useDevLogs.js`.
- [x] Vitest: overflow drops oldest; each target → source, unknown → Other; API detection.

## 3. Settings page (move only)
- [x] `pages/Settings/`: section list, nested routes `theme`, `genres`, `logs`; `/settings` → `theme`; add route in `App.jsx`.
- [x] Theme and Genres sections. Changed: `ThemeSettings` and `GenreSuggestions` are used directly, with no wrapper files.
- [x] Navbar cog → `NavLink` to `/settings`; delete popup code and unused CSS.
- [ ] Manual: theme add/delete/colour, genre hide/restore/custom remove.

## 4. Developer logs view
- [x] `LogsSection.jsx`: source checkboxes, level dropdown, Copy, Clear, count, empty state, auto-scroll unless scrolled up.
- [x] Amber `warn`, red `error`, API badge.
- [x] Vitest: level and source filters; Copy text equals visible lines (in `devLogFormat.test.js`).

## 5. Background progress
- [x] `services/jobStore.js` (`start`, `update`, `finish`) and `hooks/useJobs.js`.
- [x] Hook up: `fingerprintLibrary` and `processPaths` in `useFileProcessor.js`; `useCoverCandidates.js` (no total).
- [x] Rust: `search_album_mbids_batch` emits `cover-batch-progress` per query; `SaveToLibrary.jsx` listens and updates its job.
- [x] `components/ProgressBar/` in `AppLayout`; one row per job; amber on failure; click → `/settings/logs`.
- [x] "Running now" panel in `LogsSection`.
- [x] Vitest: start/update/finish, failed flag, finish after a thrown error.

## 6. Log targets and privacy
- [x] Set targets `jp3_acoustid`, `jp3_fingerprint`, `jp3_cover` (keep `jp3_genre`) in the six files listed in the spec. The MusicBrainz cooldown warning stays untargeted (shared by genre and cover lookups) and shows as Other.
- [x] One `info` `HTTP <METHOD> <host><path>` line per outgoing request, no query string.
- [x] File names only; no response bodies; errors log status code plus short reason.
- [x] `backfill_fingerprints`: `info` summary per chunk; per-file failures are logged as `warn` by the fingerprint service.

## 7. Verify
- [x] `cargo test` (78 passed), `npx vitest run` (84 passed), `npx vite build` (ok).
- [ ] Manual run through the spec's Verification list.

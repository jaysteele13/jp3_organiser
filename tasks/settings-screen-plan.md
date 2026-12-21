# Implementation Plan: Settings screen, developer logs and background progress

Implements the [settings screen spec](../planning/settings-screen-spec.md) using the [ordered checklist](settings-screen-todo.md). Start only after the spec is approved. Never commit, stage or push.

## Decisions

- **`tauri-plugin-log` instead of a custom emitter.** It already forwards `log` crate records to the app (`attachLogger` in JS), so existing `log::info!` calls appear without rewiring. Its defaults are Stdout plus a log file, so call `clear_targets()` and add Stdout and Webview. Needs `log:default` in `capabilities/default.json` and `@tauri-apps/plugin-log`.
- **Source travels inside the message.** `attachLogger` passes only level and the formatted message, so the Webview target formats as `target\u001fmessage` (unit separator, never in real text) and JS splits it. Stdout keeps a normal format. If per-target `.format()` is not available in the installed plugin version, STOP and use one global format `[target] message`, parsed the same way.
- **Explicit targets per area** (`jp3_genre`, `jp3_acoustid`, `jp3_fingerprint`, `jp3_cover`) so mapping is a lookup, not module-path guessing.
- **Level split by target:** global `warn`, `.level_for()` each app target at `debug`; Stdout gets a `filter` for `info` and above. Drops `RUST_LOG` (the plugin ignores it); simpler than writing a parser.
- **Progress comes from the frontend loops that already count.** Upload lookups and the fingerprint backfill are driven by JS loops that know done / total, so they call the jobs store directly. Only the album MBID batch is a single Rust call, so it emits a `cover-batch-progress` event per query.
- **Two small stores outside React.** `services/devLogStore.js` (500-line ring buffer) and `services/jobStore.js` (running jobs), each with `subscribe` / `getSnapshot`, read through `useDevLogs` and `useJobs` with `useSyncExternalStore`. Capture starts in `main.jsx`, so it does not depend on which page is open.
- **Pure helpers for testable logic.** `utils/devLogFormat.js`: `parseRecord`, `targetToSource`, `isApiLine`, `filterLines`, `toCopyText`. Components stay thin.
- **Settings is a page with nested routes.** `pages/Settings/` with `Settings.jsx`, `ThemeSection.jsx` (body of today's `ThemeSettings.jsx`), `GenresSection.jsx` (renders existing `GenreSuggestions`), `LogsSection.jsx`. The cog becomes a `NavLink`.
- **`ProgressBar` lives in `AppLayout`** in `App.jsx`, above `<main>` content, so it shows on every screen except splash.

## Order

1. Rust logging swap → 2. log capture store → 3. Settings page (move) → 4. Logs view → 5. jobs store, progress bar and Rust cover event → 6. log targets and privacy tidy-up → 7. verify.

Each step leaves the app runnable. The logging swap goes first: if `attachLogger` delivers nothing, the logs design changes.

## Risks

- `debug` lines sent to the webview during a large upload could slow the UI. Mitigation: only app targets at `debug`; buffer capped at 500; plain rows; one state update per record.
- Lines logged before `attachLogger` runs are lost from the UI. Acceptable; they still reach the terminal.
- A thrown error could leave a progress row stuck. Mitigation: `finish` in `finally`, covered by a test.
- Moving the theme UI can break colour editing. Mitigation: move code without changing logic; manual check in step 3.

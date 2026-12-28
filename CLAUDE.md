# NapZip — notes for Claude

Windows app (Tauri 2) that opens, creates and edits compressed files, with an Arabic interface. The owner does not edit code. **Talk to the owner in Arabic, Saudi dialect.**

> **This repository is public.** Nothing personal goes in it (code, tests, screenshots, this file): no names, e-mail addresses, device or network names, real file names, or keys.
>
> **Update this file with every release:** add each solved problem that could come back to "Lessons from past bugs" (problem, cause, fix, version).

## Layout
- `core/` — everything done with archives, around the official 7-Zip engine. `archive.rs` (list, extract, edit, `Undo`), `create.rs` (compress, convert), `engine.rs` (running 7-Zip, error codes), `paths.rs` (`Stage`, free names).
- `src-tauri/src/` — `lib.rs` (jobs, windows, Explorer commands, updates), `held.rs` (files opened from archives), `vault.rs` (saved passwords, DPAPI). `windows/hooks.nsh` is the right-click menu.
- `src/` — plain HTML/CSS/JS, no build step. `common.js` (shared with the small window), `app.js` (tabs, list, preview), `dialogs.js`, `start.js`, `quick.js` (small window).

## Rules
- Texts in the app: simple formal Arabic. Changelogs: Saudi dialect, only what the user notices. Code comments: English.
- Version: fixes and small additions raise the third number, big features the second. `node scripts/version.mjs X.Y.Z` writes it everywhere; add `changelogs/napzip-vX.Y.Z-CHANGELOG.md`.
- No trial builds, no side branches. One build per release, from `main`; watch it to the end. If it fails, read the log, fix the cause, push with the same version. Documentation only: `[skip ci]`.
- Before a release: merge the ready minor/patch Dependabot PRs into it; ask the owner about major ones.
- Before pushing: `NAPZIP_7Z=<7zz> cargo test --manifest-path core/Cargo.toml`, `npm run vendor && node tests/smoke.mjs`, and type-check the app for Windows (`cargo check --tests --target x86_64-pc-windows-gnu -Zbuild-std`, with `RUSTC_BOOTSTRAP=1`; the test program runs under Wine). **Read the output before pushing.**
- Bugs: confirm the cause first, explain it, then the smallest fix. Decisions with several ways, or that can't be undone: ask.
- Never change: the identifier `com.napbeatz.napzip`, the updater `pubkey`, the names of the signing secrets, the data folder.

## How things work (keep)
- **Tabs:** `cur` is the archive on screen, `blank` the home screen. After an `await`, `cur` may be another tab: keep `path`, and call `changed(path)`, which reads the tab again now or marks it `stale`. Reading an archive never waits for a job (`readArchive`); jobs run one at a time (`work.run`).
- **Opened files (`held.rs`):** a note beside each file keeps its size and time. A changed file is never deleted, only asked about. Protected ones are removed when the app exits.
- **Undo:** `Undo::before` keeps a hard link of the archive in a hidden `.napzip-…` folder beside it; 7-Zip writes a new file, so the link stays as it was. A new kind of edit goes through `App::edit`.
- **Closing:** Rust always stops the close and sends `close-asked`; the page answers with `close_seen`, asks if needed, then `close_now`. No answer in 1.5 seconds: the window closes.
- **Dialogs:** a form where something is typed passes `dirty`; work running passes `lock`. `ui.ask` is a question above an open dialog.
- **Error log:** only command names, error codes and the words in `LOG_SAFE`. Never file names.
- **Paths** are shown with `pathHtml`.

## Lessons from past bugs
- **Edits lost (v1.1.0):** files opened from an archive were temporary copies, wiped at the next start. Now followed by `held.rs`.
- **Protected files left readable (v1.1.0):** the same copies stayed until the next start. Removed on exit.
- **Saved passwords could vanish (v1.1.0):** an unreadable file was treated as empty, then written over. There is a second copy, and the unreadable file is kept aside.
- **The old archive was deleted before the new one was in place (v1.1.0):** `create_with` moves it aside, restores it if the swap fails, and the app puts it in the Recycle Bin.
- **Cancel left half a folder (v1.1.0):** cleaning up only worked when the destination folder was new; with one folder inside the archive the destination already exists. Everything the job itself created is removed.
- **A damaged archive said nothing about what came out (v1.1.0):** `Error::Partial` carries where it is. `convert` turns it back into `Damaged`.
- **Recycle Bin on network drives (v1.1.0):** they have none, and the failure was ignored. `Done.kept` tells the page.
- **Opening a second archive closed the first (v1.1.0):** there was one `cur` for the whole window. Now tabs.
- **"Check for updates" looked dead (v1.1.0):** the result was only a bar behind the settings window's place. A manual check opens a window at once and always gives a result.
- **Arabic folders in reverse order (v1.1.0):** neighbouring Arabic names join into one right-to-left run. Each part has its own `<bdi>`.
- **Search missed «٢٠٢٦» (v1.1.0):** digits and ؤ ئ ء were not unified. `fold` in `common.js` and `fold_arabic` in `lib.rs` must stay the same.
- **One right-click menu, not two (v1.1.0):** archives have their own menu with the same key name (`NapZip`) as the one for all files, so Explorer shows only one. `tests/menu.ps1` reads the real menu on the build server.
- **Ctrl+A and other shortcuts with an Arabic keyboard (v1.0.1):** use `keyOf(e)`, not `e.key`.

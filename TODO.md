# TODO

Ordered by what to tackle first. Finish the core culling loop before polish, and make deletion safe before it can touch real files.

## 1. Quick fixes (small, unblock everything else)

- [x] `tauri.conf.json`: `beforeDevCommand` / `beforeBuildCommand` still call `npm run …`. Switch them to `pnpm` to match the package manager change.
- [x] `init_images`: sort `images` by filename (natural sort if possible). `read_dir` order is platform-dependent, so the order you cull in currently differs between OSes.
- [x] `index.vue`: wrap `invoke("init_images")` in `try/catch` and show an error toast. Right now a failure is an unhandled rejection. Also remove the leftover `console.log`.
- [ ] `toast.ts`: `destroyToast` calls `splice(-1, 1)` when the id isn't found, which removes the wrong toast. Guard `idx === -1`. Also, `Date.now()` ids collide when two toasts are created in the same millisecond, so use an incrementing counter.

## 2. Complete the core culling loop

- [ ] Advance `imageIdx` after a successful vote. Currently the vote is saved, but the same image stays on screen.
- [ ] Reset `imageLoading = true` / `imageFailed = false` when `imageIdx` changes. Without this the spinner and error state carry over to the next image.
- [ ] Ignore votes while one is in flight, so holding an arrow key can't skip or double-vote.
- [ ] Add prev/next navigation without voting (← / →), and update the help modal.
- [ ] Show progress, e.g. `12 / 240` with keep/delete counts.
- [ ] Undo the last vote (e.g. `Ctrl+Z` / `Backspace`): step back and reset to `Pending`.
- [ ] Get the session from the backend with a `get_session` command (dir, images, statuses) rather than `history.state.imageCount`. History state is lost on reload/HMR and only carries the count.

## 3. Applying deletions (make it safe)

- [ ] Add an end-of-session review screen that opens when the last image is voted: list or thumbnail grid of images marked `Delete`, with the option to flip any of them back.
- [ ] Add an `apply_deletions` command that moves files to the OS **trash/recycle bin** (`trash` crate), not `fs::remove_file`. Return per-file failures and surface them in the UI.
- [ ] Ask for explicit confirmation before applying, showing the number of files.
- [ ] Warn when the user leaves the cull page with unapplied votes (Go Back button / route guard).

## 4. Robustness & security

- [ ] Set a real CSP in `tauri.conf.json` (currently `null`). Allow `self`, the `image:` protocol, and the asset/font sources.
- [ ] Image protocol: drop `Access-Control-Allow-Origin: *` unless it's actually needed, and make the headers consistent across responses (the 404 branches differ).
- [ ] Move the window-title update out of the protocol handler, which runs on every image fetch, including preloads. Have the frontend set it when the index changes instead.
- [ ] Preload the next one or two images so stepping through stays fast with large files.
- [ ] Handle formats the webview can't decode (e.g. RAW, HEIC on some platforms). Filter them out on scan or show a clear placeholder.
- [ ] Consider persisting votes per directory, so a long session survives a crash or restart.

## 5. Quality & tooling

- [ ] Rust unit tests for `init_images` (filtering, sorting, non-UTF-8 names) and `vote_image` (bounds).
- [ ] Add `lint` / `format` / `typecheck` scripts to `package.json`.
- [ ] GitHub Actions CI: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `pnpm lint`, `pnpm build`.
- [ ] Release workflow (`tauri-action`) that builds Windows/Linux artifacts, which also takes care of the README's "no binary release".

## 6. Nice-to-haves (later)

- [ ] Configurable keybindings.
- [ ] Recursive directory option.
- [ ] Zoom / 1:1 pixel view for checking sharpness.
- [ ] Show basic EXIF info (date, camera, exposure).
- [ ] "Move to folder" as an alternative to deleting.
- [ ] Update README screenshots once the UI settles.

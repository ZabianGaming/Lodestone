# Lodestone Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A runnable Lodestone desktop app that opens a library folder, stores magnet links and nested folders as per-entry JSON files, lets the user add links (multi-line paste), create/edit/delete folders and links, upload icons, and browse everything as an icon grid.

**Architecture:** Tauri 2 app. All library logic (magnet parsing, on-disk store, icons, settings) lives in Rust and is unit-tested with `cargo test`; the React front end calls it through typed Tauri commands and holds a snapshot of the library in a small store. Pure UI helpers (fallback icons, sorting) are tested with Vitest.

**Tech Stack:** Tauri 2, Rust (serde, serde_json, uuid, chrono, thiserror, image, sha2, tempfile for tests), React 18 + TypeScript + Vite, Zustand, Vitest, `@tauri-apps/plugin-dialog`.

**Spec:** `docs/superpowers/specs/2026-12-03-lodestone-design.md`

**Later plans (not in scope here):** Plan 2 — collections, drag-to-reorder/move, search & sort polish. Plan 3 — TorBox integration, `magnet:` handler, file-watcher reload, sync-conflict view, zip backup/import.

## Global Constraints

- App name `Lodestone`; Tauri identifier `com.zabiangaming.lodestone`; window title `Lodestone`. Windows is the only target.
- The app never contacts BitTorrent peers or the DHT. (No networking at all in this plan.)
- Library layout exactly: `library.json`, `entries/<id>.json`, `collections/<id>.json`, `icons/<hash>.webp`. Create missing dirs on open. `collections/` is created but unused in this plan.
- `library.json` = `{ "formatVersion": 1, "rootChildren": [<uuid>...] }`. All JSON is camelCase, pretty-printed.
- Every file write is atomic: write `<name>.tmp` in the same dir, then rename over the target.
- Info hash is the identity: lower-case 40-char hex for btih (base32 btih converted to hex); v2-only magnets keyed as `btmh:<lower-hex multihash>`. Unique across the library.
- The original magnet string is stored verbatim (trimmed only).
- Icons: resized to fit 256×256 preserving aspect, centered on a transparent 256×256 canvas, encoded WebP (lossless), file name = first 16 hex chars of SHA-256 of the encoded bytes + `.webp`.
- App-local settings (`libraryPath`, `theme`: `system|light|dark`) live in Tauri's app config dir `settings.json` — never in the library folder.
- UI: compact readable layout, subdued neutral/navy surfaces with restrained purple accent, light/dark theme persisted, no decorative badges, slogans or filler copy.
- Work on branch `feature/foundation` from `main`; commit after each task; push to `origin` at the end and verify the remote SHA.

## Review Focus

1. **Damaged or half-synced files in `entries/`** (invalid JSON, a leftover `.tmp`, a cloud "conflicted copy") → library still opens; bad files are skipped and reported as load issues; `.tmp` files ignored. Test in Task 3.
2. **The same torrent in a different spelling** (upper-case hex, base32 hash, different trackers or `dn`) → recognized as a duplicate of the existing entry. Tests in Tasks 2 and 3.
3. **Messy multi-line paste** (blank lines, surrounding spaces, non-magnet text, the same link twice in one paste) → each line classified as added / duplicate / invalid; valid ones still added. Test in Task 3.
4. **Library folder missing at startup** (cloud drive offline, folder moved) → app shows the choose-library screen with the error, not a crash or a blank window. Test in Task 5.
5. **Odd icon files** (very wide image, animated GIF, corrupted/non-image file) → letterboxed 256×256 icon, or a clear error with the entry unchanged. Test in Task 4.

---

### Task 1: Scaffold the app

**Files:**
- Create: `package.json`, `vite.config.ts`, `tsconfig.json`, `index.html`, `src/main.tsx`, `src/App.tsx`, `src-tauri/**` (generated), `src/lib/smoke.test.ts`
- Modify: `.gitignore` (only if the generator adds entries worth keeping)

**Interfaces:**
- Produces: `npm run tauri dev`, `npm test` (Vitest, run once), `cargo test --manifest-path src-tauri/Cargo.toml`.

- [ ] **Step 1:** `git checkout -b feature/foundation` from up-to-date `main`.
- [ ] **Step 2:** Generate with `npm create tauri-app@latest` (React + TypeScript, npm) into a scratch dir, then move its contents into the repo root (the root already has `docs/` and `.gitignore`). Set product name `Lodestone`, identifier `com.zabiangaming.lodestone`, window title `Lodestone`, default window 1200×800, min 800×560.
- [ ] **Step 3:** Add Vitest (`"test": "vitest run"`) and Rust deps listed in Tech Stack (`tempfile` as dev-dependency; `image` with `png`, `jpeg`, `gif`, `webp`, `bmp`, `ico` features); add `@tauri-apps/plugin-dialog` (JS + Rust, registered in `lib.rs`, capability `dialog:default`); add `zustand`.
- [ ] **Step 4:** Write `src/lib/smoke.test.ts`: `expect(1 + 1).toBe(2)`.
- [ ] **Step 5:** Run `npm test` → 1 passed; `cargo test --manifest-path src-tauri/Cargo.toml` → ok; `npm run tauri dev` → window titled "Lodestone" opens (close it).
- [ ] **Step 6:** Commit `chore: scaffold Tauri + React app`.

---

### Task 2: Magnet parsing

**Files:**
- Create: `src-tauri/src/magnet.rs` (+ `mod magnet;` in `lib.rs`)
- Test: inline `#[cfg(test)] mod tests` in `magnet.rs`

**Interfaces:**
- Produces:
  ```rust
  pub struct ParsedMagnet { pub info_hash: String, pub display_name: Option<String>, pub trackers: Vec<String>, pub magnet: String }
  #[derive(thiserror::Error)] pub enum MagnetError { NotMagnet, MissingInfoHash, InvalidInfoHash(String) }
  pub fn parse_magnet(input: &str) -> Result<ParsedMagnet, MagnetError>
  ```

- [ ] **Step 1: Write failing tests**
  - `parses_hex_btih`: `magnet:?xt=urn:btih:C12FE1C06BBA254A9DC9F519B335AA7C1367A88A&dn=Ubuntu+24.04&tr=udp%3A%2F%2Ftracker.example%3A1337` → `info_hash == "c12fe1c06bba254a9dc9f519b335aa7c1367a88a"`, `display_name == Some("Ubuntu 24.04")`, `trackers == ["udp://tracker.example:1337"]`.
  - `base32_btih_matches_hex`: base32 form of the same hash (`YEX6DQDLXISUVHOJ6UM3GNNKPQJWPKEK`) → same `info_hash` as above.
  - `v2_only_uses_btmh_key`: `magnet:?xt=urn:btmh:1220<64 hex>` → `info_hash == "btmh:1220<64 hex lower>"`.
  - `hybrid_prefers_btih`: both `xt=urn:btih:…` and `xt=urn:btmh:…` → btih hex.
  - `trims_and_keeps_original`: input with surrounding whitespace → `magnet` equals the trimmed input exactly.
  - `rejects_non_magnet` (`https://x` → `NotMagnet`), `rejects_missing_hash` (`magnet:?dn=x` → `MissingInfoHash`), `rejects_bad_hash` (`urn:btih:xyz` → `InvalidInfoHash`).
- [ ] **Step 2:** `cargo test --manifest-path src-tauri/Cargo.toml magnet` → FAIL (not defined).
- [ ] **Step 3:** Implement `parse_magnet`. Case-insensitive `magnet:?` prefix; split query on `&`; percent-decode values with `+` → space; base32 (RFC 4648, no padding) → 20 bytes → hex. Write the small base32 decoder inline rather than adding a crate.
- [ ] **Step 4:** Re-run → all pass.
- [ ] **Step 5:** Commit `feat: parse magnet links into info hash, name and trackers`.

---

### Task 3: Data model and library store

**Files:**
- Create: `src-tauri/src/model.rs`, `src-tauri/src/library.rs`
- Test: inline tests in `library.rs` using `tempfile::tempdir()`

**Interfaces:**
- Consumes: `parse_magnet` (Task 2).
- Produces (all serde `rename_all = "camelCase"`; `Entry` is `#[serde(tag = "kind", rename_all = "camelCase")]` → `"link" | "folder"`):
  ```rust
  pub struct Link { id: Uuid, info_hash: String, magnet: String, title: String, icon: Option<String>, notes: String, source_url: Option<String>, tags: Vec<String>, added_at: DateTime<Utc>, updated_at: DateTime<Utc> }
  pub struct Folder { id: Uuid, title: String, icon: Option<String>, notes: String, children: Vec<Uuid>, added_at: DateTime<Utc>, updated_at: DateTime<Utc> }
  pub enum Entry { Link(Link), Folder(Folder) }   // impl Entry { fn id(&self) -> Uuid }
  pub struct Manifest { format_version: u32, root_children: Vec<Uuid> }
  pub struct Snapshot { root_children: Vec<Uuid>, entries: Vec<Entry> }
  pub struct LoadIssue { file: String, message: String }
  pub struct EntryPatch { title: Option<String>, notes: Option<String>, source_url: Option<Option<String>> }
  pub struct AddLinksResult { added: Vec<Link>, duplicates: Vec<DuplicateLine>, invalid: Vec<InvalidLine> }
  pub struct DuplicateLine { line: String, existing_id: Uuid }
  pub struct InvalidLine { line: String, error: String }
  #[derive(thiserror::Error)] pub enum LibraryError { Io(std::io::Error), Json(serde_json::Error), NotFound(Uuid), NotAFolder(Uuid), InvalidMove, Unavailable(PathBuf) }

  impl Library {
    pub fn open(root: &Path) -> Result<(Library, Vec<LoadIssue>), LibraryError>;
    pub fn root(&self) -> &Path;
    pub fn snapshot(&self) -> Snapshot;
    pub fn add_links_from_text(&mut self, parent: Option<Uuid>, text: &str) -> Result<AddLinksResult, LibraryError>;
    pub fn create_folder(&mut self, parent: Option<Uuid>, title: &str) -> Result<Folder, LibraryError>;
    pub fn update_entry(&mut self, id: Uuid, patch: EntryPatch) -> Result<Entry, LibraryError>;
    pub fn set_icon(&mut self, id: Uuid, icon: Option<String>) -> Result<Entry, LibraryError>;
    pub fn move_entry(&mut self, id: Uuid, new_parent: Option<Uuid>, index: usize) -> Result<(), LibraryError>;
    pub fn delete_entry(&mut self, id: Uuid) -> Result<Vec<Uuid>, LibraryError>; // returns all deleted ids
  }
  ```
  `parent: None` means library root. Child order lives only in the parent's `children` / `rootChildren`; the parent index is rebuilt on open.

- [ ] **Step 1: Write failing tests**
  - `open_creates_layout`: empty dir → `library.json` (`formatVersion` 1, empty root), `entries/`, `collections/`, `icons/` exist.
  - `open_missing_dir_is_unavailable`: nonexistent path → `Err(Unavailable)`.
  - `add_and_reopen_roundtrip`: add 2 links + 1 folder, reopen → same snapshot (ids, order, titles); `entries/<id>.json` has `"kind": "link"`.
  - `title_defaults_to_dn_then_hash`: link with `dn` → title is dn; without → first 12 chars of info hash.
  - `paste_classifies_lines`: text with a valid link, a blank line, `  hello  `, the valid link again (base32 spelling), and a link already in the library → `added.len()==1`, `duplicates.len()==2` (with correct `existing_id`s), `invalid.len()==1` (`hello`); blank lines ignored.
  - `add_into_folder`: links added with `parent = Some(folder)` appear in that folder's `children`, not root.
  - `move_reorders_and_reparents`: move within root to index 0; move into folder; `move_entry(folder, Some(child_of_folder), 0)` → `Err(InvalidMove)`; moving into a link → `Err(NotAFolder)`.
  - `delete_folder_is_recursive`: folder containing a link and a subfolder → all three ids returned, files gone, removed from root.
  - `skips_bad_files`: write `entries/garbage.json` (`{nope`), `entries/x.json.tmp`, and a valid entry not listed in any `children` → open succeeds; one `LoadIssue` for `garbage.json`; `.tmp` ignored without issue; orphan appended to `rootChildren`. Also a `rootChildren` id with no file is dropped.
  - `writes_are_atomic`: after any write, no `*.tmp` remains in `entries/`.
- [ ] **Step 2:** `cargo test … library` → FAIL.
- [ ] **Step 3:** Implement `model.rs` types and `library.rs`. Keep entries in a `HashMap<Uuid, Entry>` plus `HashMap<Uuid, Option<Uuid>>` parent index and a `HashMap<String, Uuid>` hash index. One private `write_json_atomic(path, &T)`. Every mutation writes the affected entry files and `library.json` (only when root order changed) and bumps `updated_at`.
- [ ] **Step 4:** Re-run → all pass.
- [ ] **Step 5:** Commit `feat: on-disk library store with folders and duplicate detection`.

---

### Task 4: Icon import

**Files:**
- Create: `src-tauri/src/icons.rs`
- Test: inline tests (generate source images with `image` in a tempdir)

**Interfaces:**
- Produces: `pub fn import_icon(library_root: &Path, source: &Path) -> Result<String, IconError>` returning the file name (e.g. `3f9a…e1.webp`) saved under `icons/`. `#[derive(thiserror::Error)] pub enum IconError { Io(std::io::Error), Decode(String) }`.

- [ ] **Step 1: Write failing tests**
  - `square_png_becomes_256_webp`: 512×512 PNG → file exists in `icons/`, decodes as 256×256.
  - `wide_image_is_letterboxed`: 4000×1000 → output 256×256; pixel (128, 5) alpha == 0, pixel (128, 128) alpha == 255.
  - `same_image_same_name`: importing the same source twice → identical name, one file.
  - `animated_gif_uses_first_frame`: 2-frame GIF → succeeds, 256×256.
  - `garbage_is_decode_error`: text file renamed `.png` → `Err(IconError::Decode(_))`, `icons/` unchanged.
- [ ] **Step 2:** `cargo test … icons` → FAIL.
- [ ] **Step 3:** Implement with `image::open` → `resize` (Lanczos3, fit) → overlay centered on `RgbaImage::new(256,256)` → encode WebP lossless to bytes → SHA-256 name → atomic write (skip if exists).
- [ ] **Step 4:** Re-run → pass.
- [ ] **Step 5:** Commit `feat: import and normalize icons`.

---

### Task 5: Settings and Tauri commands

**Files:**
- Create: `src-tauri/src/settings.rs`, `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs` (state, command registration, icons asset protocol scope)
- Create: `src/lib/types.ts`, `src/lib/api.ts`

**Interfaces:**
- Consumes: `Library` (Task 3), `import_icon` (Task 4).
- Produces Rust:
  ```rust
  pub struct AppSettings { library_path: Option<PathBuf>, theme: Theme }  // Theme: "system"|"light"|"dark", default system
  pub fn load_settings(config_dir: &Path) -> AppSettings;          // missing/corrupt file → default
  pub fn save_settings(config_dir: &Path, s: &AppSettings) -> io::Result<()>;
  pub struct OpenResult { snapshot: Snapshot, issues: Vec<LoadIssue>, library_path: String }
  ```
  Commands (errors returned as `String`): `get_settings() -> AppSettings`, `set_theme(theme)`, `open_library(path) -> OpenResult` (also saves `libraryPath`), `reopen_last_library() -> Option<OpenResult>` (`Err` with message if saved path is unavailable), `get_snapshot() -> Snapshot`, `add_links(parent_id, text) -> AddLinksResult`, `create_folder(parent_id, title) -> Folder`, `update_entry(id, patch) -> Entry`, `move_entry(id, new_parent_id, index)`, `delete_entry(id) -> Vec<Uuid>`, `set_icon_from_file(id, source_path) -> Entry`, `clear_icon(id) -> Entry`, `icon_path(file_name) -> String` (absolute path for `convertFileSrc`).
  State: `Mutex<Option<Library>>`; commands needing a library return `"No library open"` when none.
- Produces TS: `types.ts` mirrors every struct above (camelCase; `Entry = Link | Folder` discriminated by `kind`). `api.ts` exports one typed async function per command with the same camelCase name (`openLibrary`, `addLinks`, …).

- [ ] **Step 1: Write failing tests** (Rust, in `settings.rs`): `missing_settings_is_default`, `corrupt_settings_is_default`, `settings_roundtrip`.
- [ ] **Step 2:** `cargo test … settings` → FAIL.
- [ ] **Step 3:** Implement settings, commands, and registration. Enable Tauri's asset protocol scoped to the library's `icons/` directory (set the scope at runtime when a library opens).
- [ ] **Step 4:** Re-run → pass. Then `npm run tauri dev`, and in devtools call `openLibrary` on a temp folder and `addLinks` with the Task 2 sample magnet → returns one added link. Point settings at a deleted folder and call `reopenLastLibrary` → rejected promise with a message (Review Focus 4).
- [ ] **Step 5:** Commit `feat: settings and Tauri command layer`.

---

### Task 6: App shell, theme and library picker

**Files:**
- Create: `src/styles/theme.css`, `src/state/store.ts`, `src/components/Sidebar.tsx`, `src/components/LibraryPicker.tsx`, `src/components/SettingsPage.tsx`
- Modify: `src/App.tsx`, `src/main.tsx`

**Interfaces:**
- Consumes: `api.ts`, `types.ts` (Task 5).
- Produces: Zustand store `useLibrary` with `{ status: 'loading'|'picker'|'ready', error?: string, snapshot?: Snapshot, entriesById: Map<string, Entry>, issues: LoadIssue[], currentFolderId: string|null, setFolder(id|null), refresh(), applySnapshot(s) }`. Theme applied as `data-theme` on `<html>`.

- [ ] **Step 1:** `theme.css`: tokens on `:root` (light) and `[data-theme="dark"]`, plus `system` via `prefers-color-scheme`. Navy/neutral surfaces, one purple accent, base font 14px, controls ≥ 32px tall.
- [ ] **Step 2:** On startup call `reopenLastLibrary`: result → `ready`; `null` → `picker`; error → `picker` with the error shown above the button. `LibraryPicker` = heading "Choose a library folder", one line explaining it can live in a cloud-synced folder, button "Choose folder…" (dialog plugin, directory mode) → `openLibrary`.
- [ ] **Step 3:** `Sidebar`: "Library" item, "Settings" item; collapse button. `SettingsPage`: library path with "Change…", theme select (System/Light/Dark, persisted via `setTheme`). If `issues.length > 0`, show "N files couldn't be read" with the file names in a collapsible list.
- [ ] **Step 4:** Verify: `npm test` passes; `npm run tauri dev` → first run shows picker; choose folder → empty library view; restart → library reopens directly; theme choice survives restart.
- [ ] **Step 5:** Commit `feat: app shell, theming and library picker`.

---

### Task 7: Library grid and navigation

**Files:**
- Create: `src/lib/fallbackIcon.ts`, `src/lib/fallbackIcon.test.ts`, `src/lib/sort.ts`, `src/lib/sort.test.ts`, `src/components/LibraryView.tsx`, `src/components/Tile.tsx`, `src/components/Breadcrumb.tsx`

**Interfaces:**
- Consumes: `useLibrary` (Task 6), `iconPath` (Task 5).
- Produces: `initials(title: string): string`, `fallbackColor(id: string): string` (CSS `hsl(...)`), `sortChildren(entries: Entry[], mode: 'manual'|'name'|'added'): Entry[]`, `<Tile entry onOpen>`.

- [ ] **Step 1: Write failing tests**
  - `initials`: `"Lord of the Rings"` → `"LR"` (skip `of/the/a/an/and`), `"ubuntu"` → `"U"`, `""` → `"?"`, `"  0 A.D. "` → `"0A"`.
  - `fallbackColor`: same id → same value; two different ids → output matches `/^hsl\(\d+ /`; saturation and lightness fixed (only hue varies).
  - `sortChildren`: `manual` keeps input order; `name` is case-insensitive natural order (`"Game 2"` before `"Game 10"`); `added` newest first.
- [ ] **Step 2:** `npm test` → FAIL.
- [ ] **Step 3:** Implement helpers (hue from a simple string hash of the id; natural sort via `Intl.Collator(undefined, {numeric: true, sensitivity: 'base'})`), then the view: breadcrumb (Library › Folder › Sub), sort select (Manual/Name/Date added, remembered in `localStorage`), responsive grid of tiles (~120px icon, title under it, two-line clamp). Link tile: uploaded icon or initials-on-colour. Folder tile: uploaded icon, else 2×2 mosaic of its first four children (each child's icon or colour), plus a small item count. Double-click / Enter on folder opens it; on link selects it (detail panel in Task 8). Empty folder shows one line: "Nothing here yet — add a link or create a folder."
- [ ] **Step 4:** `npm test` → pass; `npm run tauri dev` with a library seeded via devtools (`addLinks`, `createFolder`) → grid renders, folders open, breadcrumb navigates back, sort modes change order.
- [ ] **Step 5:** Commit `feat: icon grid with folders and breadcrumb navigation`.

---

### Task 8: Add, edit, icon and delete flows

**Files:**
- Create: `src/components/AddLinksDialog.tsx`, `src/components/NewFolderDialog.tsx`, `src/components/DetailPanel.tsx`, `src/components/ConfirmDialog.tsx`
- Modify: `src/components/LibraryView.tsx` (toolbar + panel)

**Interfaces:**
- Consumes: `addLinks`, `createFolder`, `updateEntry`, `setIconFromFile`, `clearIcon`, `deleteEntry`, `getSnapshot` (Task 5); `useLibrary` (Task 6); `Tile` (Task 7).

- [ ] **Step 1:** Toolbar above the grid: "Add links" and "New folder" (both target the current folder).
- [ ] **Step 2:** `AddLinksDialog`: multi-line textarea ("Paste one or more magnet links, one per line"), "Add" button. After submit show a summary — "Added 3 · 1 already in library · 1 not a magnet link" — with the duplicate lines clickable (jumps to the existing entry by opening its parent folder and selecting it) and invalid lines listed with their error. Dialog stays open if anything was invalid.
- [ ] **Step 3:** `DetailPanel` (right side, shown for the selected entry): icon with "Upload icon…" (dialog filter: png, jpg, jpeg, webp, gif, bmp, ico) and "Remove icon"; editable title and notes (save on blur/Enter, revert on Escape); for links also source URL, read-only info hash with copy button, "Copy magnet link" button; for folders an item count. "Delete" opens `ConfirmDialog`: for a folder, "Delete "<title>" and the N items inside it? This can't be undone."
- [ ] **Step 4:** Every mutation refreshes the store from the returned value or `getSnapshot`; errors show inline in the panel/dialog, never as a blank screen.
- [ ] **Step 5:** Verify in `npm run tauri dev`: paste the Review Focus 3 mix → summary matches; upload a wide image and a corrupted file → letterboxed icon / inline error; rename, edit notes, restart → persisted; delete a folder with contents → gone after restart; `npm test` and `cargo test` pass.
- [ ] **Step 6:** Commit `feat: add, edit, icon and delete flows`.
- [ ] **Step 7:** `git push -u origin feature/foundation`; confirm `git ls-remote origin feature/foundation` matches `git rev-parse HEAD`.

# Lodestone — Design

Date: 2026-12-03 · Status: approved

## Intent

Lodestone is a Windows desktop app for keeping magnet links long-term. Links currently pile
up with nowhere durable to live. The archive gives each link a home, an
uploaded icon to tell it apart at a glance, and Plex-style grouping so the main
library stays decluttered even when there are hundreds of links.

Everything revolves around one desktop PC. A second device should be able to
show the same library by syncing the library folder through the owner's
existing cloud-storage provider — no web service, no account.

Downloading happens in TorBox, not in this app.

## Goals

- Store magnet links with title, icon, notes and metadata, keyed by info hash.
- Organize with nestable **folders** (one tile in the library, opens like a
  file-system folder) and hand-ordered **collections** (the same entry can
  appear in many; edits show everywhere because it's stored once).
- Drag-to-reorder inside folders and collections.
- Show the file contents of a single link that bundles many things (e.g. one
  link holding 100 games), fetched through TorBox.
- Act as Windows' default `magnet:` handler; also allow manual paste.
- Plain-file library folder that syncs cleanly via cloud storage; one-click
  zip backup.

## Non-goals

- Downloading torrents, seeding, or any peer-to-peer networking.
- Web sync, accounts, multi-user, mobile apps.
- Scraping sites or browser extensions (may come later; not now).
- Clipboard monitoring.

## Anti-goals

- The app must never contact BitTorrent peers or the DHT itself. All metadata
  comes from TorBox or from the user.
- A sync conflict must never corrupt the whole library.
- The TorBox API key must never be written into the synced library folder.

## Data model

Every entry is either a **Link** or a **Folder**.

- **Link** — one magnet URI.
  - `id` (UUID), `infoHash` (btih, lower-case hex; unique across library),
    `magnet` (original string, kept verbatim), `title` (pre-filled from `dn=`),
    `icon` (optional), `notes`, `sourceUrl` (optional), `tags` (optional),
    `addedAt`, `updatedAt`.
  - `contents` (optional): cached file tree from TorBox — paths and sizes —
    plus `contentsFetchedAt`.
- **Folder** — `id`, `title`, `icon` (optional), `notes`, `children`
  (ordered list of child ids: links or folders), `addedAt`, `updatedAt`.
- **Containment**: every link/folder has exactly one parent — a folder, or the
  library root. The root has its own ordered `children`. (Builder note — my
  call: multi-place membership is handled by collections, so containment stays
  a simple tree and moving an entry is unambiguous.)
- **Collection** — `id`, `title`, `icon` (optional), ordered `items` (ids of
  links or folders). References only; deleting a collection never deletes
  entries. Deleting an entry removes it from every collection.
- **Duplicates**: adding a magnet whose `infoHash` already exists is blocked
  and the app jumps to the existing entry.
- **Icon fallback**: no uploaded icon → initials of the title on a colour
  derived from the id. Folders without an icon show a 2×2 mosaic of their
  first children's icons.

## Library folder (on disk)

User picks the location (e.g. inside their cloud-sync folder).

```
<Library>/
  library.json          # format version, root children order
  entries/<id>.json     # one file per link or folder
  collections/<id>.json # one file per collection
  icons/<hash>.webp     # uploaded icons, resized to 256×256 WebP, content-addressed
```

- Many small files so a sync touches only what changed and a conflict is
  confined to one entry. Writes are atomic (write temp file, then rename).
- The app watches the folder and reloads entries that change externally (the
  second device picking up a sync).
- Cloud-sync conflict copies (e.g. `x (conflicted copy).json`) are detected and
  surfaced in a "Sync conflicts" view so the user can pick a version.
- Concurrent editing on two machines is not prevented (my call): the desktop is
  the expected editor; with per-entry files and last-writer-wins, the worst case
  is one entry needing a conflict pick.
- **Export backup**: zip of the whole library folder. **Import backup**:
  unzip into a chosen empty folder and open it.

App-local settings (not synced), in `%APPDATA%`: library path, theme, window
state. TorBox API key in Windows Credential Manager.

## TorBox integration

Optional; everything else works without a key.

- Settings: paste API key, "Test connection".
- **Fetch contents** (per link, user-triggered; also a bulk "fetch for all
  without contents"):
  1. `checkcached` with `list_files` (batch up to ~100 hashes per call).
  2. If not cached: `torrentinfo` for the magnet/hash.
  3. If still nothing: offer "Add to TorBox to read contents"; after adding,
     read the file list from the user's TorBox torrent list.
  Result saved into the link's `contents`, so each link is fetched once.
- **Send to TorBox** button on each link (adds the magnet to TorBox).
- Endpoint names/methods come from third-party SDK docs; the builder must
  verify against TorBox's official API docs before implementing.

## Capture

- **Add link** dialog: paste one or many magnet URIs (one per line). Each is
  parsed; title pre-filled from `dn=`; choose destination folder; optional icon.
- **Windows `magnet:` handler**: registered on install / from Settings. Clicking
  a magnet link opens (or focuses) the app with the Add dialog pre-filled.
  Settings shows whether the app is currently the default and can re-register.

## UI

- Left sidebar: Library, Collections list (create/rename/reorder), Settings;
  developer/support tools in a collapsible group.
- Main area: icon grid of the current folder, breadcrumb path, search box,
  sort (manual / name / date added). Manual order is drag-to-reorder; drag onto
  a folder tile moves into it; drag onto a sidebar collection adds a reference.
- Opening a link: detail panel with icon, title, notes, info hash, copy magnet,
  Send to TorBox, Fetch contents, and — when contents exist — a file-explorer
  style tree of the torrent's files. (No "open in torrent client": this app is
  the `magnet:` handler and downloads go through TorBox.)
- Search across titles, notes, tags, info hash and cached file names.
- Owner's UI preferences: compact readable layout, subdued neutral/navy
  surfaces with restrained purple accents, light/dark theme persisted, no
  decorative badges or filler copy.

## Approaches considered

| Approach | Trade-off | Outcome |
|---|---|---|
| **Tauri + React** | Small/light app, web UI libraries for grid + drag; Rust core a bit more involved | **Chosen** by owner |
| Electron + React | Easiest web stack, but ~150 MB and heavier | Rejected: heavy for a simple tool |
| .NET WinUI 3 | Native, but grid/drag UI more hand-built | Rejected: slower to build a polished grid |

Storage: per-entry JSON files chosen over a single SQLite database, because a
database file synced by a cloud provider risks whole-library corruption.

## Left to the builder

- Front-end libraries (state management, drag-and-drop, styling), Rust crates,
  test setup, project layout.
- Exact icon fallback colours and grid tile sizes within the UI preferences.
- How the file-tree view handles very large torrents (virtualization etc.).
- Installer format.

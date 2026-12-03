import { useState } from "react";
import { sortChildren, type SortMode } from "../lib/sort";
import type { Entry } from "../lib/types";
import { useLibrary } from "../state/store";
import { AddLinksDialog } from "./AddLinksDialog";
import { Breadcrumb } from "./Breadcrumb";
import { DetailPanel } from "./DetailPanel";
import { FolderPlusIcon, PlusIcon } from "./Icons";
import { NewFolderDialog } from "./NewFolderDialog";
import { Tile } from "./Tile";

const SORT_KEY = "lodestone.sort";

function readSort(): SortMode {
  try {
    const v = localStorage.getItem(SORT_KEY);
    if (v === "manual" || v === "name" || v === "added") return v;
  } catch {
    // ignore
  }
  return "manual";
}

export function LibraryView() {
  const snapshot = useLibrary((s) => s.snapshot);
  const entriesById = useLibrary((s) => s.entriesById);
  const currentFolderId = useLibrary((s) => s.currentFolderId);
  const selectedId = useLibrary((s) => s.selectedId);
  const select = useLibrary((s) => s.select);
  const setFolder = useLibrary((s) => s.setFolder);
  const [sort, setSort] = useState<SortMode>(readSort);
  const [dialog, setDialog] = useState<"add" | "folder" | null>(null);

  const current = currentFolderId ? entriesById.get(currentFolderId) : undefined;
  const childIds = current?.kind === "folder" ? current.children : (snapshot?.rootChildren ?? []);
  const children = sortChildren(
    childIds.map((id) => entriesById.get(id)).filter((e): e is Entry => !!e),
    sort,
  );

  const changeSort = (m: SortMode) => {
    setSort(m);
    try {
      localStorage.setItem(SORT_KEY, m);
    } catch {
      // ignore
    }
  };

  return (
    <div className="library">
      <header className="library-header">
        <Breadcrumb />
        <div className="toolbar">
          <button className="primary" onClick={() => setDialog("add")}>
            <PlusIcon /> Add links
          </button>
          <button onClick={() => setDialog("folder")}>
            <FolderPlusIcon /> New folder
          </button>
          <label className="inline muted">
            Sort
            <select value={sort} onChange={(e) => changeSort(e.target.value as SortMode)} style={{ width: 140 }}>
              <option value="manual">Manual</option>
              <option value="name">Name</option>
              <option value="added">Date added</option>
            </select>
          </label>
        </div>
      </header>

      <div className="library-body">
        <div className="grid-scroll" onClick={(e) => e.target === e.currentTarget && select(null)}>
          {children.length === 0 ? (
            <p className="muted empty">Nothing here yet — add a link or create a folder.</p>
          ) : (
            <div className="grid" onClick={(e) => e.target === e.currentTarget && select(null)}>
              {children.map((entry) => (
                <Tile
                  key={entry.id}
                  entry={entry}
                  selected={entry.id === selectedId}
                  onSelect={() => select(entry.id)}
                  onOpen={() => (entry.kind === "folder" ? setFolder(entry.id) : select(entry.id))}
                />
              ))}
            </div>
          )}
        </div>
        <DetailPanel />
      </div>

      {dialog === "add" && <AddLinksDialog parentId={currentFolderId} onClose={() => setDialog(null)} />}
      {dialog === "folder" && <NewFolderDialog parentId={currentFolderId} onClose={() => setDialog(null)} />}
    </div>
  );
}

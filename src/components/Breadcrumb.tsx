import type { Uuid } from "../lib/types";
import { useLibrary } from "../state/store";

/** Ids from the root down to (and including) `id`. */
export function pathTo(id: Uuid | null, parentById: Map<Uuid, Uuid | null>): Uuid[] {
  const path: Uuid[] = [];
  let cur = id;
  while (cur && !path.includes(cur)) {
    path.unshift(cur);
    cur = parentById.get(cur) ?? null;
  }
  return path;
}

export function Breadcrumb() {
  const current = useLibrary((s) => s.currentFolderId);
  const parentById = useLibrary((s) => s.parentById);
  const entriesById = useLibrary((s) => s.entriesById);
  const setFolder = useLibrary((s) => s.setFolder);
  const path = pathTo(current, parentById);

  return (
    <nav className="breadcrumb" aria-label="Folder path">
      <button className="crumb" onClick={() => setFolder(null)} disabled={!current}>
        Library
      </button>
      {path.map((id, i) => (
        <span key={id} className="crumb-wrap">
          <span className="sep">›</span>
          <button className="crumb" onClick={() => setFolder(id)} disabled={i === path.length - 1}>
            {entriesById.get(id)?.title ?? "…"}
          </button>
        </span>
      ))}
    </nav>
  );
}

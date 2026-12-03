import type { Entry, Folder } from "../lib/types";
import { fallbackColor, initials } from "../lib/fallbackIcon";
import { useIconUrl } from "../lib/iconUrl";
import { useLibrary } from "../state/store";

/** The square artwork for an entry: uploaded icon, folder mosaic, or initials on a colour. */
export function EntryArt({ entry, size }: { entry: Entry; size: number }) {
  const url = useIconUrl(entry.icon);
  if (url) return <img className="art" src={url} alt="" width={size} height={size} draggable={false} />;
  if (entry.kind === "folder") return <FolderMosaic folder={entry} size={size} />;
  return <InitialsArt entry={entry} size={size} />;
}

function InitialsArt({ entry, size }: { entry: Entry; size: number }) {
  return (
    <div
      className="art initials"
      style={{ width: size, height: size, background: fallbackColor(entry.id), fontSize: size * 0.36 }}
    >
      {initials(entry.title)}
    </div>
  );
}

function FolderMosaic({ folder, size }: { folder: Folder; size: number }) {
  const entriesById = useLibrary((s) => s.entriesById);
  const kids = folder.children
    .map((id) => entriesById.get(id))
    .filter((e): e is Entry => !!e)
    .slice(0, 4);
  if (kids.length === 0) return <InitialsArt entry={folder} size={size} />;
  const cell = (size - 6) / 2;
  return (
    <div className="art mosaic" style={{ width: size, height: size }}>
      {kids.map((k) => (
        <MosaicCell key={k.id} entry={k} size={cell} />
      ))}
    </div>
  );
}

function MosaicCell({ entry, size }: { entry: Entry; size: number }) {
  const url = useIconUrl(entry.icon);
  if (url) return <img src={url} alt="" width={size} height={size} draggable={false} />;
  return (
    <div style={{ width: size, height: size, background: fallbackColor(entry.id), fontSize: size * 0.34 }} className="initials">
      {initials(entry.title)}
    </div>
  );
}

interface TileProps {
  entry: Entry;
  selected: boolean;
  onSelect(): void;
  onOpen(): void;
}

export function Tile({ entry, selected, onSelect, onOpen }: TileProps) {
  const count = entry.kind === "folder" ? entry.children.length : null;
  return (
    <div
      className={"tile" + (selected ? " selected" : "")}
      role="button"
      tabIndex={0}
      aria-label={entry.kind === "folder" ? `Folder ${entry.title}, ${count} items` : entry.title}
      onClick={onSelect}
      onDoubleClick={onOpen}
      onKeyDown={(e) => {
        if (e.key === "Enter") onOpen();
        else if (e.key === " ") {
          e.preventDefault();
          onSelect();
        }
      }}
    >
      <div className="tile-art">
        <EntryArt entry={entry} size={112} />
        {count !== null && <span className="count">{count}</span>}
      </div>
      <div className="tile-title" title={entry.title}>
        {entry.title}
      </div>
    </div>
  );
}

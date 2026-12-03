import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import * as api from "../lib/api";
import type { Entry, EntryPatch, Uuid } from "../lib/types";
import { useLibrary } from "../state/store";
import { ConfirmDialog } from "./ConfirmDialog";
import { CloseIcon, CopyIcon } from "./Icons";
import { EntryArt } from "./Tile";

const ICON_EXTENSIONS = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "ico"];

function countDescendants(id: Uuid, entriesById: Map<Uuid, Entry>): number {
  const e = entriesById.get(id);
  if (!e || e.kind !== "folder") return 0;
  return e.children.reduce((n, c) => n + 1 + countDescendants(c, entriesById), 0);
}

/** A text field that saves on blur/Enter and reverts on Escape. */
function EditableField({
  value,
  onSave,
  multiline,
  placeholder,
  label,
}: {
  value: string;
  onSave(v: string): Promise<void>;
  multiline?: boolean;
  placeholder?: string;
  label: string;
}) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);

  const commit = () => {
    if (draft !== value) onSave(draft).catch(() => setDraft(value));
  };
  const onKeyDown = (e: React.KeyboardEvent<HTMLInputElement | HTMLTextAreaElement>) => {
    if (e.key === "Escape") {
      e.stopPropagation();
      setDraft(value);
      (e.target as HTMLElement).blur();
    } else if (e.key === "Enter" && !multiline) {
      (e.target as HTMLElement).blur();
    }
  };

  return multiline ? (
    <textarea
      aria-label={label}
      rows={4}
      value={draft}
      placeholder={placeholder}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={onKeyDown}
    />
  ) : (
    <input
      type="text"
      aria-label={label}
      value={draft}
      placeholder={placeholder}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={onKeyDown}
    />
  );
}

export function DetailPanel() {
  const selectedId = useLibrary((s) => s.selectedId);
  const entriesById = useLibrary((s) => s.entriesById);
  const select = useLibrary((s) => s.select);
  const setFolder = useLibrary((s) => s.setFolder);
  const [error, setError] = useState<string>();
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [copied, setCopied] = useState<string>();

  const entry = selectedId ? entriesById.get(selectedId) : undefined;
  useEffect(() => {
    setError(undefined);
    setCopied(undefined);
  }, [selectedId]);
  if (!entry) return null;

  const run = async (fn: () => Promise<unknown>) => {
    setError(undefined);
    try {
      await fn();
    } catch (e) {
      setError(String(e));
      throw e;
    } finally {
      // Refresh even after an error: a partly failed delete still changed the library.
      await useLibrary.getState().refresh().catch(() => {});
    }
  };

  const patch = (p: EntryPatch) => run(() => api.updateEntry(entry.id, p));

  const uploadIcon = async () => {
    const picked = await open({
      multiple: false,
      directory: false,
      title: "Choose an icon",
      filters: [{ name: "Images", extensions: ICON_EXTENSIONS }],
    });
    if (typeof picked === "string") await run(() => api.setIconFromFile(entry.id, picked)).catch(() => {});
  };

  const copy = async (label: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(label);
    } catch (e) {
      setError(String(e));
    }
  };

  const descendants = entry.kind === "folder" ? countDescendants(entry.id, entriesById) : 0;
  const deleteMessage =
    entry.kind === "folder" && descendants > 0
      ? `Delete “${entry.title}” and the ${descendants} ${descendants === 1 ? "item" : "items"} inside it? This can't be undone.`
      : `Delete “${entry.title}”? This can't be undone.`;

  return (
    <aside className="detail" aria-label="Details">
      <div className="detail-top">
        <button className="icon-btn ghost" onClick={() => select(null)} aria-label="Close details">
          <CloseIcon />
        </button>
      </div>

      <div className="detail-art">
        <EntryArt entry={entry} size={128} />
        <div className="inline" style={{ flexWrap: "wrap", justifyContent: "center" }}>
          <button onClick={uploadIcon}>Upload icon…</button>
          {entry.icon && (
            <button onClick={() => run(() => api.clearIcon(entry.id)).catch(() => {})}>Remove icon</button>
          )}
        </div>
      </div>

      {error && <p className="error-text">{error}</p>}

      <div className="field">
        <label>Title</label>
        <EditableField label="Title" value={entry.title} onSave={(title) => patch({ title })} />
      </div>

      {entry.kind === "link" ? (
        <>
          <div className="field">
            <label>Magnet link</label>
            <button className="primary" onClick={() => copy("magnet", entry.magnet)}>
              <CopyIcon /> {copied === "magnet" ? "Copied" : "Copy magnet link"}
            </button>
          </div>
          <div className="field">
            <label>Info hash</label>
            <div className="inline">
              <span className="path hash">{entry.infoHash}</span>
              <button className="icon-btn" onClick={() => copy("hash", entry.infoHash)} aria-label="Copy info hash" title="Copy info hash">
                <CopyIcon />
              </button>
            </div>
            {copied === "hash" && <span className="muted small">Copied</span>}
          </div>
          <div className="field">
            <label>Source URL</label>
            <EditableField
              label="Source URL"
              value={entry.sourceUrl ?? ""}
              placeholder="Where you found it (optional)"
              onSave={(v) => patch({ sourceUrl: v.trim() ? v.trim() : null })}
            />
          </div>
        </>
      ) : (
        <div className="field">
          <label>Contents</label>
          <div className="inline">
            <span>
              {entry.children.length} {entry.children.length === 1 ? "item" : "items"}
            </span>
            <button onClick={() => setFolder(entry.id)}>Open folder</button>
          </div>
        </div>
      )}

      <div className="field">
        <label>Notes</label>
        <EditableField label="Notes" multiline value={entry.notes} onSave={(notes) => patch({ notes })} />
      </div>

      <div className="field detail-meta muted small">Added {new Date(entry.addedAt).toLocaleString()}</div>

      <div className="detail-bottom">
        <button className="danger" onClick={() => setConfirmDelete(true)}>
          Delete
        </button>
      </div>

      {confirmDelete && (
        <ConfirmDialog
          title={entry.kind === "folder" ? "Delete folder" : "Delete link"}
          message={deleteMessage}
          confirmLabel="Delete"
          onConfirm={() => run(() => api.deleteEntry(entry.id))}
          onClose={() => setConfirmDelete(false)}
        />
      )}
    </aside>
  );
}

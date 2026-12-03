import { useState } from "react";
import * as api from "../lib/api";
import type { AddLinksResult, Uuid } from "../lib/types";
import { useLibrary } from "../state/store";
import { Modal } from "./Modal";

export function AddLinksDialog({ parentId, onClose }: { parentId: Uuid | null; onClose(): void }) {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [result, setResult] = useState<AddLinksResult>();
  const entriesById = useLibrary((s) => s.entriesById);

  const add = async () => {
    setBusy(true);
    setError(undefined);
    try {
      const r = await api.addLinks(parentId, text);
      await useLibrary.getState().refresh();
      if (r.invalid.length === 0 && r.duplicates.length === 0) {
        if (r.added.length === 1) useLibrary.getState().select(r.added[0].id);
        onClose();
        return;
      }
      setResult(r);
      // Leave only the lines that still need attention.
      setText(r.invalid.map((i) => i.line).join("\n"));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const jumpTo = (id: Uuid) => {
    const { parentById, setFolder, select } = useLibrary.getState();
    setFolder(parentById.get(id) ?? null);
    select(id);
    onClose();
  };

  const summary = result && (
    <div className="add-summary">
      <p>
        Added {result.added.length}
        {result.duplicates.length > 0 && ` · ${result.duplicates.length} already in library`}
        {result.invalid.length > 0 &&
          ` · ${result.invalid.length} not ${result.invalid.length === 1 ? "a magnet link" : "magnet links"}`}
      </p>
      {result.duplicates.length > 0 && (
        <ul>
          {result.duplicates.map((d, i) => (
            <li key={i}>
              <button className="link-btn" onClick={() => jumpTo(d.existingId)}>
                {entriesById.get(d.existingId)?.title ?? d.line}
              </button>
              <span className="muted"> — already saved, click to show it</span>
            </li>
          ))}
        </ul>
      )}
      {result.invalid.length > 0 && (
        <ul>
          {result.invalid.map((v, i) => (
            <li key={i}>
              <span className="path">{v.line.length > 80 ? v.line.slice(0, 80) + "…" : v.line}</span>
              <span className="error-text"> — {v.error}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );

  return (
    <Modal
      title="Add links"
      onClose={onClose}
      width={600}
      footer={
        <>
          <button onClick={onClose}>{result ? "Done" : "Cancel"}</button>
          <button className="primary" onClick={add} disabled={busy || !text.trim()}>
            Add
          </button>
        </>
      }
    >
      <label className="muted" htmlFor="add-links-text">
        Paste one or more magnet links, one per line.
      </label>
      <textarea
        id="add-links-text"
        autoFocus
        rows={8}
        spellCheck={false}
        wrap="off"
        value={text}
        onChange={(e) => setText(e.target.value)}
        style={{ marginTop: 6, fontFamily: "Cascadia Mono, Consolas, monospace", fontSize: 12.5 }}
      />
      {error && <p className="error-text">{error}</p>}
      {summary}
    </Modal>
  );
}

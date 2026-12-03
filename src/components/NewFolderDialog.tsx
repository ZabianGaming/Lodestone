import { useState } from "react";
import * as api from "../lib/api";
import type { Uuid } from "../lib/types";
import { useLibrary } from "../state/store";
import { Modal } from "./Modal";

export function NewFolderDialog({ parentId, onClose }: { parentId: Uuid | null; onClose(): void }) {
  const [title, setTitle] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();

  const create = async () => {
    setBusy(true);
    setError(undefined);
    try {
      const f = await api.createFolder(parentId, title);
      await useLibrary.getState().refresh();
      useLibrary.getState().select(f.id);
      onClose();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  return (
    <Modal
      title="New folder"
      onClose={onClose}
      width={400}
      footer={
        <>
          <button onClick={onClose}>Cancel</button>
          <button className="primary" onClick={create} disabled={busy}>
            Create
          </button>
        </>
      }
    >
      <input
        type="text"
        autoFocus
        placeholder="Folder name"
        value={title}
        onChange={(e) => setTitle(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && create()}
      />
      {error && <p className="error-text">{error}</p>}
    </Modal>
  );
}

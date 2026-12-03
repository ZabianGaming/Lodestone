import { open } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { useLibrary } from "../state/store";

/** Opens a folder picker and loads it as the library. Returns false if cancelled or failed. */
export async function chooseLibraryFolder(): Promise<boolean> {
  const picked = await open({ directory: true, multiple: false, title: "Choose a library folder" });
  if (typeof picked !== "string") return false;
  try {
    await useLibrary.getState().open(picked);
    return true;
  } catch {
    return false;
  }
}

export function LibraryPicker() {
  const error = useLibrary((s) => s.error);
  const [busy, setBusy] = useState(false);

  const choose = async () => {
    setBusy(true);
    try {
      await chooseLibraryFolder();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="picker">
      <h1>Choose a library folder</h1>
      {error && <p className="error-text">{error}</p>}
      <p className="muted">
        Lodestone keeps your links and icons in this folder. Put it inside a cloud-synced folder to have the
        same library on another device.
      </p>
      <button className="primary" onClick={choose} disabled={busy}>
        Choose folder…
      </button>
    </div>
  );
}

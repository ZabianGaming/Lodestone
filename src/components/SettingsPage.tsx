import { useState } from "react";
import type { Theme } from "../lib/types";
import { useLibrary } from "../state/store";
import { chooseLibraryFolder } from "./LibraryPicker";

export function SettingsPage() {
  const libraryPath = useLibrary((s) => s.libraryPath);
  const theme = useLibrary((s) => s.theme);
  const setTheme = useLibrary((s) => s.setTheme);
  const issues = useLibrary((s) => s.issues);
  const error = useLibrary((s) => s.error);
  const [showIssues, setShowIssues] = useState(false);

  return (
    <div className="page">
      <h1>Settings</h1>

      <div className="settings-row">
        <div className="label">Library folder</div>
        <div className="inline">
          <span className="path">{libraryPath}</span>
          <button onClick={() => chooseLibraryFolder()}>Change…</button>
        </div>
        <div className="desc muted">Links and icons are stored here. Choose a cloud-synced folder to share it across devices.</div>
        {error && <div className="desc error-text">{error}</div>}
      </div>

      <div className="settings-row">
        <div className="label">Theme</div>
        <div>
          <select value={theme} onChange={(e) => setTheme(e.target.value as Theme)} style={{ maxWidth: 200 }}>
            <option value="system">System</option>
            <option value="light">Light</option>
            <option value="dark">Dark</option>
          </select>
        </div>
      </div>

      {issues.length > 0 && (
        <div className="settings-row">
          <div className="label">Unreadable files</div>
          <div>
            <button onClick={() => setShowIssues(!showIssues)}>
              {issues.length} {issues.length === 1 ? "file" : "files"} couldn't be read {showIssues ? "▾" : "▸"}
            </button>
          </div>
          <div className="desc muted">These files in the library's entries folder were skipped when it opened.</div>
          {showIssues && (
            <ul className="desc" style={{ margin: 0, paddingLeft: 18 }}>
              {issues.map((i) => (
                <li key={i.file}>
                  <span className="path">{i.file}</span> — <span className="muted">{i.message}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}

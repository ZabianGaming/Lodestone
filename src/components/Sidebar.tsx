import { useState } from "react";
import { useLibrary } from "../state/store";
import { ChevronLeftIcon, ChevronRightIcon, LibraryIcon, SettingsIcon } from "./Icons";

const KEY = "lodestone.sidebarCollapsed";

function readCollapsed() {
  try {
    return localStorage.getItem(KEY) === "1";
  } catch {
    return false;
  }
}

export function Sidebar() {
  const page = useLibrary((s) => s.page);
  const setPage = useLibrary((s) => s.setPage);
  const setFolder = useLibrary((s) => s.setFolder);
  const [collapsed, setCollapsed] = useState(readCollapsed);

  const toggle = () => {
    const next = !collapsed;
    setCollapsed(next);
    try {
      localStorage.setItem(KEY, next ? "1" : "0");
    } catch {
      // Not persisted; fine.
    }
  };

  const item = (key: "library" | "settings", label: string, Icon: typeof LibraryIcon, onClick: () => void) => (
    <button
      className={"nav-item" + (page === key ? " active" : "")}
      onClick={onClick}
      title={collapsed ? label : undefined}
      aria-label={label}
    >
      <Icon />
      {!collapsed && <span>{label}</span>}
    </button>
  );

  return (
    <nav className={"sidebar" + (collapsed ? " collapsed" : "")}>
      <button
        className="icon-btn collapse-btn"
        onClick={toggle}
        aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
        title={collapsed ? "Expand sidebar" : "Collapse sidebar"}
      >
        {collapsed ? <ChevronRightIcon /> : <ChevronLeftIcon />}
      </button>
      {item("library", "Library", LibraryIcon, () => setFolder(null))}
      <div style={{ flex: 1 }} />
      {item("settings", "Settings", SettingsIcon, () => setPage("settings"))}
    </nav>
  );
}

// Typed wrappers around the Tauri commands in src-tauri/src/commands.rs.

import { invoke } from "@tauri-apps/api/core";
import type {
  AddLinksResult,
  AppSettings,
  Entry,
  EntryPatch,
  NewFolder,
  OpenResult,
  Snapshot,
  Theme,
  Uuid,
} from "./types";

export const getSettings = () => invoke<AppSettings>("get_settings");
export const setTheme = (theme: Theme) => invoke<void>("set_theme", { theme });
export const openLibrary = (path: string) => invoke<OpenResult>("open_library", { path });
export const reopenLastLibrary = () => invoke<OpenResult | null>("reopen_last_library");
export const getSnapshot = () => invoke<Snapshot>("get_snapshot");
export const addLinks = (parentId: Uuid | null, text: string) =>
  invoke<AddLinksResult>("add_links", { parentId, text });
export const createFolder = (parentId: Uuid | null, title: string) =>
  invoke<NewFolder>("create_folder", { parentId, title });
export const updateEntry = (id: Uuid, patch: EntryPatch) => invoke<Entry>("update_entry", { id, patch });
export const moveEntry = (id: Uuid, newParentId: Uuid | null, index: number) =>
  invoke<void>("move_entry", { id, newParentId, index });
export const deleteEntry = (id: Uuid) => invoke<Uuid[]>("delete_entry", { id });
export const setIconFromFile = (id: Uuid, sourcePath: string) =>
  invoke<Entry>("set_icon_from_file", { id, sourcePath });
export const clearIcon = (id: Uuid) => invoke<Entry>("clear_icon", { id });
export const iconPath = (fileName: string) => invoke<string>("icon_path", { fileName });

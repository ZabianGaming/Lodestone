import { convertFileSrc } from "@tauri-apps/api/core";
import { useLibrary } from "../state/store";

/** URL for a stored icon file name, served from the library's icons/ folder. */
export function useIconUrl(name: string | null | undefined): string | null {
  const root = useLibrary((s) => s.libraryPath);
  if (!name || !root) return null;
  return convertFileSrc(`${root.replace(/[\\/]+$/, "")}/icons/${name}`);
}

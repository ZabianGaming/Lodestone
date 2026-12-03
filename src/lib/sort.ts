import type { Entry } from "./types";

export type SortMode = "manual" | "name" | "added";

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

export function sortChildren(entries: Entry[], mode: SortMode): Entry[] {
  const out = [...entries];
  if (mode === "name") out.sort((a, b) => collator.compare(a.title, b.title));
  else if (mode === "added") out.sort((a, b) => b.addedAt.localeCompare(a.addedAt));
  return out;
}

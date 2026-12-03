import { create } from "zustand";
import * as api from "../lib/api";
import type { Entry, LoadIssue, OpenResult, Snapshot, Theme, Uuid } from "../lib/types";

export type Page = "library" | "settings";

interface LibraryState {
  status: "loading" | "picker" | "ready";
  error?: string;
  libraryPath?: string;
  snapshot?: Snapshot;
  entriesById: Map<Uuid, Entry>;
  /** Entry id -> parent folder id (null = library root). */
  parentById: Map<Uuid, Uuid | null>;
  issues: LoadIssue[];
  currentFolderId: Uuid | null;
  selectedId: Uuid | null;
  theme: Theme;
  page: Page;

  init(): Promise<void>;
  open(path: string): Promise<void>;
  setFolder(id: Uuid | null): void;
  select(id: Uuid | null): void;
  refresh(): Promise<void>;
  applySnapshot(s: Snapshot): void;
  setTheme(t: Theme): Promise<void>;
  setPage(p: Page): void;
}

export function applyThemeAttr(theme: Theme) {
  const el = document.documentElement;
  if (theme === "system") delete el.dataset.theme;
  else el.dataset.theme = theme;
}

function indexes(s: Snapshot) {
  const entriesById = new Map(s.entries.map((e) => [e.id, e] as const));
  const parentById = new Map<Uuid, Uuid | null>();
  for (const id of s.rootChildren) parentById.set(id, null);
  for (const e of s.entries) if (e.kind === "folder") for (const c of e.children) parentById.set(c, e.id);
  return { entriesById, parentById };
}

export const useLibrary = create<LibraryState>((set, get) => {
  const opened = (r: OpenResult) => {
    set({
      status: "ready",
      error: undefined,
      libraryPath: r.libraryPath,
      issues: r.issues,
      currentFolderId: null,
      selectedId: null,
      page: "library",
    });
    get().applySnapshot(r.snapshot);
  };

  return {
    status: "loading",
    entriesById: new Map(),
    parentById: new Map(),
    issues: [],
    currentFolderId: null,
    selectedId: null,
    theme: "system",
    page: "library",

    async init() {
      try {
        const settings = await api.getSettings();
        set({ theme: settings.theme });
        applyThemeAttr(settings.theme);
      } catch {
        // Defaults are fine.
      }
      try {
        const r = await api.reopenLastLibrary();
        if (r) opened(r);
        else set({ status: "picker" });
      } catch (e) {
        set({ status: "picker", error: String(e) });
      }
    },

    async open(path) {
      try {
        opened(await api.openLibrary(path));
      } catch (e) {
        set({ error: String(e) });
        throw e;
      }
    },

    setFolder(id) {
      set({ currentFolderId: id, selectedId: null, page: "library" });
    },

    select(id) {
      set({ selectedId: id });
    },

    async refresh() {
      get().applySnapshot(await api.getSnapshot());
    },

    applySnapshot(s) {
      const { entriesById, parentById } = indexes(s);
      const { currentFolderId, selectedId } = get();
      set({
        snapshot: s,
        entriesById,
        parentById,
        // Fall back to the root if the open folder vanished.
        currentFolderId: currentFolderId && entriesById.has(currentFolderId) ? currentFolderId : null,
        selectedId: selectedId && entriesById.has(selectedId) ? selectedId : null,
      });
    },

    async setTheme(t) {
      set({ theme: t });
      applyThemeAttr(t);
      await api.setTheme(t);
    },

    setPage(p) {
      set({ page: p });
    },
  };
});

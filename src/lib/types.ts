// Mirrors src-tauri/src/model.rs, settings.rs and commands.rs (camelCase JSON).

export type Uuid = string;

export interface Link {
  kind: "link";
  id: Uuid;
  infoHash: string;
  magnet: string;
  title: string;
  icon: string | null;
  notes: string;
  sourceUrl: string | null;
  tags: string[];
  addedAt: string;
  updatedAt: string;
}

export interface Folder {
  kind: "folder";
  id: Uuid;
  title: string;
  icon: string | null;
  notes: string;
  children: Uuid[];
  addedAt: string;
  updatedAt: string;
}

export type Entry = Link | Folder;

export interface Snapshot {
  rootChildren: Uuid[];
  entries: Entry[];
}

export interface LoadIssue {
  file: string;
  message: string;
}

export interface EntryPatch {
  title?: string;
  notes?: string;
  /** `null` clears the source URL; omit for no change. */
  sourceUrl?: string | null;
}

export interface DuplicateLine {
  line: string;
  existingId: Uuid;
}

export interface InvalidLine {
  line: string;
  error: string;
}

/** Bare structs (no `kind` tag) as returned by addLinks / createFolder. */
export type NewLink = Omit<Link, "kind">;
export type NewFolder = Omit<Folder, "kind">;

export interface AddLinksResult {
  added: NewLink[];
  duplicates: DuplicateLine[];
  invalid: InvalidLine[];
}

export type Theme = "system" | "light" | "dark";

export interface AppSettings {
  libraryPath: string | null;
  theme: Theme;
}

export interface OpenResult {
  snapshot: Snapshot;
  issues: LoadIssue[];
  libraryPath: string;
}

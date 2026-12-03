//! On-disk library: `library.json` + one JSON file per entry under `entries/`.
//!
//! Child order lives only in the parent (folder `children` or manifest
//! `rootChildren`). Those stored lists are never "repaired" on disk: ids whose
//! files haven't synced yet are kept, and the resolved tree shown to the user
//! is rebuilt in memory after every change.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::Serialize;
use uuid::Uuid;

use crate::magnet::parse_magnet;
use crate::model::*;

pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("entry not found: {0}")]
    NotFound(Uuid),
    #[error("not a folder: {0}")]
    NotAFolder(Uuid),
    #[error("a folder can't be moved into itself or one of its subfolders")]
    InvalidMove,
    #[error("library folder is unavailable: {}", .0.display())]
    Unavailable(PathBuf),
    #[error("{0} item(s) couldn't be removed because their files are in use; they were kept in the library")]
    PartialDelete(usize),
}

pub struct Library {
    root: PathBuf,
    /// Root order exactly as stored on disk (may contain ids whose files haven't synced yet).
    manifest: Manifest,
    /// Entries as stored on disk; folder `children` are raw too.
    entries: HashMap<Uuid, Entry>,
    /// Extra files carrying an entry's id (sync conflict copies, misnamed files).
    extra_files: HashMap<Uuid, Vec<PathBuf>>,
    /// Resolved tree: entry id -> parent folder id (`None` = library root).
    parents: HashMap<Uuid, Option<Uuid>>,
    /// Resolved children per container (`None` = root), dangling ids removed,
    /// orphans attached to the root. Never written to disk.
    view: HashMap<Option<Uuid>, Vec<Uuid>>,
    /// Info hash -> link id.
    hashes: HashMap<String, Uuid>,
}

impl Library {
    pub fn open(root: &Path) -> Result<(Library, Vec<LoadIssue>), LibraryError> {
        if !root.is_dir() {
            return Err(LibraryError::Unavailable(root.to_path_buf()));
        }
        for sub in ["entries", "collections", "icons"] {
            fs::create_dir_all(root.join(sub))?;
        }
        let mut issues = Vec::new();

        let manifest_path = root.join("library.json");
        let manifest = if manifest_path.exists() {
            match serde_json::from_str::<Manifest>(&fs::read_to_string(&manifest_path)?) {
                Ok(m) => m,
                Err(e) => {
                    issues.push(LoadIssue { file: "library.json".into(), message: e.to_string() });
                    Manifest { format_version: FORMAT_VERSION, root_children: Vec::new() }
                }
            }
        } else {
            let m = Manifest { format_version: FORMAT_VERSION, root_children: Vec::new() };
            write_json_atomic(&manifest_path, &m)?;
            m
        };

        let mut files: Vec<_> = fs::read_dir(root.join("entries"))?.collect::<Result<_, _>>()?;
        files.sort_by_key(|f| f.file_name());
        let mut parsed = Vec::new();
        for file in files {
            let name = file.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".json") {
                continue; // leftover .tmp files and anything else
            }
            let result = fs::read_to_string(file.path())
                .map_err(|e| e.to_string())
                .and_then(|s| serde_json::from_str::<Entry>(&s).map_err(|e| e.to_string()));
            match result {
                Ok(entry) => parsed.push((name, file.path(), entry)),
                Err(message) => issues.push(LoadIssue { file: name, message }),
            }
        }

        // The file named `<id>.json` is the real one; anything else with the
        // same id (cloud "conflicted copy" files etc.) is reported, never loaded over it.
        let mut entries = HashMap::new();
        let mut extra_files: HashMap<Uuid, Vec<PathBuf>> = HashMap::new();
        let (canonical, others): (Vec<_>, Vec<_>) =
            parsed.into_iter().partition(|(name, _, e)| *name == format!("{}.json", e.id()));
        for (_, _, entry) in canonical {
            entries.insert(entry.id(), entry);
        }
        for (name, path, entry) in others {
            let id = entry.id();
            if entries.contains_key(&id) {
                issues.push(LoadIssue { file: name, message: format!("conflicting copy of entry {id}; the original was kept") });
            } else {
                entries.insert(id, entry);
            }
            extra_files.entry(id).or_default().push(path);
        }

        let mut lib = Library {
            root: root.to_path_buf(),
            manifest,
            entries,
            extra_files,
            parents: HashMap::new(),
            view: HashMap::new(),
            hashes: HashMap::new(),
        };
        lib.rebuild();
        Ok((lib, issues))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn snapshot(&self) -> Snapshot {
        let entries = self
            .entries
            .values()
            .map(|e| match e {
                Entry::Folder(f) => {
                    let mut f = f.clone();
                    f.children = self.view.get(&Some(f.id)).cloned().unwrap_or_default();
                    Entry::Folder(f)
                }
                other => other.clone(),
            })
            .collect();
        Snapshot { root_children: self.view.get(&None).cloned().unwrap_or_default(), entries }
    }

    pub fn add_links_from_text(&mut self, parent: Option<Uuid>, text: &str) -> Result<AddLinksResult, LibraryError> {
        self.require_container(parent)?;
        let mut result = AddLinksResult::default();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let parsed = match parse_magnet(line) {
                Ok(p) => p,
                Err(e) => {
                    result.invalid.push(InvalidLine { line: line.to_string(), error: e.to_string() });
                    continue;
                }
            };
            if let Some(&existing_id) = self.hashes.get(&parsed.info_hash) {
                result.duplicates.push(DuplicateLine { line: line.to_string(), existing_id });
                continue;
            }
            let now = Utc::now();
            let title = parsed
                .display_name
                .clone()
                .unwrap_or_else(|| parsed.info_hash.chars().take(12).collect());
            let link = Link {
                id: Uuid::new_v4(),
                info_hash: parsed.info_hash,
                magnet: parsed.magnet,
                title,
                icon: None,
                notes: String::new(),
                source_url: None,
                tags: Vec::new(),
                added_at: now,
                updated_at: now,
            };
            self.write_entry(&Entry::Link(link.clone()))?;
            self.hashes.insert(link.info_hash.clone(), link.id);
            self.entries.insert(link.id, Entry::Link(link.clone()));
            self.raw_children_mut(parent).push(link.id);
            result.added.push(link);
        }
        if !result.added.is_empty() {
            self.save_container(parent)?;
        }
        self.rebuild();
        Ok(result)
    }

    pub fn create_folder(&mut self, parent: Option<Uuid>, title: &str) -> Result<Folder, LibraryError> {
        self.require_container(parent)?;
        let now = Utc::now();
        let title = title.trim();
        let folder = Folder {
            id: Uuid::new_v4(),
            title: if title.is_empty() { "New folder".into() } else { title.into() },
            icon: None,
            notes: String::new(),
            children: Vec::new(),
            added_at: now,
            updated_at: now,
        };
        self.write_entry(&Entry::Folder(folder.clone()))?;
        self.entries.insert(folder.id, Entry::Folder(folder.clone()));
        self.raw_children_mut(parent).push(folder.id);
        self.save_container(parent)?;
        self.rebuild();
        Ok(folder)
    }

    pub fn update_entry(&mut self, id: Uuid, patch: EntryPatch) -> Result<Entry, LibraryError> {
        let entry = self.entries.get_mut(&id).ok_or(LibraryError::NotFound(id))?;
        let title = patch.title.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        match entry {
            Entry::Link(l) => {
                if let Some(t) = title {
                    l.title = t;
                }
                if let Some(n) = patch.notes {
                    l.notes = n;
                }
                if let Some(s) = patch.source_url {
                    l.source_url = s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
                }
                l.updated_at = Utc::now();
            }
            Entry::Folder(f) => {
                if let Some(t) = title {
                    f.title = t;
                }
                if let Some(n) = patch.notes {
                    f.notes = n;
                }
                f.updated_at = Utc::now();
            }
        }
        let entry = entry.clone();
        self.write_entry(&entry)?;
        Ok(entry)
    }

    pub fn set_icon(&mut self, id: Uuid, icon: Option<String>) -> Result<Entry, LibraryError> {
        let entry = self.entries.get_mut(&id).ok_or(LibraryError::NotFound(id))?;
        match entry {
            Entry::Link(l) => {
                l.icon = icon;
                l.updated_at = Utc::now();
            }
            Entry::Folder(f) => {
                f.icon = icon;
                f.updated_at = Utc::now();
            }
        }
        let entry = entry.clone();
        self.write_entry(&entry)?;
        Ok(entry)
    }

    /// `index` is a position in the destination as the user sees it (the snapshot order).
    pub fn move_entry(&mut self, id: Uuid, new_parent: Option<Uuid>, index: usize) -> Result<(), LibraryError> {
        let old_parent = *self.parents.get(&id).ok_or(LibraryError::NotFound(id))?;
        self.require_container(new_parent)?;
        if let Some(p) = new_parent {
            if p == id || self.is_descendant(p, id) {
                return Err(LibraryError::InvalidMove);
            }
        }
        let visible: Vec<Uuid> = self.view.get(&new_parent).cloned().unwrap_or_default().into_iter().filter(|c| *c != id).collect();
        self.raw_children_mut(old_parent).retain(|c| *c != id);
        let raw = self.raw_children_mut(new_parent);
        raw.retain(|c| *c != id);
        let at = visible
            .get(index)
            .and_then(|target| raw.iter().position(|c| c == target))
            .unwrap_or(raw.len());
        raw.insert(at, id);
        self.save_container(old_parent)?;
        if new_parent != old_parent {
            self.save_container(new_parent)?;
        }
        self.rebuild();
        Ok(())
    }

    /// Deletes an entry and everything inside it. Files that can't be removed
    /// (e.g. held open by a sync client) keep their entries in the library, and
    /// the call reports how many were kept.
    pub fn delete_entry(&mut self, id: Uuid) -> Result<Vec<Uuid>, LibraryError> {
        let parent = *self.parents.get(&id).ok_or(LibraryError::NotFound(id))?;
        let mut doomed = Vec::new();
        let mut stack = vec![id];
        while let Some(cur) = stack.pop() {
            doomed.push(cur);
            stack.extend(self.view.get(&Some(cur)).into_iter().flatten().copied());
        }

        let mut deleted = Vec::new();
        let mut kept = 0;
        for d in doomed {
            if remove_if_exists(&self.entry_path(d)).is_err() {
                kept += 1;
                continue;
            }
            for extra in self.extra_files.remove(&d).unwrap_or_default() {
                let _ = remove_if_exists(&extra);
            }
            self.entries.remove(&d);
            deleted.push(d);
        }
        if deleted.contains(&id) {
            self.raw_children_mut(parent).retain(|c| *c != id);
            self.save_container(parent)?;
        }
        self.rebuild();
        if kept > 0 {
            return Err(LibraryError::PartialDelete(kept));
        }
        Ok(deleted)
    }

    // ---- internals ----

    /// Resolve the tree from the raw (on-disk) lists: walk from the root,
    /// skip dangling or repeated ids, and attach unreached entries to the root.
    /// Only `parents`, `view` and `hashes` change; nothing is written.
    fn rebuild(&mut self) {
        self.parents.clear();
        self.view.clear();
        let mut visited: HashSet<Uuid> = HashSet::new();
        let mut root_view = Vec::new();
        let mut queue: VecDeque<Uuid> = VecDeque::new();
        for &id in &self.manifest.root_children {
            if self.entries.contains_key(&id) && visited.insert(id) {
                self.parents.insert(id, None);
                root_view.push(id);
                queue.push_back(id);
            }
        }
        self.walk(&mut queue, &mut visited);

        // Orphans: prefer ones no other orphan folder claims, oldest first.
        loop {
            let mut unreached: Vec<&Entry> = self.entries.values().filter(|e| !visited.contains(&e.id())).collect();
            if unreached.is_empty() {
                break;
            }
            let claimed: HashSet<Uuid> = unreached
                .iter()
                .filter_map(|e| match e {
                    Entry::Folder(f) => Some(f.children.iter().copied()),
                    _ => None,
                })
                .flatten()
                .collect();
            unreached.sort_by_key(|e| (claimed.contains(&e.id()), added_at(e), e.id()));
            let id = unreached[0].id();
            visited.insert(id);
            self.parents.insert(id, None);
            root_view.push(id);
            queue.push_back(id);
            self.walk(&mut queue, &mut visited);
        }
        self.view.insert(None, root_view);

        self.hashes.clear();
        let mut links: Vec<&Link> = self
            .entries
            .values()
            .filter_map(|e| match e {
                Entry::Link(l) => Some(l),
                _ => None,
            })
            .collect();
        links.sort_by_key(|l| (l.added_at, l.id));
        for l in links {
            self.hashes.entry(l.info_hash.clone()).or_insert(l.id);
        }
    }

    fn walk(&mut self, queue: &mut VecDeque<Uuid>, visited: &mut HashSet<Uuid>) {
        while let Some(id) = queue.pop_front() {
            let children = match self.entries.get(&id) {
                Some(Entry::Folder(f)) => f.children.clone(),
                _ => continue,
            };
            let mut resolved = Vec::with_capacity(children.len());
            for c in children {
                if self.entries.contains_key(&c) && visited.insert(c) {
                    self.parents.insert(c, Some(id));
                    resolved.push(c);
                    queue.push_back(c);
                }
            }
            self.view.insert(Some(id), resolved);
        }
    }

    fn is_descendant(&self, candidate: Uuid, ancestor: Uuid) -> bool {
        let mut cur = self.parents.get(&candidate).copied().flatten();
        while let Some(p) = cur {
            if p == ancestor {
                return true;
            }
            cur = self.parents.get(&p).copied().flatten();
        }
        false
    }

    fn require_container(&self, parent: Option<Uuid>) -> Result<(), LibraryError> {
        match parent {
            None => Ok(()),
            Some(p) => match self.entries.get(&p) {
                Some(Entry::Folder(_)) => Ok(()),
                Some(_) => Err(LibraryError::NotAFolder(p)),
                None => Err(LibraryError::NotFound(p)),
            },
        }
    }

    /// The stored child list of a container, including ids not (yet) present.
    fn raw_children_mut(&mut self, parent: Option<Uuid>) -> &mut Vec<Uuid> {
        match parent {
            None => &mut self.manifest.root_children,
            Some(p) => match self.entries.get_mut(&p) {
                Some(Entry::Folder(f)) => &mut f.children,
                _ => unreachable!("container checked before use"),
            },
        }
    }

    fn save_container(&mut self, parent: Option<Uuid>) -> Result<(), LibraryError> {
        match parent {
            None => write_json_atomic(&self.root.join("library.json"), &self.manifest),
            Some(p) => {
                if let Some(Entry::Folder(f)) = self.entries.get_mut(&p) {
                    f.updated_at = Utc::now();
                }
                let entry = self.entries[&p].clone();
                self.write_entry(&entry)
            }
        }
    }

    fn entry_path(&self, id: Uuid) -> PathBuf {
        self.root.join("entries").join(format!("{id}.json"))
    }

    fn write_entry(&self, entry: &Entry) -> Result<(), LibraryError> {
        write_json_atomic(&self.entry_path(entry.id()), entry)
    }
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn added_at(e: &Entry) -> chrono::DateTime<Utc> {
    match e {
        Entry::Link(l) => l.added_at,
        Entry::Folder(f) => f.added_at,
    }
}

/// Write pretty JSON to `<path>.tmp`, then rename it over `path`.
pub(crate) fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), LibraryError> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const A: &str = "magnet:?xt=urn:btih:c12fe1c06bba254a9dc9f519b335aa7c1367a88a&dn=Ubuntu+24.04";
    const A_B32: &str = "magnet:?xt=urn:btih:YEX6DQDLXISUVHOJ6UM3GNNKPQJWPKEK&tr=udp%3A%2F%2Fother";
    const B: &str = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567";

    fn open(dir: &Path) -> Library {
        Library::open(dir).unwrap().0
    }

    fn tmp_files(dir: &Path) -> usize {
        fs::read_dir(dir.join("entries"))
            .unwrap()
            .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with(".tmp"))
            .count()
    }

    #[test]
    fn open_creates_layout() {
        let d = tempfile::tempdir().unwrap();
        open(d.path());
        let m: Manifest = serde_json::from_str(&fs::read_to_string(d.path().join("library.json")).unwrap()).unwrap();
        assert_eq!(m.format_version, 1);
        assert!(m.root_children.is_empty());
        for sub in ["entries", "collections", "icons"] {
            assert!(d.path().join(sub).is_dir(), "{sub}");
        }
    }

    #[test]
    fn open_missing_dir_is_unavailable() {
        let d = tempfile::tempdir().unwrap();
        let missing = d.path().join("nope");
        assert!(matches!(Library::open(&missing), Err(LibraryError::Unavailable(_))));
    }

    #[test]
    fn add_and_reopen_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let mut lib = open(d.path());
        lib.add_links_from_text(None, &format!("{A}\n{B}")).unwrap();
        let f = lib.create_folder(None, "Games").unwrap();
        let before = lib.snapshot();
        assert_eq!(before.root_children.len(), 3);
        let after = open(d.path()).snapshot();
        assert_eq!(after.root_children, before.root_children);
        let mut a = before.entries.clone();
        let mut b = after.entries.clone();
        a.sort_by_key(|e| e.id());
        b.sort_by_key(|e| e.id());
        assert_eq!(a, b);
        let link_id = before.root_children[0];
        let raw = fs::read_to_string(d.path().join("entries").join(format!("{link_id}.json"))).unwrap();
        assert!(raw.contains("\"kind\": \"link\""));
        assert!(d.path().join("entries").join(format!("{}.json", f.id)).exists());
    }

    #[test]
    fn title_defaults_to_dn_then_hash() {
        let d = tempfile::tempdir().unwrap();
        let mut lib = open(d.path());
        let r = lib.add_links_from_text(None, &format!("{A}\n{B}")).unwrap();
        assert_eq!(r.added[0].title, "Ubuntu 24.04");
        assert_eq!(r.added[1].title, "0123456789ab");
    }

    #[test]
    fn paste_classifies_lines() {
        let d = tempfile::tempdir().unwrap();
        let mut lib = open(d.path());
        let existing = lib.add_links_from_text(None, B).unwrap().added[0].id;
        let text = format!("{A}\n\n  hello  \n{A_B32}\n{B}\n");
        let r = lib.add_links_from_text(None, &text).unwrap();
        assert_eq!(r.added.len(), 1);
        let new_id = r.added[0].id;
        assert_eq!(r.duplicates.len(), 2);
        assert_eq!(r.duplicates[0].existing_id, new_id);
        assert_eq!(r.duplicates[1].existing_id, existing);
        assert_eq!(r.invalid.len(), 1);
        assert_eq!(r.invalid[0].line, "hello");
        assert_eq!(lib.snapshot().root_children.len(), 2);
    }

    #[test]
    fn add_into_folder() {
        let d = tempfile::tempdir().unwrap();
        let mut lib = open(d.path());
        let f = lib.create_folder(None, "F").unwrap();
        let r = lib.add_links_from_text(Some(f.id), A).unwrap();
        let snap = lib.snapshot();
        assert_eq!(snap.root_children, vec![f.id]);
        let folder = snap.entries.iter().find(|e| e.id() == f.id).unwrap();
        match folder {
            Entry::Folder(f) => assert_eq!(f.children, vec![r.added[0].id]),
            _ => panic!("not a folder"),
        }
    }

    #[test]
    fn move_reorders_and_reparents() {
        let d = tempfile::tempdir().unwrap();
        let mut lib = open(d.path());
        let a = lib.add_links_from_text(None, A).unwrap().added[0].id;
        let f = lib.create_folder(None, "F").unwrap().id;
        lib.move_entry(f, None, 0).unwrap();
        assert_eq!(lib.snapshot().root_children, vec![f, a]);

        let sub = lib.create_folder(Some(f), "Sub").unwrap().id;
        lib.move_entry(a, Some(f), 0).unwrap();
        assert_eq!(lib.snapshot().root_children, vec![f]);
        assert!(matches!(lib.move_entry(f, Some(sub), 0), Err(LibraryError::InvalidMove)));
        assert!(matches!(lib.move_entry(f, Some(f), 0), Err(LibraryError::InvalidMove)));
        assert!(matches!(lib.move_entry(sub, Some(a), 0), Err(LibraryError::NotAFolder(_))));

        let reopened = open(d.path()).snapshot();
        let folder = reopened.entries.iter().find(|e| e.id() == f).unwrap();
        match folder {
            Entry::Folder(fd) => assert_eq!(fd.children, vec![a, sub]),
            _ => panic!(),
        }
    }

    #[test]
    fn delete_folder_is_recursive() {
        let d = tempfile::tempdir().unwrap();
        let mut lib = open(d.path());
        let f = lib.create_folder(None, "F").unwrap().id;
        let a = lib.add_links_from_text(Some(f), A).unwrap().added[0].id;
        let sub = lib.create_folder(Some(f), "Sub").unwrap().id;
        let mut deleted = lib.delete_entry(f).unwrap();
        deleted.sort();
        let mut expected = vec![f, a, sub];
        expected.sort();
        assert_eq!(deleted, expected);
        for id in expected {
            assert!(!d.path().join("entries").join(format!("{id}.json")).exists());
        }
        assert!(lib.snapshot().root_children.is_empty());
        // The deleted link's hash is free again.
        assert_eq!(lib.add_links_from_text(None, A).unwrap().added.len(), 1);
    }

    #[test]
    fn skips_bad_files() {
        let d = tempfile::tempdir().unwrap();
        let orphan_id;
        {
            let mut lib = open(d.path());
            orphan_id = lib.add_links_from_text(None, A).unwrap().added[0].id;
        }
        // Make the link an orphan and add a dangling root id.
        let ghost = Uuid::new_v4();
        let manifest = Manifest { format_version: 1, root_children: vec![ghost] };
        fs::write(d.path().join("library.json"), serde_json::to_string(&manifest).unwrap()).unwrap();
        fs::write(d.path().join("entries/garbage.json"), "{nope").unwrap();
        fs::write(d.path().join("entries/x.json.tmp"), "{partial").unwrap();

        let (lib, issues) = Library::open(d.path()).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].file, "garbage.json");
        assert_eq!(lib.snapshot().root_children, vec![orphan_id]);
    }

    #[test]
    fn writes_are_atomic() {
        let d = tempfile::tempdir().unwrap();
        let mut lib = open(d.path());
        let f = lib.create_folder(None, "F").unwrap().id;
        lib.add_links_from_text(Some(f), &format!("{A}\n{B}")).unwrap();
        lib.update_entry(f, EntryPatch { title: Some("G".into()), ..Default::default() }).unwrap();
        assert_eq!(tmp_files(d.path()), 0);
        assert!(!d.path().join("library.json.tmp").exists());
    }

    #[test]
    fn update_and_icon_persist() {
        let d = tempfile::tempdir().unwrap();
        let mut lib = open(d.path());
        let a = lib.add_links_from_text(None, A).unwrap().added[0].id;
        lib.update_entry(a, EntryPatch { notes: Some("n".into()), source_url: Some(Some("https://s".into())), ..Default::default() }).unwrap();
        lib.set_icon(a, Some("abc.webp".into())).unwrap();
        let snap = open(d.path()).snapshot();
        match &snap.entries[0] {
            Entry::Link(l) => {
                assert_eq!(l.notes, "n");
                assert_eq!(l.source_url.as_deref(), Some("https://s"));
                assert_eq!(l.icon.as_deref(), Some("abc.webp"));
                assert!(l.updated_at >= l.added_at);
            }
            _ => panic!(),
        }
        assert!(matches!(lib.update_entry(Uuid::new_v4(), EntryPatch::default()), Err(LibraryError::NotFound(_))));
    }

    #[test]
    fn missing_folder_file_is_not_flattened() {
        let d = tempfile::tempdir().unwrap();
        let (f, l) = {
            let mut lib = open(d.path());
            let f = lib.create_folder(None, "F").unwrap().id;
            let l = lib.add_links_from_text(Some(f), A).unwrap().added[0].id;
            (f, l)
        };
        let fpath = d.path().join("entries").join(format!("{f}.json"));
        let saved = fs::read(&fpath).unwrap();
        fs::remove_file(&fpath).unwrap();

        // Folder file not synced yet: its child shows at the root meanwhile.
        let b = {
            let mut lib = open(d.path());
            let snap = lib.snapshot();
            assert_eq!(snap.root_children, vec![l]);
            lib.add_links_from_text(None, B).unwrap().added[0].id
        };

        // Folder file arrives: structure is intact.
        fs::write(&fpath, saved).unwrap();
        let snap = open(d.path()).snapshot();
        assert_eq!(snap.root_children, vec![f, b]);
        match snap.entries.iter().find(|e| e.id() == f).unwrap() {
            Entry::Folder(fd) => assert_eq!(fd.children, vec![l]),
            _ => panic!(),
        }
    }

    #[test]
    fn canonical_file_beats_conflict_copy() {
        let d = tempfile::tempdir().unwrap();
        let id = {
            let mut lib = open(d.path());
            lib.add_links_from_text(None, A).unwrap().added[0].id
        };
        let canonical = d.path().join("entries").join(format!("{id}.json"));
        let stale = fs::read_to_string(&canonical).unwrap().replace("Ubuntu 24.04", "Stale");
        for name in [format!("{id} (Dropbox conflicted copy).json"), format!("{id}(1).json"), format!("{id}-PC.json")] {
            fs::write(d.path().join("entries").join(name), &stale).unwrap();
        }
        let (mut lib, issues) = Library::open(d.path()).unwrap();
        match &lib.snapshot().entries[0] {
            Entry::Link(l) => assert_eq!(l.title, "Ubuntu 24.04"),
            _ => panic!(),
        }
        assert_eq!(issues.len(), 3, "{issues:?}");
        lib.delete_entry(id).unwrap();
        assert_eq!(fs::read_dir(d.path().join("entries")).unwrap().count(), 0);
    }

    #[cfg(windows)]
    #[test]
    fn locked_file_delete_keeps_state_consistent() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = tempfile::tempdir().unwrap();
        let mut lib = open(d.path());
        let f = lib.create_folder(None, "F").unwrap().id;
        let a = lib.add_links_from_text(Some(f), A).unwrap().added[0].id;
        lib.add_links_from_text(Some(f), B).unwrap();
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(d.path().join("entries").join(format!("{a}.json")))
            .unwrap();

        assert!(matches!(lib.delete_entry(f), Err(LibraryError::PartialDelete(1))));
        let snap = lib.snapshot();
        assert_eq!(snap.root_children, vec![a]);
        assert_eq!(snap.entries.len(), 1);

        drop(lock);
        let reopened = open(d.path()).snapshot();
        assert_eq!(reopened.root_children, vec![a]);
        assert_eq!(reopened.entries.len(), 1);
    }
}

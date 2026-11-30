//! Keeps track of the notes folder while it lives in iCloud Drive, where another Mac also
//! writes. Finds changes made elsewhere, and makes sure none of them costs a version of a page:
//!
//! - `shadow/`    this Mac's last known copy of every page file
//! - `backups/`   what a page was before a change from elsewhere replaced or removed it
//! - `conflicts/` a version that lost against another one; the user decides
//! - `outbox/`    saves made while the iCloud folder was away, written back when it returns
//!
//! All four live under the app data folder (`sync/`), never in the notes folder. Plain files;
//! no SQL, no `tauri`. The stores report their own writes through the functions at the bottom.

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

const KEEP_BACKUPS: usize = 10;
const BACKUP_MAX_AGE_MS: u64 = 30 * 24 * 60 * 60 * 1000;

type Stamp = (u64, SystemTime);
/// (workspace id, page id)
type PageKey = (String, String);

/// What a scan found that this Mac did not do itself.
#[derive(Debug, Default, PartialEq)]
pub struct Outside {
    /// Pages added, changed or removed.
    pub pages: Vec<String>,
    /// A workspace or tag file changed, or a conflict copy was collected.
    pub other: bool,
}

impl Outside {
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty() && !self.other
    }
}

/// A stored version of a page: a conflict copy or a backup.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub workspace_id: String,
    pub page_id: String,
    /// When it was stored (unix ms). With the two ids it names the version.
    pub at: u64,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Conflict,
    Backup,
}

impl Kind {
    fn dir(self) -> &'static str {
        match self {
            Kind::Conflict => "conflicts",
            Kind::Backup => "backups",
        }
    }
}

pub struct Tracker {
    notes: PathBuf,
    sync: PathBuf,
    stamps: HashMap<PathBuf, Stamp>,
    /// Pages changed elsewhere that the editor has not reloaded yet: a content save now would
    /// put an old text over the new one, so the new one is kept as a conflict first.
    unacked: HashSet<PageKey>,
}

fn is_id(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

fn stamp(path: &Path) -> Option<Stamp> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&tmp, path)
}

/// Like `write_atomic`, for the app's own `sync/` folders, which are created on demand.
fn store(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    write_atomic(path, bytes)
}

fn title_of(bytes: &[u8]) -> String {
    serde_json::from_slice::<serde_json::Value>(bytes)
        .ok()
        .and_then(|v| v["title"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The regular files directly in `dir` (empty when it cannot be read).
fn files_in(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .collect()
        })
        .unwrap_or_default()
}

fn dirs_in(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default()
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Tracker {
    /// Starts tracking `notes`, keeping its own files under `sync`. Saves parked earlier are
    /// written back first; then every page is compared with the copy this Mac last knew, so a
    /// change that arrived while the app was closed still leaves a backup.
    pub fn start(notes: &Path, sync: &Path, now_ms: u64) -> Self {
        let mut tracker = Self {
            notes: notes.to_owned(),
            sync: sync.to_owned(),
            stamps: HashMap::new(),
            unacked: HashSet::new(),
        };
        if tracker.reachable() {
            tracker.replay(now_ms);
            tracker.collect_strays(now_ms);
            for path in tracker.tracked() {
                if let Some(seen) = stamp(&path) {
                    let taken = tracker
                        .page_of(&path)
                        .is_none_or(|key| tracker.accept(&key, &path, now_ms));
                    if taken {
                        tracker.stamps.insert(path, seen);
                    }
                }
            }
            // Pages this Mac knew whose file is gone: removed elsewhere while the app was closed.
            for ws in dirs_in(&tracker.sync.join("shadow")) {
                for shadow in files_in(&ws) {
                    let Some(id) = name_of(&shadow).strip_suffix(".json").map(str::to_owned) else {
                        continue;
                    };
                    let key = (name_of(&ws), id);
                    if tracker.is_gone(&tracker.page_path(&key)) {
                        tracker.retire(&key, now_ms);
                    }
                }
            }
            tracker.prune(now_ms);
        }
        tracker
    }

    /// False while the iCloud folder cannot be listed: signed out, Drive off, access taken back.
    pub fn reachable(&self) -> bool {
        fs::read_dir(self.notes.join("workspaces")).is_ok()
    }

    fn page_path(&self, key: &PageKey) -> PathBuf {
        self.notes
            .join("workspaces")
            .join(&key.0)
            .join("pages")
            .join(format!("{}.json", key.1))
    }

    fn side(&self, dir: &str, key: &PageKey) -> PathBuf {
        self.sync
            .join(dir)
            .join(&key.0)
            .join(format!("{}.json", key.1))
    }

    fn versions_dir(&self, kind: Kind, key: &PageKey) -> PathBuf {
        self.sync.join(kind.dir()).join(&key.0).join(&key.1)
    }

    /// `(workspace, page)` when `path` is a page file of the tracked folder.
    fn page_of(&self, path: &Path) -> Option<PageKey> {
        let rel = path.strip_prefix(self.notes.join("workspaces")).ok()?;
        let parts: Vec<_> = rel.iter().map(|p| p.to_string_lossy()).collect();
        let id = parts.get(2)?.strip_suffix(".json")?;
        (parts.len() == 3 && parts[1] == "pages" && is_id(id))
            .then(|| (parts[0].to_string(), id.to_owned()))
    }

    /// Every file whose changes matter: workspace and tag files, and page files.
    fn tracked(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for ws in dirs_in(&self.notes.join("workspaces")) {
            out.extend(
                ["workspace.json", "tags.json"]
                    .map(|n| ws.join(n))
                    .into_iter()
                    .filter(|p| p.is_file()),
            );
            out.extend(
                files_in(&ws.join("pages"))
                    .into_iter()
                    .filter(|p| self.page_of(p).is_some()),
            );
        }
        out
    }

    /// Stores `bytes` as a new version of the page and returns its time stamp.
    fn keep(&self, kind: Kind, key: &PageKey, bytes: &[u8], now_ms: u64) -> io::Result<u64> {
        let dir = self.versions_dir(kind, key);
        let mut at = now_ms;
        while dir.join(format!("{at}.json")).exists() {
            at += 1;
        }
        store(&dir.join(format!("{at}.json")), bytes)?;
        Ok(at)
    }

    /// Takes the page file as it is now as the version this Mac knows. When that replaces a
    /// different one, the old one becomes a backup.
    fn accept(&self, key: &PageKey, path: &Path, now_ms: u64) -> bool {
        let Ok(bytes) = fs::read(path) else {
            return false;
        };
        let shadow = self.side("shadow", key);
        match fs::read(&shadow) {
            Ok(old) if old == bytes => return true,
            // False when the old version could not be kept: it must not be replaced then.
            Ok(old) if self.keep(Kind::Backup, key, &old, now_ms).is_err() => return false,
            _ => {}
        }
        store(&shadow, &bytes).is_ok()
    }

    /// True when the file is really not there: its folder can be listed, and no `.icloud` stub
    /// (older macOS: evicted, not deleted) stands in its place.
    fn is_gone(&self, path: &Path) -> bool {
        !path.exists()
            && path.parent().is_some_and(|dir| fs::read_dir(dir).is_ok())
            && !path
                .with_file_name(format!(".{}.icloud", name_of(path)))
                .exists()
    }

    /// The page was removed elsewhere: its last known copy becomes a backup. False (and the
    /// copy stays) when the backup could not be written.
    fn retire(&self, key: &PageKey, now_ms: u64) -> bool {
        let shadow = self.side("shadow", key);
        match fs::read(&shadow) {
            Ok(old) => {
                self.keep(Kind::Backup, key, &old, now_ms).is_ok()
                    && fs::remove_file(&shadow).is_ok()
            }
            Err(_) => true,
        }
    }

    /// The store wrote `path` itself.
    pub fn own_write(&mut self, path: &Path) {
        if !path.starts_with(&self.notes) {
            return;
        }
        if let Some(seen) = stamp(path) {
            self.stamps.insert(path.to_owned(), seen);
        }
        if let (Some(key), Ok(bytes)) = (self.page_of(path), fs::read(path)) {
            let _ = store(&self.side("shadow", &key), &bytes);
        }
    }

    /// The store deleted `path` itself (a purge). Its backups stay until they age out.
    pub fn own_remove(&mut self, path: &Path) {
        if self.stamps.remove(path).is_some() || path.starts_with(&self.notes) {
            if let Some(key) = self.page_of(path) {
                let _ = fs::remove_file(self.side("shadow", &key));
                let _ = fs::remove_file(self.side("outbox", &key));
            }
        }
    }

    /// Call before a save that replaces a page's whole content. When the file holds a version
    /// from elsewhere that the editor never showed, that version is kept as a conflict.
    pub fn guard_overwrite(&mut self, ws: &str, id: &str, now_ms: u64) -> io::Result<()> {
        let key = (ws.to_owned(), id.to_owned());
        let path = self.page_path(&key);
        let unseen =
            stamp(&path).is_some_and(|now| self.stamps.get(&path).is_some_and(|seen| *seen != now));
        if self.unacked.contains(&key) || unseen {
            if let Ok(theirs) = fs::read(&path) {
                // If their version cannot be kept, the save fails rather than erase it.
                self.keep(Kind::Conflict, &key, &theirs, now_ms)?;
            }
            self.unacked.remove(&key);
        }
        Ok(())
    }

    /// Call before a read that a write follows (a rename, a tag, a move). If the file holds a
    /// change from elsewhere that no scan has seen, it is taken in here the way a scan would,
    /// because after the write the scan can no longer tell.
    pub fn noticed(&mut self, path: &Path, now_ms: u64) {
        let (Some(key), Some(found)) = (self.page_of(path), stamp(path)) else {
            return;
        };
        if self.stamps.get(path) != Some(&found) && self.accept(&key, path, now_ms) {
            self.stamps.insert(path.to_owned(), found);
            self.unacked.insert(key);
        }
    }

    /// Brings back a page that was removed elsewhere, from its newest backup, so a save that
    /// was still pending here has a page to go to. Returns its workspace.
    pub fn revive(&mut self, id: &str, now_ms: u64) -> Option<String> {
        let found = self
            .versions(Kind::Backup)
            .into_iter()
            .find(|v| v.page_id == id)?;
        let key = (found.workspace_id.clone(), id.to_owned());
        if self.page_path(&key).exists() {
            return None;
        }
        self.restore(Kind::Backup, &found.workspace_id, id, found.at, now_ms)
            .ok()?;
        Some(found.workspace_id)
    }

    /// Whether a parked save of this page still waits to be written back. Later saves must
    /// queue behind it, or the replay would put the older text over them.
    pub fn waiting(&self, path: &Path) -> bool {
        self.page_of(path)
            .is_some_and(|key| self.side("outbox", &key).exists())
    }

    /// The editor now shows the current file of this page.
    pub fn ack(&mut self, id: &str) {
        self.unacked.retain(|key| key.1 != id);
    }

    /// Moves iCloud's own conflict copies (`<id> 2.json`) and the copies a merge-move left
    /// (`<id>.json.from-this-mac`) out of `pages/` into the conflict store.
    fn collect_strays(&self, now_ms: u64) -> bool {
        let mut found = false;
        for ws in dirs_in(&self.notes.join("workspaces")) {
            for path in files_in(&ws.join("pages")) {
                let name = name_of(&path);
                let id = name.strip_suffix(".json.from-this-mac").or_else(|| {
                    let (id, n) = name.strip_suffix(".json")?.split_once(' ')?;
                    n.chars().all(|c| c.is_ascii_digit()).then_some(id)
                });
                let Some(id) = id.filter(|id| is_id(id)) else {
                    continue;
                };
                let key = (name_of(&ws), id.to_owned());
                // A copy that does not parse is still arriving: next round.
                let whole = |b: &Vec<u8>| serde_json::from_slice::<serde_json::Value>(b).is_ok();
                let Some(bytes) = fs::read(&path).ok().filter(whole) else {
                    continue;
                };
                let kept = self.keep(Kind::Conflict, &key, &bytes, now_ms);
                // Removed from the notes folder only once it is safely in the conflict store.
                if kept.is_ok() {
                    let _ = fs::remove_file(&path);
                    found = true;
                }
            }
        }
        found
    }

    /// Writes parked saves back. A page that changed elsewhere meanwhile keeps both versions:
    /// ours becomes the page, theirs a conflict.
    fn replay(&mut self, now_ms: u64) {
        for ws in dirs_in(&self.sync.join("outbox")) {
            for parked in files_in(&ws) {
                let Some(id) = name_of(&parked).strip_suffix(".json").map(str::to_owned) else {
                    continue;
                };
                let key = (name_of(&ws), id);
                let (target, Ok(ours)) = (self.page_path(&key), fs::read(&parked)) else {
                    continue;
                };
                if let Ok(theirs) = fs::read(&target) {
                    let known = fs::read(self.side("shadow", &key)).ok();
                    let differs = known.as_deref() != Some(&theirs) && theirs != ours;
                    if differs && self.keep(Kind::Conflict, &key, &theirs, now_ms).is_err() {
                        continue;
                    }
                }
                if write_atomic(&target, &ours).is_ok() {
                    let _ = fs::remove_file(&parked);
                    self.own_write(&target);
                }
            }
        }
    }

    /// Looks for changes this Mac did not make. Nothing is reported while the folder is away
    /// (a missing folder must not read as "every page was deleted").
    pub fn scan(&mut self, now: SystemTime, now_ms: u64) -> Outside {
        let mut outside = Outside::default();
        if !self.reachable() {
            return outside;
        }
        self.replay(now_ms);
        outside.other = self.collect_strays(now_ms);
        let on_disk = self.tracked();
        for path in &on_disk {
            let Some(found) = stamp(path) else { continue };
            if self.stamps.get(path) == Some(&found) {
                continue;
            }
            // Still being written (by iCloud, or half-synced): look again next round.
            let settling = now
                .duration_since(found.1)
                .is_ok_and(|age| age < Duration::from_secs(1));
            let broken = fs::read(path)
                .map(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).is_err())
                .unwrap_or(true);
            if settling || broken {
                continue;
            }
            match self.page_of(path) {
                Some(key) => {
                    if !self.accept(&key, path, now_ms) {
                        continue;
                    }
                    outside.pages.push(key.1.clone());
                    self.unacked.insert(key);
                }
                None => outside.other = true,
            }
            self.stamps.insert(path.clone(), found);
        }
        let on_disk: HashSet<&PathBuf> = on_disk.iter().collect();
        let gone: Vec<PathBuf> = self
            .stamps
            .keys()
            .filter(|p| !on_disk.contains(p) && self.is_gone(p))
            .cloned()
            .collect();
        for path in gone {
            match self.page_of(&path) {
                Some(key) => {
                    if !self.retire(&key, now_ms) {
                        continue;
                    }
                    outside.pages.push(key.1);
                }
                None => outside.other = true,
            }
            self.stamps.remove(&path);
        }
        if !outside.is_empty() {
            self.prune(now_ms);
        }
        outside
    }

    /// Backups: the newest ten of a page, none older than thirty days.
    fn prune(&self, now_ms: u64) {
        for ws in dirs_in(&self.sync.join("backups")) {
            for page in dirs_in(&ws) {
                let mut ats: Vec<u64> = files_in(&page)
                    .iter()
                    .filter_map(|p| name_of(p).strip_suffix(".json")?.parse().ok())
                    .collect();
                ats.sort_unstable_by(|a, b| b.cmp(a));
                for (i, at) in ats.iter().enumerate() {
                    if i >= KEEP_BACKUPS || now_ms.saturating_sub(*at) > BACKUP_MAX_AGE_MS {
                        let _ = fs::remove_file(page.join(format!("{at}.json")));
                    }
                }
            }
        }
    }

    /// Stored versions, newest first.
    pub fn versions(&self, kind: Kind) -> Vec<Version> {
        let mut out = Vec::new();
        for ws in dirs_in(&self.sync.join(kind.dir())) {
            for page in dirs_in(&ws) {
                for file in files_in(&page) {
                    let Some(at) = name_of(&file)
                        .strip_suffix(".json")
                        .and_then(|s| s.parse().ok())
                    else {
                        continue;
                    };
                    out.push(Version {
                        workspace_id: name_of(&ws),
                        page_id: name_of(&page),
                        at,
                        title: fs::read(&file).map(|b| title_of(&b)).unwrap_or_default(),
                    });
                }
            }
        }
        out.sort_by(|a, b| b.at.cmp(&a.at));
        out
    }

    /// Makes a stored version the page again. The page as it is now becomes a backup first.
    /// A conflict copy is removed once it has been put back; a backup stays.
    pub fn restore(
        &mut self,
        kind: Kind,
        ws: &str,
        id: &str,
        at: u64,
        now_ms: u64,
    ) -> io::Result<()> {
        let key = (ws.to_owned(), id.to_owned());
        let file = self.versions_dir(kind, &key).join(format!("{at}.json"));
        let bytes = fs::read(&file)?;
        let target = self.page_path(&key);
        if let Ok(current) = fs::read(&target) {
            if current != bytes {
                self.keep(Kind::Backup, &key, &current, now_ms)?;
            }
        }
        write_atomic(&target, &bytes)?;
        // The user chose this version; a save still parked for the page would undo the choice.
        let _ = fs::remove_file(self.side("outbox", &key));
        self.own_write(&target);
        // An open editor still shows the replaced text.
        self.unacked.insert(key);
        if kind == Kind::Conflict {
            fs::remove_file(&file)?;
        }
        Ok(())
    }

    /// The user chose the page as it is. The other version leaves the conflicts but is kept
    /// with the backups, so a wrong click can be undone until it ages out.
    pub fn discard_conflict(&self, ws: &str, id: &str, at: u64, now_ms: u64) -> io::Result<()> {
        let key = (ws.to_owned(), id.to_owned());
        let file = self
            .versions_dir(Kind::Conflict, &key)
            .join(format!("{at}.json"));
        self.keep(Kind::Backup, &key, &fs::read(&file)?, now_ms)?;
        fs::remove_file(file)
    }

    fn parked_count(&self) -> usize {
        dirs_in(&self.sync.join("outbox"))
            .iter()
            .map(|ws| files_in(ws).len())
            .sum()
    }

    /// How many things need the user: conflicts, parked saves, and the folder being away.
    pub fn problems(&self) -> u32 {
        (self.versions(Kind::Conflict).len() + self.parked_count() + usize::from(!self.reachable()))
            as u32
    }

    /// Keeps a page save that could not reach the folder. False when `path` is not a page of
    /// the tracked folder, or the folder is in fact reachable (then the error is a real one).
    fn park(&self, path: &Path, bytes: &[u8]) -> bool {
        match self.page_of(path) {
            Some(key) if !self.reachable() || self.side("outbox", &key).exists() => {
                store(&self.side("outbox", &key), bytes).is_ok()
            }
            _ => false,
        }
    }

    /// The page's bytes while the folder is away: a parked save, else the last known copy.
    fn offline(&self, path: &Path) -> Option<Vec<u8>> {
        let key = self.page_of(path)?;
        if let Ok(bytes) = fs::read(self.side("outbox", &key)) {
            return Some(bytes);
        }
        (!self.reachable())
            .then(|| fs::read(self.side("shadow", &key)).ok())
            .flatten()
    }
}

/// The tracker of the running app. None while the notes are on this Mac only.
static ACTIVE: Mutex<Option<Tracker>> = Mutex::new(None);

pub fn activate(tracker: Tracker) {
    *ACTIVE.lock().unwrap() = Some(tracker);
}

/// The notes left iCloud: nothing is tracked any more. What it kept under `sync` stays.
pub fn deactivate() {
    *ACTIVE.lock().unwrap() = None;
}

/// Runs `f` on the active tracker, if any.
pub fn with<R>(f: impl FnOnce(&mut Tracker) -> R) -> Option<R> {
    ACTIVE.lock().unwrap().as_mut().map(f)
}

pub fn own_write(path: &Path) {
    with(|t| t.own_write(path));
}

pub fn own_remove(path: &Path) {
    with(|t| t.own_remove(path));
}

/// See `Tracker::waiting`.
pub fn waiting(path: &Path) -> bool {
    with(|t| t.waiting(path)).unwrap_or(false)
}

/// An error while `path` is in the tracked folder and that folder is away. For everything that
/// would create folders: a plain folder at the iCloud path would read as "it is back, and empty".
pub fn refuse_if_away(path: &Path) -> io::Result<()> {
    match with(|t| path.starts_with(&t.notes) && !t.reachable()) {
        Some(true) => Err(io::Error::new(
            io::ErrorKind::NotConnected,
            "the iCloud folder is away",
        )),
        _ => Ok(()),
    }
}

/// See `Tracker::park`.
pub fn park(path: &Path, bytes: &[u8]) -> bool {
    with(|t| t.park(path, bytes)).unwrap_or(false)
}

/// See `Tracker::offline`.
pub fn offline(path: &Path) -> Option<Vec<u8>> {
    with(|t| t.offline(path)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WS: &str = "w1";
    const P1: &str = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";
    const P2: &str = "11111111-2222-4333-8444-555555555555";
    const LATER: Duration = Duration::from_secs(60);

    struct Fixture {
        _dir: tempfile::TempDir,
        notes: PathBuf,
        sync: PathBuf,
    }

    fn page(title: &str) -> String {
        format!("{{\"title\":\"{title}\"}}")
    }

    impl Fixture {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let (notes, sync) = (dir.path().join("notes"), dir.path().join("data/sync"));
            fs::create_dir_all(notes.join("workspaces").join(WS).join("pages")).unwrap();
            let f = Self {
                _dir: dir,
                notes,
                sync,
            };
            fs::write(
                f.notes.join("workspaces").join(WS).join("workspace.json"),
                "{}",
            )
            .unwrap();
            f.put(P1, &page("one"));
            f
        }

        fn path(&self, id: &str) -> PathBuf {
            self.notes
                .join("workspaces")
                .join(WS)
                .join("pages")
                .join(format!("{id}.json"))
        }

        /// Another Mac (iCloud) writes a page file.
        fn put(&self, id: &str, body: &str) {
            fs::write(self.path(id), body).unwrap();
        }

        fn start(&self) -> Tracker {
            Tracker::start(&self.notes, &self.sync, 1_000)
        }

        fn titles(&self, tracker: &Tracker, kind: Kind) -> Vec<String> {
            tracker
                .versions(kind)
                .into_iter()
                .map(|v| v.title)
                .collect()
        }

        fn away(&self) -> PathBuf {
            let aside = self.notes.with_file_name("notes-away");
            fs::rename(&self.notes, &aside).unwrap();
            aside
        }
    }

    fn scan(tracker: &mut Tracker) -> Outside {
        tracker.scan(SystemTime::now() + LATER, 2_000)
    }

    #[test]
    fn scan_reports_added_modified_and_removed_pages() {
        let f = Fixture::new();
        let mut t = f.start();
        assert!(scan(&mut t).is_empty());

        f.put(P2, &page("two"));
        assert_eq!(scan(&mut t).pages, vec![P2]);
        f.put(P1, &page("one, edited elsewhere"));
        assert_eq!(scan(&mut t).pages, vec![P1]);
        fs::remove_file(f.path(P2)).unwrap();
        assert_eq!(scan(&mut t).pages, vec![P2]);
        assert!(scan(&mut t).is_empty());

        fs::write(f.notes.join("workspaces").join(WS).join("tags.json"), "{}").unwrap();
        assert_eq!(
            scan(&mut t),
            Outside {
                pages: vec![],
                other: true
            }
        );
    }

    #[test]
    fn own_writes_are_not_reported() {
        let f = Fixture::new();
        let mut t = f.start();
        f.put(P1, &page("typed here"));
        t.own_write(&f.path(P1));
        f.put(P2, &page("made here"));
        t.own_write(&f.path(P2));
        fs::remove_file(f.path(P2)).unwrap();
        t.own_remove(&f.path(P2));

        assert!(scan(&mut t).is_empty());
        assert!(t.versions(Kind::Backup).is_empty());
    }

    #[test]
    fn a_file_still_being_written_is_skipped_this_round() {
        let f = Fixture::new();
        let mut t = f.start();
        f.put(P1, &page("arriving"));

        assert!(t.scan(SystemTime::now(), 2_000).is_empty());
        assert_eq!(scan(&mut t).pages, vec![P1]);
    }

    #[test]
    fn an_unparseable_page_is_left_for_a_later_round() {
        let f = Fixture::new();
        let mut t = f.start();
        f.put(P1, "{\"title\":\"half");

        assert!(scan(&mut t).is_empty());
        // The copy this Mac knew is untouched, and nothing was backed up over garbage.
        assert_eq!(
            fs::read_to_string(t.side("shadow", &(WS.into(), P1.into()))).unwrap(),
            page("one")
        );
        f.put(P1, &page("whole"));
        assert_eq!(scan(&mut t).pages, vec![P1]);
    }

    #[test]
    fn placeholders_and_temp_files_are_ignored() {
        let f = Fixture::new();
        let mut t = f.start();
        let pages = f.path(P1).parent().unwrap().to_owned();
        fs::write(pages.join(format!("{P2}.json.tmp")), "{").unwrap();
        fs::write(pages.join(format!(".{P2}.json.icloud")), "").unwrap();
        assert!(scan(&mut t).is_empty());

        // An evicted page (stub in place of the file) is not a deleted page.
        fs::rename(f.path(P1), pages.join(format!(".{P1}.json.icloud"))).unwrap();
        assert!(scan(&mut t).is_empty());
        assert!(t.versions(Kind::Backup).is_empty());
    }

    #[test]
    fn nothing_is_reported_while_the_folder_is_away() {
        let f = Fixture::new();
        let mut t = f.start();
        let aside = f.away();

        assert!(scan(&mut t).is_empty());
        assert_eq!(t.problems(), 1);
        fs::rename(aside, &f.notes).unwrap();
        assert!(scan(&mut t).is_empty());
        assert_eq!(t.problems(), 0);
    }

    #[test]
    fn an_outside_overwrite_leaves_the_previous_version_as_a_backup() {
        let f = Fixture::new();
        let mut t = f.start();
        f.put(P1, &page("theirs"));
        scan(&mut t);

        assert_eq!(f.titles(&t, Kind::Backup), vec!["one"]);
        // Putting it back keeps what it replaces, and the backup itself.
        let at = t.versions(Kind::Backup)[0].at;
        t.restore(Kind::Backup, WS, P1, at, 3_000).unwrap();
        assert_eq!(fs::read_to_string(f.path(P1)).unwrap(), page("one"));
        assert_eq!(f.titles(&t, Kind::Backup), vec!["theirs", "one"]);
        assert!(scan(&mut t).is_empty());
    }

    #[test]
    fn an_outside_delete_leaves_a_backup_and_restoring_brings_the_page_back() {
        let f = Fixture::new();
        let mut t = f.start();
        fs::remove_file(f.path(P1)).unwrap();
        scan(&mut t);

        let at = t.versions(Kind::Backup)[0].at;
        t.restore(Kind::Backup, WS, P1, at, 3_000).unwrap();
        assert_eq!(fs::read_to_string(f.path(P1)).unwrap(), page("one"));
    }

    #[test]
    fn a_change_made_while_the_app_was_closed_leaves_a_backup() {
        let f = Fixture::new();
        drop(f.start());
        f.put(P1, &page("changed overnight"));

        let t = f.start();
        assert_eq!(f.titles(&t, Kind::Backup), vec!["one"]);
    }

    #[test]
    fn pruning_keeps_ten_and_drops_old_ones() {
        let f = Fixture::new();
        let t = f.start();
        let key = (WS.to_owned(), P1.to_owned());
        let now = BACKUP_MAX_AGE_MS * 2;
        t.keep(Kind::Backup, &key, b"{}", 5).unwrap();
        for i in 0..12 {
            t.keep(Kind::Backup, &key, b"{}", now - i * 10).unwrap();
        }

        t.prune(now);

        let ats: Vec<u64> = t.versions(Kind::Backup).iter().map(|v| v.at).collect();
        assert_eq!(ats.len(), 10);
        assert_eq!((ats[0], ats[9]), (now, now - 90));
    }

    #[test]
    fn an_outside_change_under_an_editor_that_did_not_reload_becomes_a_conflict() {
        let f = Fixture::new();
        let mut t = f.start();
        f.put(P1, &page("theirs"));
        scan(&mut t);

        // The editor still holds the old text and saves it.
        t.guard_overwrite(WS, P1, 3_000).unwrap();
        f.put(P1, &page("mine"));
        t.own_write(&f.path(P1));

        assert_eq!(f.titles(&t, Kind::Conflict), vec!["theirs"]);
        assert_eq!(t.problems(), 1);
        // The next save is an ordinary one.
        t.guard_overwrite(WS, P1, 4_000).unwrap();
        assert_eq!(t.versions(Kind::Conflict).len(), 1);
    }

    #[test]
    fn a_save_over_a_change_no_scan_has_seen_yet_becomes_a_conflict() {
        let f = Fixture::new();
        let mut t = f.start();
        f.put(P1, &page("theirs, just arrived, a little longer"));

        t.guard_overwrite(WS, P1, 3_000).unwrap();

        assert_eq!(
            f.titles(&t, Kind::Conflict),
            vec!["theirs, just arrived, a little longer"]
        );
    }

    #[test]
    fn a_reloaded_editor_saves_without_a_conflict() {
        let f = Fixture::new();
        let mut t = f.start();
        f.put(P1, &page("theirs"));
        scan(&mut t);
        t.ack(P1);

        t.guard_overwrite(WS, P1, 3_000).unwrap();

        assert!(t.versions(Kind::Conflict).is_empty());
    }

    #[test]
    fn icloud_conflict_copies_are_collected_and_not_left_as_pages() {
        let f = Fixture::new();
        let mut t = f.start();
        let pages = f.path(P1).parent().unwrap().to_owned();
        fs::write(pages.join(format!("{P1} 2.json")), page("icloud copy")).unwrap();
        fs::write(
            pages.join(format!("{P1}.json.from-this-mac")),
            page("from the move"),
        )
        .unwrap();
        fs::write(pages.join("notes about pages.json"), "{}").unwrap();

        assert_eq!(
            scan(&mut t),
            Outside {
                pages: vec![],
                other: true
            }
        );

        let mut titles = f.titles(&t, Kind::Conflict);
        titles.sort();
        assert_eq!(titles, vec!["from the move", "icloud copy"]);
        assert!(!pages.join(format!("{P1} 2.json")).exists());
        // Not ours to judge: left where it is.
        assert!(pages.join("notes about pages.json").exists());
    }

    #[test]
    fn resolving_with_the_other_version_replaces_the_page_and_keeps_a_backup() {
        let f = Fixture::new();
        let mut t = f.start();
        let key = (WS.to_owned(), P1.to_owned());
        let at = t
            .keep(Kind::Conflict, &key, page("theirs").as_bytes(), 1_500)
            .unwrap();

        t.restore(Kind::Conflict, WS, P1, at, 3_000).unwrap();

        assert_eq!(fs::read_to_string(f.path(P1)).unwrap(), page("theirs"));
        assert_eq!(f.titles(&t, Kind::Backup), vec!["one"]);
        assert!(t.versions(Kind::Conflict).is_empty());
    }

    #[test]
    fn resolving_with_this_version_moves_the_copy_to_the_backups() {
        let f = Fixture::new();
        let t = f.start();
        let key = (WS.to_owned(), P1.to_owned());
        let at = t
            .keep(Kind::Conflict, &key, page("theirs").as_bytes(), 1_500)
            .unwrap();

        t.discard_conflict(WS, P1, at, 3_000).unwrap();

        assert_eq!(fs::read_to_string(f.path(P1)).unwrap(), page("one"));
        assert!(t.versions(Kind::Conflict).is_empty());
        // Not gone for good: it can still be restored from the earlier versions.
        assert_eq!(f.titles(&t, Kind::Backup), vec!["theirs"]);
    }

    #[test]
    fn a_failed_resolve_keeps_the_conflict() {
        let f = Fixture::new();
        let mut t = f.start();
        let key = (WS.to_owned(), P1.to_owned());
        let at = t
            .keep(Kind::Conflict, &key, page("theirs").as_bytes(), 1_500)
            .unwrap();
        let aside = f.away();

        assert!(t.restore(Kind::Conflict, WS, P1, at, 3_000).is_err());

        assert_eq!(f.titles(&t, Kind::Conflict), vec!["theirs"]);
        fs::rename(aside, &f.notes).unwrap();
    }

    #[test]
    fn a_save_while_the_folder_is_away_is_parked_read_back_and_replayed() {
        let f = Fixture::new();
        let mut t = f.start();
        let aside = f.away();

        // Without a parked save, the last known copy is what there is to read.
        assert_eq!(t.offline(&f.path(P1)).unwrap(), page("one").into_bytes());
        assert!(t.park(&f.path(P1), page("typed offline").as_bytes()));
        assert_eq!(
            t.offline(&f.path(P1)).unwrap(),
            page("typed offline").into_bytes()
        );
        assert_eq!(t.problems(), 2);

        fs::rename(aside, &f.notes).unwrap();
        assert!(scan(&mut t).is_empty());
        assert_eq!(
            fs::read_to_string(f.path(P1)).unwrap(),
            page("typed offline")
        );
        assert_eq!(t.problems(), 0);
        assert!(t.versions(Kind::Conflict).is_empty());
    }

    #[test]
    fn a_parked_save_against_a_changed_file_becomes_a_conflict() {
        let f = Fixture::new();
        let t = f.start();
        let aside = f.away();
        assert!(t.park(&f.path(P1), page("mine, offline").as_bytes()));
        fs::rename(aside, &f.notes).unwrap();
        f.put(P1, &page("theirs, meanwhile"));

        // Also across a restart: what this Mac last knew is on disk, not in memory.
        let t2 = f.start();
        drop(t);

        assert_eq!(
            fs::read_to_string(f.path(P1)).unwrap(),
            page("mine, offline")
        );
        assert_eq!(f.titles(&t2, Kind::Conflict), vec!["theirs, meanwhile"]);
    }

    #[test]
    fn a_failed_write_to_a_reachable_folder_is_not_parked() {
        let f = Fixture::new();
        let t = f.start();

        assert!(!t.park(&f.path(P1), b"{}"));
        assert!(!t.park(Path::new("/somewhere/else.json"), b"{}"));
        assert_eq!(t.offline(&f.path(P1)), None);
    }

    #[test]
    fn a_save_after_the_folder_returned_goes_behind_the_parked_one() {
        let f = Fixture::new();
        let mut t = f.start();
        let aside = f.away();
        assert!(t.park(&f.path(P1), page("typed offline").as_bytes()));
        fs::rename(aside, &f.notes).unwrap();

        // No scan has replayed the parked save yet; a direct write would be undone by it.
        assert!(t.waiting(&f.path(P1)));
        assert!(t.park(&f.path(P1), page("typed just after").as_bytes()));
        scan(&mut t);

        assert_eq!(
            fs::read_to_string(f.path(P1)).unwrap(),
            page("typed just after")
        );
        assert!(!t.waiting(&f.path(P1)));
    }

    #[test]
    fn reading_a_change_no_scan_has_seen_backs_it_up_and_marks_it() {
        let f = Fixture::new();
        let mut t = f.start();
        f.put(P1, &page("theirs, a little longer"));

        // A rename reads the file, then writes it back: the scan would never notice.
        t.noticed(&f.path(P1), 2_000);
        t.own_write(&f.path(P1));

        assert_eq!(f.titles(&t, Kind::Backup), vec!["one"]);
        assert!(scan(&mut t).is_empty());
        t.guard_overwrite(WS, P1, 3_000).unwrap();
        assert_eq!(
            f.titles(&t, Kind::Conflict),
            vec!["theirs, a little longer"]
        );
    }

    #[test]
    fn a_version_that_cannot_be_kept_is_not_replaced() {
        let f = Fixture::new();
        let mut t = f.start();
        // The backups folder cannot be created: a file is in its place.
        fs::write(f.sync.join("backups"), "").unwrap();
        f.put(P1, &page("theirs"));

        assert!(scan(&mut t).is_empty());
        assert_eq!(
            fs::read_to_string(t.side("shadow", &(WS.into(), P1.into()))).unwrap(),
            page("one")
        );
        // Once it can be kept, the change is picked up.
        fs::remove_file(f.sync.join("backups")).unwrap();
        assert_eq!(scan(&mut t).pages, vec![P1]);
        assert_eq!(f.titles(&t, Kind::Backup), vec!["one"]);
    }

    #[test]
    fn a_page_removed_while_the_app_was_closed_leaves_a_backup() {
        let f = Fixture::new();
        drop(f.start());
        fs::remove_file(f.path(P1)).unwrap();

        let t = f.start();
        assert_eq!(f.titles(&t, Kind::Backup), vec!["one"]);
    }

    #[test]
    fn a_workspace_whose_pages_cannot_be_listed_is_not_read_as_deleted() {
        let f = Fixture::new();
        let mut t = f.start();
        let pages = f.path(P1).parent().unwrap().to_owned();
        fs::rename(&pages, pages.with_file_name("pages-not-here-yet")).unwrap();

        assert!(scan(&mut t).is_empty());
        assert!(t.versions(Kind::Backup).is_empty());
        drop(Tracker::start(&f.notes, &f.sync, 5_000));
        assert!(t.versions(Kind::Backup).is_empty());
    }

    #[test]
    fn a_half_synced_conflict_copy_is_left_until_it_is_whole() {
        let f = Fixture::new();
        let mut t = f.start();
        let stray = f.path(P1).with_file_name(format!("{P1} 2.json"));
        fs::write(&stray, "{\"title\":\"ha").unwrap();

        assert!(scan(&mut t).is_empty());
        assert!(stray.exists());
    }

    #[test]
    fn a_page_removed_elsewhere_can_be_brought_back_for_a_pending_save() {
        let f = Fixture::new();
        let mut t = f.start();
        fs::remove_file(f.path(P1)).unwrap();
        scan(&mut t);

        assert_eq!(t.revive(P1, 3_000), Some(WS.to_owned()));
        assert_eq!(fs::read_to_string(f.path(P1)).unwrap(), page("one"));
        assert_eq!(t.revive(P2, 3_000), None);
    }
}

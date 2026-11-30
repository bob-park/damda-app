//! The iCloud Drive folder: where it is, whether it can be used, and copying notes into it.
//! Plain files only; macOS does the syncing. No SQL, no `tauri`.

use super::CloudAvailability;
use crate::shared::error::AppResult;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn cloud_docs(home: &Path) -> PathBuf {
    home.join("Library/Mobile Documents/com~apple~CloudDocs")
}

/// The notes folder inside iCloud Drive. Debug builds get their own, so development never
/// touches real synced notes.
pub fn icloud_root(home: &Path, debug: bool) -> PathBuf {
    cloud_docs(home).join(if debug { "Damda Dev" } else { "Damda" })
}

/// Whether there is an iCloud Drive folder at all. Only a `stat`: it asks macOS for nothing.
pub fn drive_exists(home: &Path) -> bool {
    cloud_docs(home).is_dir()
}

/// Whether iCloud Drive can be written, found out by creating and removing a file in it.
/// macOS may ask the user for access the first time, so call it only when iCloud is wanted.
pub fn availability(home: &Path) -> CloudAvailability {
    let dir = cloud_docs(home);
    if !dir.is_dir() {
        return CloudAvailability::NoDrive;
    }
    let probe = dir.join(format!(".damda-probe-{}", std::process::id()));
    match fs::File::create(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            CloudAvailability::Available
        }
        Err(_) => CloudAvailability::NoAccess,
    }
}

const COPY_SUFFIX: &str = ".damda-copy";
const KEPT_SUFFIX: &str = ".from-this-mac";

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn same_content(a: &Path, b: &Path) -> io::Result<bool> {
    Ok(fs::metadata(a)?.len() == fs::metadata(b)?.len() && fs::read(a)? == fs::read(b)?)
}

/// Copies through a temp name, so a half-copied file never carries a note's name.
fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    let tmp = with_suffix(to, COPY_SUFFIX);
    let bytes = fs::read(from)?;
    let mut file = fs::File::create(&tmp)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    if fs::metadata(&tmp)?.len() != bytes.len() as u64 {
        return Err(io::Error::other("copied file is shorter than its source"));
    }
    fs::rename(&tmp, to)
}

fn copy_dir(from: &Path, to: &Path, count: &mut usize) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type()?.is_dir() {
            copy_dir(&source, &target, count)?;
        } else if !name.ends_with(".tmp") && name != ".DS_Store" {
            if !target.exists() {
                copy_file(&source, &target)?;
            } else if !same_content(&source, &target)? {
                // Another Mac's version is already there. Keep it, and ours beside it.
                copy_file(&source, &with_suffix(&target, KEPT_SUFFIX))?;
            }
            *count += 1;
        }
    }
    Ok(())
}

/// Copies every notes file of `from` into `to` and returns how many there are. Never deletes
/// or moves anything in `from`. Run again after an interruption, it finishes the copy.
pub fn copy_notes(from: &Path, to: &Path) -> AppResult<usize> {
    // Checked first so that a wrong source creates nothing at the destination.
    fs::metadata(from)?;
    let mut count = 0;
    copy_dir(from, to, &mut count)?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn cloud_docs(home: &Path) -> PathBuf {
        home.join("Library/Mobile Documents/com~apple~CloudDocs")
    }

    #[test]
    fn icloud_root_differs_for_debug_and_release() {
        let home = Path::new("/Users/someone");
        assert_eq!(
            icloud_root(home, false),
            Path::new("/Users/someone/Library/Mobile Documents/com~apple~CloudDocs/Damda")
        );
        assert_eq!(
            icloud_root(home, true),
            Path::new("/Users/someone/Library/Mobile Documents/com~apple~CloudDocs/Damda Dev")
        );
    }

    #[test]
    fn availability_reports_no_drive_and_no_access() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(availability(home.path()), CloudAvailability::NoDrive);

        fs::create_dir_all(cloud_docs(home.path())).unwrap();
        assert_eq!(availability(home.path()), CloudAvailability::Available);
        // The probe leaves nothing behind.
        assert_eq!(fs::read_dir(cloud_docs(home.path())).unwrap().count(), 0);

        fs::set_permissions(cloud_docs(home.path()), fs::Permissions::from_mode(0o555)).unwrap();
        assert_eq!(availability(home.path()), CloudAvailability::NoAccess);
        fs::set_permissions(cloud_docs(home.path()), fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A small notes folder: two workspaces' worth of nested files.
    fn notes(dir: &Path) {
        fs::create_dir_all(dir.join("workspaces/w1/pages")).unwrap();
        fs::create_dir_all(dir.join("workspaces/w1/attachments/p1")).unwrap();
        fs::write(dir.join("format.json"), "{\"version\":2}\n").unwrap();
        fs::write(dir.join("workspaces/w1/workspace.json"), "{\"name\":\"A\"}").unwrap();
        fs::write(dir.join("workspaces/w1/pages/p1.json"), "{\"id\":\"p1\"}").unwrap();
        fs::write(
            dir.join("workspaces/w1/attachments/p1/a.png"),
            vec![7u8; 5000],
        )
        .unwrap();
        // An in-flight write is not a note.
        fs::write(dir.join("workspaces/w1/pages/p9.json.tmp"), "{").unwrap();
    }

    fn files(dir: &Path) -> Vec<String> {
        fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, base, out);
                } else {
                    out.push(
                        path.strip_prefix(base)
                            .unwrap()
                            .to_string_lossy()
                            .into_owned(),
                    );
                }
            }
        }
        let mut out = Vec::new();
        walk(dir, dir, &mut out);
        out.sort();
        out
    }

    #[test]
    fn copy_notes_copies_everything_and_leaves_the_source() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("local"), dir.path().join("cloud/Damda"));
        notes(&from);
        let before = files(&from);

        assert_eq!(copy_notes(&from, &to).unwrap(), 4);

        assert_eq!(files(&from), before);
        assert_eq!(
            files(&to),
            vec![
                "format.json",
                "workspaces/w1/attachments/p1/a.png",
                "workspaces/w1/pages/p1.json",
                "workspaces/w1/workspace.json"
            ]
        );
        assert_eq!(
            fs::read(to.join("workspaces/w1/attachments/p1/a.png")).unwrap(),
            vec![7u8; 5000]
        );
    }

    #[test]
    fn copy_notes_resumes_a_partial_copy() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("local"), dir.path().join("cloud"));
        notes(&from);
        // The first attempt died after one file, leaving its temp file behind.
        fs::create_dir_all(to.join("workspaces/w1/pages")).unwrap();
        fs::write(to.join("format.json"), "{\"version\":2}\n").unwrap();
        fs::write(to.join("workspaces/w1/pages/p1.json.damda-copy"), "{\"id\"").unwrap();

        assert_eq!(copy_notes(&from, &to).unwrap(), 4);
        assert_eq!(
            fs::read_to_string(to.join("workspaces/w1/pages/p1.json")).unwrap(),
            "{\"id\":\"p1\"}"
        );
        assert!(!to.join("workspaces/w1/pages/p1.json.damda-copy").exists());
        // Running it again changes nothing.
        assert_eq!(copy_notes(&from, &to).unwrap(), 4);
        assert_eq!(files(&to).len(), 4);
    }

    #[test]
    fn copy_notes_keeps_both_when_the_destination_differs() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("local"), dir.path().join("cloud"));
        notes(&from);
        // Another Mac already put a different version of the same page in iCloud.
        fs::create_dir_all(to.join("workspaces/w1/pages")).unwrap();
        fs::write(
            to.join("workspaces/w1/pages/p1.json"),
            "{\"id\":\"p1\",\"title\":\"theirs\"}",
        )
        .unwrap();

        copy_notes(&from, &to).unwrap();

        assert_eq!(
            fs::read_to_string(to.join("workspaces/w1/pages/p1.json")).unwrap(),
            "{\"id\":\"p1\",\"title\":\"theirs\"}"
        );
        assert_eq!(
            fs::read_to_string(to.join("workspaces/w1/pages/p1.json.from-this-mac")).unwrap(),
            "{\"id\":\"p1\"}"
        );
    }

    #[test]
    fn copy_notes_fails_without_a_source_and_creates_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert!(copy_notes(&dir.path().join("missing"), &dir.path().join("cloud")).is_err());
        assert!(!dir.path().join("cloud").exists());
    }
}

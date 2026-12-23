//! Owner-only files in the app's config directory: size-capped reads and
//! atomic writes that never follow a planted link.

use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use anyhow::Context;

/// Reads at most `max_bytes`, so a huge or endless file cannot exhaust memory.
pub(crate) fn read_capped(path: &Path, max_bytes: u64) -> io::Result<String> {
    let mut content = String::new();
    File::open(path)?
        .take(max_bytes)
        .read_to_string(&mut content)?;
    Ok(content)
}

/// Replaces `path` atomically: the payload goes to a fresh sibling file that is
/// then renamed over the target, so a crash cannot leave a truncated file.
pub(crate) fn write_atomic(path: &Path, payload: &[u8]) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        create_private_dir(parent).context("creating settings directory failed")?;
    }
    let temp_path = temp_sibling(path);
    write_new_private(&temp_path, payload)
        .context("writing settings file failed")
        .and_then(|()| fs::rename(&temp_path, path).context("replacing settings file failed"))
        .inspect_err(|_| {
            let _ = fs::remove_file(&temp_path);
        })
}

/// `create_new` refuses to open anything that already exists, including a
/// symlink planted to redirect the write, and guarantees that the permissions
/// below apply (they are ignored when an existing file is reopened).
fn write_new_private(path: &Path, payload: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(payload)
}

fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)
}

/// The random part keeps the name unguessable and lets two running instances
/// save at the same time without writing into each other's file.
fn temp_sibling(path: &Path) -> PathBuf {
    let mut file_name = OsString::from(".");
    file_name.push(path.file_name().unwrap_or_default());
    file_name.push(format!(".{:016x}.tmp", rand::random::<u64>()));
    path.with_file_name(file_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .expect("read dir")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .into_string()
                    .expect("utf8")
            })
            .collect();
        names.sort();
        names
    }

    #[test]
    fn write_atomic_replaces_content_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("settings.json");

        write_atomic(&path, b"first").expect("first write");
        write_atomic(&path, b"second").expect("second write");

        assert_eq!(fs::read_to_string(&path).expect("read"), "second");
        assert_eq!(entries(dir.path()), ["settings.json"]);
    }

    #[test]
    fn write_atomic_cleans_up_when_the_target_cannot_be_replaced() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("settings.json");
        fs::create_dir(&path).expect("occupy target with a directory");
        fs::write(path.join("child"), "x").expect("non-empty directory");

        assert!(write_atomic(&path, b"payload").is_err());
        assert_eq!(entries(dir.path()), ["settings.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn write_new_private_does_not_follow_a_planted_symlink() {
        let dir = tempfile::tempdir().expect("temp dir");
        let victim = dir.path().join("victim");
        fs::write(&victim, "keep me").expect("victim");
        let planted = dir.path().join("planted.tmp");
        std::os::unix::fs::symlink(&victim, &planted).expect("symlink");

        let err = write_new_private(&planted, b"overwrite").expect_err("must refuse");
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&victim).expect("read"), "keep me");
    }

    #[test]
    fn temp_sibling_stays_in_the_same_directory_with_a_unique_name() {
        let path = Path::new("/config/settings.json");
        let first = temp_sibling(path);
        assert_eq!(first.parent(), path.parent());
        assert_ne!(first, temp_sibling(path));
    }

    #[test]
    fn read_capped_stops_at_the_limit() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("big");
        fs::write(&path, "a".repeat(100)).expect("write");
        assert_eq!(read_capped(&path, 10).expect("read").len(), 10);
    }
}

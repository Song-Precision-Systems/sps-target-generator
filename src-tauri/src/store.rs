//! Settings and presets on disk, as JSON in the OS config folder.

use crate::platform::{Host, Platform};
use serde::Serialize;
use serde_json::Value;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub fn path(name: &str) -> PathBuf {
    Host::config_dir().join(name)
}

/// What a file holds, or nothing if there is none. Damaged files are set
/// aside. An error means the file is there but can't be read right now, so it
/// must not be written over.
pub fn read(path: &Path) -> Result<Option<Value>, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Could not read {}: {e}", path.display())),
    };
    // Notepad may add a byte order mark.
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let value = serde_json::from_slice(text).ok();
    if value.is_none() {
        set_aside(path)?;
    }
    Ok(value)
}

/// Keep a copy beside the file, as `.bad`, `.bad2` and so on.
pub fn set_aside(path: &Path) -> Result<(), String> {
    let free = (1..)
        .map(|n| match n {
            1 => path.with_extension("json.bad"),
            n => path.with_extension(format!("json.bad{n}")),
        })
        .find(|p| !p.exists())
        .unwrap_or_default();
    std::fs::copy(path, free)
        .map(|_| ())
        .map_err(|e| format!("Could not copy {}: {e}", path.display()))
}

pub fn text<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(value).map_err(|e| e.to_string())
}

pub fn write<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    save(path, &text(value)?)
}

pub fn save(path: &Path, text: &[u8]) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("Could not save settings: {e}");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    replace(path, text).map_err(fail)
}

/// Write to a second file and swap it in, so a crash can't leave half a file.
pub fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".new");
    let temp = PathBuf::from(temp);
    let done = std::fs::File::create(&temp)
        .and_then(|mut f| f.write_all(bytes).and_then(|_| f.sync_all()))
        .and_then(|_| std::fs::rename(&temp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    done
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A folder of its own for one test, removed afterwards.
    pub struct Folder(pub PathBuf);
    impl Folder {
        pub fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("sps-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn every_damaged_file_is_kept() {
        let dir = Folder::new("damaged");
        let file = dir.0.join("a.json");
        assert_eq!(read(&file), Ok(None));
        write(&file, &vec![1, 2]).unwrap();
        assert_eq!(read(&file), Ok(Some(serde_json::json!([1, 2]))));
        for bad in [&b"{oops"[..], b"\"\xff\""] {
            std::fs::write(&file, bad).unwrap();
            assert_eq!(read(&file), Ok(None));
        }
        let kept = |name| std::fs::read(dir.0.join(name)).unwrap();
        assert_eq!(kept("a.json.bad"), b"{oops");
        assert_eq!(kept("a.json.bad2"), b"\"\xff\"");
        std::fs::write(&file, b"\xef\xbb\xbf[3]").unwrap();
        assert_eq!(read(&file), Ok(Some(serde_json::json!([3]))));
    }

    #[test]
    fn unreadable_is_not_the_same_as_missing() {
        let dir = Folder::new("unreadable");
        assert!(read(&dir.0).is_err());
    }
}

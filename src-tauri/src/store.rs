use serde::Serialize;
use serde_json::Value;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Default)]
struct Disk {
    turn: u64,
    good: bool,
}

pub struct File {
    path: PathBuf,
    disk: Mutex<Disk>,
}

impl File {
    pub fn new(path: PathBuf, good: bool) -> Self {
        let disk = Mutex::new(Disk { turn: 0, good });
        Self { path, disk }
    }

    pub fn save(&self, turn: u64, text: &[u8]) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("Could not save {}: {e}", self.path.display());
        let mut disk = self.disk.lock().unwrap_or_else(|e| e.into_inner());
        if turn <= disk.turn {
            return Ok(());
        }
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(fail)?;
        }
        if disk.good {
            let _ = std::fs::copy(&self.path, backup(&self.path));
        }
        replace(&self.path, text).map_err(fail)?;
        *disk = Disk { turn, good: true };
        Ok(())
    }
}

fn backup(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}

pub fn read_backup(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(backup(path)).ok()?).ok()
}

pub fn read(path: &Path) -> Result<Option<Value>, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Could not read {}: {e}", path.display())),
    };
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let value = serde_json::from_slice(text).ok();
    if value.is_none() {
        set_aside(path)?;
    }
    Ok(value)
}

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
        std::fs::write(&file, b"[1, 2]").unwrap();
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
    fn the_last_save_is_kept_and_a_late_one_is_dropped() {
        let dir = Folder::new("turns");
        let path = dir.0.join("deep").join("a.json");
        let file = File::new(path.clone(), false);
        file.save(1, b"[1]").unwrap();
        assert_eq!(read_backup(&path), None);
        file.save(3, b"[3]").unwrap();
        file.save(2, b"[2]").unwrap();
        assert_eq!(read(&path), Ok(Some(serde_json::json!([3]))));
        assert_eq!(read_backup(&path), Some(serde_json::json!([1])));
        std::fs::write(&path, b"{oops").unwrap();
        File::new(path.clone(), false).save(1, b"[4]").unwrap();
        assert_eq!(read(&path), Ok(Some(serde_json::json!([4]))));
        assert_eq!(read_backup(&path), Some(serde_json::json!([1])));
    }

    #[test]
    fn unreadable_is_not_the_same_as_missing() {
        let dir = Folder::new("unreadable");
        assert!(read(&dir.0).is_err());
    }
}

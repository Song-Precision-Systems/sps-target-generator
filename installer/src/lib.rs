//! Finds, downloads and checks the newest setup.
//!
//! Nothing here names a version, so one copy of this program stays good for
//! every release: GitHub's "latest" address always has the newest manifest, the
//! same one the app updates from. A setup is only used if it is signed with the
//! app's own update key, for the very version the manifest says.
#![cfg(windows)]

mod http;

use base64::{engine::general_purpose::STANDARD, Engine};
use minisign_verify::{PublicKey, Signature};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::Command;

pub const RELEASES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");
const KEY: &str = include_str!("../../src-tauri/updater.pub");

/// Far more than either could need.
const MOST_MANIFEST: u64 = 1 << 20;
const MOST_SETUP: u64 = 200 << 20;

#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// No answer: no internet, or GitHub is down.
    Offline,
    /// An answer other than the file, with the number GitHub gave.
    Refused(u32),
    /// Not the file that was signed. It is never kept or run.
    Unsafe,
    /// It could not be saved or started.
    Blocked(String),
    Cancelled,
}

/// What is happening. Give back false to stop.
pub enum Step<'a> {
    Found(&'a str),
    Got(u64, Option<u64>),
}

/// Where to look and what to trust.
pub struct Source<'a> {
    pub manifest: &'a str,
    /// Setups from anywhere else are refused.
    pub files: &'a str,
    pub key: &'a str,
}

impl Source<'_> {
    pub const GITHUB: Source<'static> = Source {
        manifest: concat!(
            env!("CARGO_PKG_REPOSITORY"),
            "/releases/latest/download/latest.json"
        ),
        files: concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/download/"),
        key: KEY,
    };
}

struct Release {
    version: String,
    url: String,
    signature: String,
}

fn read(manifest: &[u8], source: &Source) -> Option<Release> {
    let all: serde_json::Value = serde_json::from_slice(manifest).ok()?;
    let platforms = all.get("platforms")?;
    let file = platforms
        .get("windows-x86_64-nsis")
        .or_else(|| platforms.get("windows-x86_64"))?;
    let text = |v: &serde_json::Value, k: &str| Some(v.get(k)?.as_str()?.to_string());
    let r = Release {
        version: text(&all, "version")?.trim_start_matches('v').into(),
        url: text(file, "url")?,
        signature: text(file, "signature")?,
    };
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-+".contains(c);
    let ours = r.url.starts_with(source.files) && !r.url.contains("..");
    (ours && !r.version.is_empty() && r.version.chars().all(plain)).then_some(r)
}

/// Whether `setup` is what was signed, for this version. An older setup is
/// signed as well, so the version, which the signature covers, has to match.
fn is_signed(setup: &[u8], release: &Release, key: &str) -> bool {
    let text = |s: &str| String::from_utf8(STANDARD.decode(s.trim()).ok()?).ok();
    let check = || {
        let key = PublicKey::decode(&text(key)?).ok()?;
        let signature = Signature::decode(&text(&release.signature)?).ok()?;
        key.verify(setup, &signature, false).ok()?;
        let mut parts = signature.trusted_comment().split('\t');
        let version = parts.find_map(|p| p.strip_prefix("version:"))?;
        (version == release.version).then_some(())
    };
    check().is_some()
}

/// The newest setup, downloaded and checked.
pub fn download(source: &Source, step: &mut dyn FnMut(Step) -> bool) -> Result<Vec<u8>, Problem> {
    let manifest = http::get(source.manifest, MOST_MANIFEST, &mut |_, _| {
        step(Step::Got(0, None))
    })?;
    let release = read(&manifest, source).ok_or(Problem::Unsafe)?;
    if !step(Step::Found(&release.version)) {
        return Err(Problem::Cancelled);
    }
    let setup = http::get(&release.url, MOST_SETUP, &mut |got, all| {
        step(Step::Got(got, all))
    })?;
    match is_signed(&setup, &release, source.key) {
        true => Ok(setup),
        false => Err(Problem::Unsafe),
    }
}

/// Removes its folder when done with it.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Saves `setup`, runs it with `args`, and cleans up when it closes. Gives back
/// its exit code.
pub fn run(setup: &[u8], args: &[&str]) -> Result<i32, Problem> {
    let blocked = |e: std::io::Error| Problem::Blocked(e.to_string());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let name = format!(
        "SPS-Target-Generator-Setup-{}-{}",
        std::process::id(),
        now.map_or(0, |t| t.as_nanos())
    );
    // A new folder, so nothing that was already there can be loaded by it.
    let folder = std::env::temp_dir().join(name);
    fs::create_dir(&folder).map_err(blocked)?;
    let folder = Folder(folder);
    let path = folder.0.join("setup.exe");
    File::create_new(&path)
        .and_then(|mut f| f.write_all(setup))
        .map_err(blocked)?;
    // From here on others may read the file but not change it. Make sure it is
    // still what was checked.
    const FILE_SHARE_READ: u32 = 1;
    let mut held = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&path)
        .map_err(blocked)?;
    let mut saved = Vec::with_capacity(setup.len());
    held.read_to_end(&mut saved).map_err(blocked)?;
    if saved != setup {
        return Err(Problem::Unsafe);
    }
    let mut started = Command::new(&path)
        .args(args)
        .current_dir(std::env::temp_dir())
        .spawn()
        .map_err(blocked)?;
    let end = started.wait().map_err(blocked)?;
    drop(held);
    Ok(end.code().unwrap_or(-1))
}

#[cfg(test)]
mod tests;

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

const MOST_MANIFEST: u64 = 1 << 20;
const MOST_SETUP: u64 = 200 << 20;

#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    Offline,
    Refused(u32),
    Unsafe,
    Blocked(String),
    Cancelled,
}

pub enum Step<'a> {
    Found(&'a str),
    Got(u64, Option<u64>),
}

pub struct Source<'a> {
    pub manifest: &'a str,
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

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn run(setup: &[u8], args: &[&str]) -> Result<i32, Problem> {
    let blocked = |e: std::io::Error| Problem::Blocked(e.to_string());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let name = format!(
        "SPS-Target-Generator-Setup-{}-{}",
        std::process::id(),
        now.map_or(0, |t| t.as_nanos())
    );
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

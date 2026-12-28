//! Updates from GitHub Releases. Nothing installs without a click, and every
//! download is checked against the public key built into the app.

use crate::session::Session;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Empty until a signing key exists; the app then says updates are not set up.
const PUBLIC_KEY: &str = include_str!("../updater.pub");
const RELEASES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");

#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Status {
    /// No signing key in this build.
    Unset,
    Latest,
    Ready {
        version: String,
        notes: String,
    },
}

/// Updates install without a window of their own; the app shows the progress.
/// An MSI needs an administrator to agree, which a hidden install can't ask.
pub fn allow_admin_prompt(
    plugins: &mut HashMap<String, serde_json::Value>,
    bundle: Option<BundleType>,
) {
    if let (Some(BundleType::Msi), Some(updater)) = (bundle, plugins.get_mut("updater")) {
        updater["windows"]["installMode"] = "passive".into();
    }
}

/// How much of a download is here, in whole percent. None if the full size is
/// not known.
fn percent(done: u64, all: Option<u64>) -> Option<u64> {
    let all = all.filter(|all| *all > 0)?;
    Some((done.saturating_mul(100) / all).min(100))
}

fn feed(channel: &str) -> String {
    match channel {
        // A release tagged "beta" always holds the newest beta's manifest.
        "beta" => format!("{RELEASES}/download/beta/latest.json"),
        _ => format!("{RELEASES}/latest/download/latest.json"),
    }
}

/// The newer version the feed offers, if there is one.
async fn look<R: Runtime>(
    app: &AppHandle<R>,
    key: &str,
    feed: &str,
) -> Result<Option<Update>, String> {
    let url = feed.parse().map_err(|_| "Bad update address")?;
    let quiet = |_| "Could not check for updates".to_string();
    app.updater_builder()
        .pubkey(key)
        .endpoints(vec![url])
        .map_err(quiet)?
        // A connection that goes silent ends, however slow a working one is.
        .configure_client(|client| {
            client
                .connect_timeout(Duration::from_secs(15))
                .read_timeout(Duration::from_secs(30))
        })
        .build()
        .map_err(quiet)?
        .check()
        .await
        .map_err(quiet)
}

#[tauri::command]
pub async fn check_update(app: AppHandle, pending: State<'_, Pending>) -> Result<Status, String> {
    let key = PUBLIC_KEY.trim();
    if key.is_empty() {
        return Ok(Status::Unset);
    }
    let channel = app
        .state::<Mutex<Session>>()
        .lock()
        .map(|s| s.app.channel.clone())
        .unwrap_or_default();
    let found = look(&app, key, &feed(&channel)).await?;
    let status = match &found {
        Some(u) => Status::Ready {
            version: u.version.clone(),
            notes: u.body.clone().unwrap_or_default(),
        },
        None => Status::Latest,
    };
    *pending.0.lock().map_err(|e| e.to_string())? = found;
    Ok(status)
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    pending: State<'_, Pending>,
    progress: Channel<u64>,
) -> Result<(), String> {
    let update = pending.0.lock().map_err(|e| e.to_string())?.clone();
    let update = update.ok_or("There is no update to install")?;
    let (mut done, mut shown) = (0, None);
    let more = |size: usize, all| {
        done += size as u64;
        let now = percent(done, all);
        if let Some(now) = now.filter(|_| now != shown) {
            // Only for show: the download goes on without it.
            let _ = progress.send(now);
        }
        shown = now;
    };
    let bytes = update
        .download(more, || {})
        .await
        .map_err(|e| format!("Could not download the update: {e}"))?;
    // Installing closes the app at once.
    if app.state::<crate::commands::Jobs>().busy() {
        return Err("Still exporting or printing. Update when that is done.".into());
    }
    crate::save(&app);
    update
        .install(bytes)
        .map_err(|e| format!("Could not install the update: {e}"))?;
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::{look, percent, BundleType};
    use std::io::{Read, Write};
    use tauri::test::{mock_builder, mock_context, noop_assets};

    /// Made with a key that signs nothing else, for "a newer version" as 99.0.0.
    const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEI4MzE2NjZFODkwM0M5RTIKUldUaXlRT0pibVl4dUVhTmlqdmJDVjhFSDR0cjFIR0Q5UytScS85dTJjYzArMVJOakpXcVNpZysK";
    const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUaXlRT0pibVl4dUtTQ2FmbE83MVBjUlBjaEVyRjZ2S3hvVGR1UWlUb01rZkk4VHVPbXFOUEJCektvVDh5RUNrNU5qSE9mU01MZnpLQjBKRGQxODY3aTAyMWxlaDBSWndzPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MjI4ODgyCWZpbGU6dXBkYXRlLmJpbgl2ZXJzaW9uOjk5LjAuMApOOGlQNWoyNldHdmNoMUhKcFpUa0NBVXZXVnNYR04zMEZ0YVBNcnRic1VUSUZRYnFGS3hFQkpTUUE5OGhLaEZxaXU5Y25iZGY2bktteTUxT2VDUDVDZz09Cg==";

    /// A small local server that offers `version`. Gives back its address.
    fn serve(version: &str, body: &'static [u8]) -> String {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", server.local_addr().unwrap());
        let os = if cfg!(target_os = "macos") {
            "darwin"
        } else {
            std::env::consts::OS
        };
        let target = format!("{os}-{}", std::env::consts::ARCH);
        let file = serde_json::json!({ "signature": SIGNATURE, "url": format!("{at}/setup.exe") });
        let manifest = serde_json::json!({
            "version": version, "notes": "Notes", "platforms": { target: file },
        });
        std::thread::spawn(move || {
            for stream in server.incoming() {
                let mut stream = stream.unwrap();
                let mut asked = Vec::new();
                while !asked.ends_with(b"\r\n\r\n") {
                    let mut next = [0];
                    stream.read_exact(&mut next).unwrap();
                    asked.push(next[0]);
                }
                let answer = match asked.starts_with(b"GET /latest.json") {
                    true => manifest.to_string().into_bytes(),
                    false => body.to_vec(),
                };
                let size = answer.len();
                let head = format!(
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {size}\r\n\r\n"
                );
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(&answer).unwrap();
            }
        });
        at
    }

    /// Check for a version and download it. None = nothing newer.
    fn update(version: &str, body: &'static [u8]) -> Result<Option<Vec<u8>>, String> {
        let at = serve(version, body);
        // The app's own updater settings, so this tests those too.
        let conf = include_str!("../tauri.conf.json");
        let conf: serde_json::Value = serde_json::from_str(conf).unwrap();
        let mut context = mock_context(noop_assets());
        let plugins = &mut context.config_mut().plugins.0;
        plugins.insert("updater".into(), conf["plugins"]["updater"].clone());
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .unwrap();
        tauri::async_runtime::block_on(async {
            let found = look(app.handle(), KEY, &format!("{at}/latest.json")).await?;
            let Some(update) = found else { return Ok(None) };
            let bytes = update.download(|_, _| {}, || {}).await;
            bytes.map(Some).map_err(|e| e.to_string())
        })
    }

    #[test]
    fn only_a_newer_signed_version_downloads() {
        let good = b"a newer version";
        assert_eq!(update("99.0.0", good), Ok(Some(good.to_vec())));
        // Not newer.
        assert_eq!(update("0.0.0", good), Ok(None));
        // A changed file, and an old build offered as a newer one.
        assert!(update("99.0.0", b"a forged version").is_err());
        assert!(update("99.1.0", good).is_err());
    }

    /// Nothing but the app's own progress bar shows, except where Windows has to
    /// ask an administrator.
    #[test]
    fn updates_install_without_a_window() {
        let conf = include_str!("../tauri.conf.json");
        let conf: serde_json::Value = serde_json::from_str(conf).unwrap();
        let mode = |bundle| {
            let updater = conf["plugins"]["updater"].clone();
            let mut plugins = [("updater".to_string(), updater)].into();
            super::allow_admin_prompt(&mut plugins, bundle);
            let updater: tauri_plugin_updater::Config =
                serde_json::from_value(plugins["updater"].clone()).unwrap();
            updater.windows.unwrap().install_mode.nsis_args().to_vec()
        };
        assert_eq!(mode(Some(BundleType::Nsis)), ["/S"]);
        assert_eq!(mode(None), ["/S"]);
        assert_eq!(mode(Some(BundleType::Msi)), ["/P"]);
    }

    #[test]
    fn progress_is_the_share_downloaded() {
        assert_eq!(percent(0, Some(3_398_257)), Some(0));
        assert_eq!(percent(1_699_129, Some(3_398_257)), Some(50));
        assert_eq!(percent(3_398_256, Some(3_398_257)), Some(99));
        assert_eq!(percent(3_398_257, Some(3_398_257)), Some(100));
        assert_eq!(percent(9, Some(3)), Some(100));
        assert_eq!((percent(9, None), percent(9, Some(0))), (None, None));
    }

    #[test]
    fn channels_have_their_own_feed() {
        let base = "https://github.com/Song-Precision-Systems/sps-target-generator/releases";
        assert_eq!(
            super::feed("stable"),
            format!("{base}/latest/download/latest.json")
        );
        assert_eq!(
            super::feed("beta"),
            format!("{base}/download/beta/latest.json")
        );
    }
}

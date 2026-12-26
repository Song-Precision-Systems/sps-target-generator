use super::*;
use std::net::TcpListener;

/// Made with a key that signs nothing else, for "a newer version" as 99.0.0.
const TEST_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEI4MzE2NjZFODkwM0M5RTIKUldUaXlRT0pibVl4dUVhTmlqdmJDVjhFSDR0cjFIR0Q5UytScS85dTJjYzArMVJOakpXcVNpZysK";
const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUaXlRT0pibVl4dUtTQ2FmbE83MVBjUlBjaEVyRjZ2S3hvVGR1UWlUb01rZkk4VHVPbXFOUEJCektvVDh5RUNrNU5qSE9mU01MZnpLQjBKRGQxODY3aTAyMWxlaDBSWndzPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MjI4ODgyCWZpbGU6dXBkYXRlLmJpbgl2ZXJzaW9uOjk5LjAuMApOOGlQNWoyNldHdmNoMUhKcFpUa0NBVXZXVnNYR04zMEZ0YVBNcnRic1VUSUZRYnFGS3hFQkpTUUE5OGhLaEZxaXU5Y25iZGY2bktteTUxT2VDUDVDZz09Cg==";
const GOOD: &[u8] = b"a newer version";

/// What the stand-in for GitHub does.
#[derive(Clone)]
struct Fake {
    version: &'static str,
    body: &'static [u8],
    /// Where the manifest says the setup is, if not next to it.
    elsewhere: Option<&'static str>,
    status: &'static str,
    /// How many bytes it promises.
    size: usize,
}

const FAKE: Fake = Fake {
    version: "99.0.0",
    body: GOOD,
    elsewhere: None,
    status: "200 OK",
    size: GOOD.len(),
};

fn serve(fake: Fake) -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", server.local_addr().unwrap());
    let url = fake
        .elsewhere
        .map_or(format!("{at}/files/setup.exe"), Into::into);
    let file = serde_json::json!({ "signature": SIGNATURE, "url": url });
    let manifest = serde_json::json!({
        "version": fake.version, "platforms": { "windows-x86_64-nsis": file },
    });
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            let mut asked = Vec::new();
            while !asked.ends_with(b"\r\n\r\n") {
                let mut next = [0];
                if stream.read_exact(&mut next).is_err() {
                    break;
                }
                asked.push(next[0]);
            }
            let (status, answer, size) = match asked.starts_with(b"GET /latest.json") {
                true => {
                    let all = manifest.to_string().into_bytes();
                    let size = all.len();
                    ("200 OK", all, size)
                }
                false => (fake.status, fake.body.to_vec(), fake.size),
            };
            let head =
                format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {size}\r\n\r\n");
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&answer);
        }
    });
    at
}

fn try_with(fake: Fake) -> Result<Vec<u8>, Problem> {
    let at = serve(fake);
    let source = Source {
        manifest: &format!("{at}/latest.json"),
        files: &format!("{at}/files/"),
        key: TEST_KEY,
    };
    download(&source, &mut |_| true)
}

#[test]
fn a_signed_setup_downloads() {
    assert_eq!(try_with(FAKE), Ok(GOOD.to_vec()));
}

#[test]
fn anything_not_signed_for_that_version_is_refused() {
    let not_safe = Err(Problem::Unsafe);
    // One letter changed, and nothing at all.
    let body = b"a never version";
    assert_eq!(try_with(Fake { body, ..FAKE }), not_safe);
    let (body, size): (&[u8], _) = (b"", 0);
    assert_eq!(try_with(Fake { body, size, ..FAKE }), not_safe);
    // An old setup passed off as a newer one.
    let version = "99.1.0";
    assert_eq!(try_with(Fake { version, ..FAKE }), not_safe);
    // A manifest that points somewhere else.
    for at in ["http://127.0.0.1:9/files/setup.exe", "file:///c:/x.exe", ""] {
        let elsewhere = Some(at);
        assert_eq!(try_with(Fake { elsewhere, ..FAKE }), not_safe, "{at}");
    }
    // Signed, but not with the app's own key.
    let at = serve(FAKE);
    let source = Source {
        manifest: &format!("{at}/latest.json"),
        files: &format!("{at}/files/"),
        key: KEY,
    };
    assert_eq!(download(&source, &mut |_| true), not_safe);
}

#[test]
fn connection_problems_are_told_apart() {
    let status = "503 Service Unavailable";
    let answer = try_with(Fake { status, ..FAKE });
    assert_eq!(answer, Err(Problem::Refused(503)));
    // Cut off partway.
    let answer = try_with(Fake { size: 900, ..FAKE });
    assert_eq!(answer, Err(Problem::Offline));
    // Nobody there: a port that was free a moment ago.
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr();
    let source = Source {
        manifest: &format!("http://{}/latest.json", free.unwrap()),
        ..Source::GITHUB
    };
    assert_eq!(download(&source, &mut |_| true), Err(Problem::Offline));
}

#[test]
fn it_stops_when_asked_to() {
    let at = serve(FAKE);
    let source = Source {
        manifest: &format!("{at}/latest.json"),
        files: &format!("{at}/files/"),
        key: TEST_KEY,
    };
    let mut found = false;
    let answer = download(&source, &mut |s| {
        found |= matches!(s, Step::Found("99.0.0"));
        !found
    });
    assert!(found);
    assert_eq!(answer, Err(Problem::Cancelled));
}

#[test]
fn github_is_the_only_source() {
    let base = "https://github.com/Song-Precision-Systems/sps-target-generator/releases";
    let s = Source::GITHUB;
    assert_eq!(s.manifest, format!("{base}/latest/download/latest.json"));
    assert_eq!(s.files, format!("{base}/download/"));
    assert_eq!(RELEASES, base);
    assert!(!s.key.trim().is_empty());
}

/// A program is saved, run and cleaned up after.
#[test]
fn it_runs_and_leaves_nothing_behind() {
    let left = || {
        let mine = format!("SPS-Target-Generator-Setup-{}-", std::process::id());
        fs::read_dir(std::env::temp_dir())
            .unwrap()
            .flatten()
            .filter(|f| f.file_name().to_string_lossy().starts_with(&mine))
            .count()
    };
    let root = std::env::var("SystemRoot").unwrap();
    let program = fs::read(format!("{root}\\System32\\where.exe")).unwrap();
    assert_eq!(run(&program, &["/?"]), Ok(0));
    assert!(matches!(
        run(b"not a program", &[]),
        Err(Problem::Blocked(_))
    ));
    assert_eq!(left(), 0);
}

/// The newest real release, without running it.
#[test]
#[ignore = "needs the internet"]
fn the_real_one_downloads() {
    let mut version = String::new();
    let setup = download(&Source::GITHUB, &mut |s| {
        if let Step::Found(v) = s {
            version = v.into();
        }
        true
    })
    .unwrap();
    println!("{version}: {} bytes, signed", setup.len());
    assert!(setup.starts_with(b"MZ"));
}

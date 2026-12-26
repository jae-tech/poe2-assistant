//! Item pictures. Each is downloaded once, the first time it is shown, and
//! kept in the app's folder. None are part of the app.

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::Url;
use tokio::sync::Mutex;

/// The game's own pictures, and poe.ninja's of the same.
const HOSTS: [&str; 2] = ["web.poecdn.com", "assets.poe.ninja"];
/// How long to leave a picture alone that could not be had.
const RETRY: Duration = Duration::from_secs(5 * 60);
/// The largest are about 50 KB.
const MAX_SIZE: usize = 1024 * 1024;

pub fn is_allowed(address: &str) -> bool {
    let url = address.parse::<Url>().ok();
    url.is_some_and(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| HOSTS.contains(&h)))
}

/// `None` for anything that is not a picture.
fn mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("image/png");
    }
    let webp = bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP");
    webp.then_some("image/webp")
}

/// In the form a page can show without asking anybody.
fn shown(bytes: &[u8]) -> Option<String> {
    let data = BASE64_STANDARD.encode(bytes);
    Some(format!("data:{};base64,{data}", mime(bytes)?))
}

pub struct Pictures {
    folder: PathBuf,
    client: Option<reqwest::Client>,
    allowed: fn(&str) -> bool,
    /// When an address gave no picture. Held while downloading, so that no
    /// picture is asked for twice.
    failed: Mutex<HashMap<String, Instant>>,
}

impl Pictures {
    pub fn new(own: &Path, client: Option<reqwest::Client>) -> Self {
        Self {
            folder: own.join("pictures"),
            client,
            allowed: is_allowed,
            failed: Mutex::default(),
        }
    }

    fn file(&self, address: &str) -> PathBuf {
        let digest = Sha256::digest(address);
        let name: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        self.folder.join(name)
    }

    /// The picture if it was downloaded before.
    pub async fn kept(&self, address: &str) -> Option<String> {
        shown(&tokio::fs::read(self.file(address)).await.ok()?)
    }

    pub async fn get(&self, address: &str) -> Option<String> {
        if let Some(kept) = self.kept(address).await {
            return Some(kept);
        }
        if !(self.allowed)(address) {
            return None;
        }
        let mut failed = self.failed.lock().await;
        // Somebody else may have asked for it in the meantime.
        if let Some(kept) = self.kept(address).await {
            return Some(kept);
        }
        if failed.get(address).is_some_and(|at| at.elapsed() < RETRY) {
            return None;
        }
        let bytes = self.download(address).await;
        let Some(picture) = bytes.as_deref().and_then(shown) else {
            failed.insert(address.to_owned(), Instant::now());
            return None;
        };
        // A picture that cannot be kept can still be shown.
        if let Err(e) = self.keep(address, &bytes.unwrap_or_default()).await {
            crate::report::note(&format!("picture: {e}"));
        }
        Some(picture)
    }

    async fn download(&self, address: &str) -> Option<Vec<u8>> {
        let answer = self.client.as_ref()?.get(address).send().await.ok()?;
        let mut answer = answer.error_for_status().ok()?;
        let mut bytes = Vec::new();
        while let Some(part) = answer.chunk().await.ok()? {
            bytes.extend_from_slice(&part);
            if bytes.len() > MAX_SIZE {
                return None;
            }
        }
        Some(bytes)
    }

    async fn keep(&self, address: &str, bytes: &[u8]) -> std::io::Result<()> {
        tokio::fs::create_dir_all(&self.folder).await?;
        let file = self.file(address);
        // Written beside it first, so that no half picture stays.
        let new = file.with_extension("new");
        tokio::fs::write(&new, bytes).await?;
        tokio::fs::rename(&new, &file).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tauri::async_runtime::block_on;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

    #[test]
    fn only_the_two_picture_sites_are_asked() {
        assert!(is_allowed("https://web.poecdn.com/gen/image/a/b/c.png"));
        assert!(is_allowed("https://assets.poe.ninja/a.webp"));
        for other in [
            "http://web.poecdn.com/a.png",
            "https://web.poecdn.com.example.com/a.png",
            "https://example.com/web.poecdn.com",
            "file:///etc/passwd",
            "%NOT_FOUND%",
        ] {
            assert!(!is_allowed(other), "{other}");
        }
    }

    /// Answers every request with `body` and counts them.
    fn site(body: &'static [u8]) -> (String, Arc<AtomicU32>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/a.png", listener.local_addr().unwrap());
        let asked = Arc::new(AtomicU32::new(0));
        let count = asked.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let _ = stream.read(&mut [0; 4096]);
                count.fetch_add(1, Ordering::SeqCst);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
            }
        });
        (address, asked)
    }

    fn pictures(name: &str) -> Pictures {
        let folder = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut out = Pictures::new(&folder, crate::prices::client());
        out.allowed = |_| true;
        out
    }

    #[test]
    fn a_picture_is_downloaded_once_and_kept() {
        let (address, asked) = site(PNG);
        let first = pictures("picture-once");
        assert_eq!(block_on(first.kept(&address)), None);
        let got = block_on(first.get(&address)).unwrap();
        assert_eq!(got, "data:image/png;base64,iVBORw0KGgpyZXN0");
        // Also after the app was closed.
        let mut later = Pictures::new("nowhere".as_ref(), None);
        later.folder.clone_from(&first.folder);
        assert_eq!(block_on(later.kept(&address)), Some(got.clone()));
        assert_eq!(block_on(first.get(&address)), Some(got));
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        let _ = std::fs::remove_dir_all(&first.folder);
    }

    #[test]
    fn what_is_no_picture_is_neither_shown_nor_asked_for_again() {
        let (address, asked) = site(b"<html>");
        let pictures = pictures("picture-none");
        assert_eq!(block_on(pictures.get(&address)), None);
        assert_eq!(block_on(pictures.get(&address)), None);
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        assert!(!pictures.folder.exists());
    }

    /// `cargo test -p poe2-companion real_picture -- --ignored`
    #[test]
    #[ignore = "asks web.poecdn.com"]
    fn a_real_picture_arrives() {
        const RING: &str = "https://web.poecdn.com/gen/image/WzI1LDE0LHsiZiI6IjJESXRlbXMvUmluZ3MvQmFzZXR5cGVzL1J1YnlSaW5nIiwidyI6MSwiaCI6MSwic2NhbGUiOjEsInJlYWxtIjoicG9lMiJ9XQ/4f0e6f99c1/RubyRing.png";
        let mut pictures = pictures("picture-real");
        pictures.allowed = is_allowed;
        let got = block_on(pictures.get(RING)).unwrap();
        assert!(got.starts_with("data:image/png;base64,"));
        let _ = std::fs::remove_dir_all(&pictures.folder);
    }
}

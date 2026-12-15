//! Release assets from GitHub, over HTTPS with the system's certificate
//! checks: `WinHTTP` on Windows, `curl` elsewhere (which the install scripts
//! need anyway). Neither is ever told to skip them.

use crate::{
   cli::Channel,
   ops::Source,
};

const SITE: &str = "https://github.com/Comasss/ember/releases";

/// The releases at `EMBER_SITE`, a local server for testing, else GitHub.
pub struct Releases {
   site: String,
}

impl Releases {
   pub fn from_env() -> Result<Self, String> {
      let site = std::env::var("EMBER_SITE").unwrap_or_else(|_| SITE.to_owned());
      let site = site.trim_end_matches('/').to_owned();
      if site.starts_with("https://") || local(&site) {
         Ok(Self { site })
      } else {
         Err(format!("EMBER_SITE must be https:// or a localhost server, not {site}"))
      }
   }

   /// The latest release's `asset` on stable, the rolling `prerelease`
   /// release's on prerelease.
   pub fn url(&self, channel: Channel, asset: &str) -> String {
      match channel {
         Channel::Stable => format!("{}/latest/download/{asset}", self.site),
         Channel::Prerelease => format!("{}/download/prerelease/{asset}", self.site),
      }
   }
}

/// A plain-HTTP server on this computer, which only tests point at.
fn local(site: &str) -> bool {
   ["http://127.0.0.1", "http://localhost"].iter().any(|host| {
      site.strip_prefix(host).is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/']))
   })
}

impl Source for Releases {
   fn get(&self, channel: Channel, asset: &str) -> Result<Vec<u8>, String> {
      let url = self.url(channel, asset);
      get(&url).map_err(|err| format!("downloading {url}: {err}"))
   }
}

#[cfg(windows)]
fn get(url: &str) -> Result<Vec<u8>, String> {
   use std::sync::atomic::{
      AtomicU32,
      Ordering,
   };
   static NEXT: AtomicU32 = AtomicU32::new(0);
   let dest = std::env::temp_dir().join(format!(
      "ember-installer-{}-{}.part",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
   ));
   let result = ember_launcher::http::download(url, &dest, std::time::Duration::from_secs(300))
      .map_err(|err| err.to_string())
      .and_then(|()| std::fs::read(&dest).map_err(|err| err.to_string()));
   let _ = std::fs::remove_file(&dest);
   result
}

#[cfg(unix)]
fn get(url: &str) -> Result<Vec<u8>, String> {
   let proto = if url.starts_with("https://") { "=https" } else { "=http" };
   let out = std::process::Command::new("curl")
      .args(["-fsSL", "--retry", "2", "--max-time", "300", "--proto", proto])
      .args(["--proto-redir", "=https"])
      .arg(url)
      .stdin(std::process::Stdio::null())
      .output()
      .map_err(|err| format!("running curl: {err}"))?;
   if out.status.success() {
      Ok(out.stdout)
   } else {
      Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn names_each_channels_assets() {
      let releases = Releases { site: SITE.to_owned() };
      assert_eq!(
         releases.url(Channel::Stable, "SHA256SUMS"),
         "https://github.com/Comasss/ember/releases/latest/download/SHA256SUMS"
      );
      assert_eq!(
         releases.url(Channel::Prerelease, "ember-linux.sh"),
         "https://github.com/Comasss/ember/releases/download/prerelease/ember-linux.sh"
      );
   }

   #[test]
   fn allows_plain_http_only_on_this_computer() {
      assert!(local("http://127.0.0.1:8000"));
      assert!(local("http://localhost/releases"));
      assert!(!local("http://localhost.example.org"));
      assert!(!local("http://example.org"));
   }
}

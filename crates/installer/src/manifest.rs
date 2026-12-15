//! `install.json` in Ember's home: everything an install wrote outside it,
//! with a copy of what was there before, so uninstalling puts each path back
//! as it was.

use std::{
   fs,
   io,
   path::{
      Path,
      PathBuf,
   },
};

use serde::{
   Deserialize,
   Serialize,
};

use crate::cli::Channel;

pub const FILE: &str = "install.json";
/// Beside [`FILE`], what the install replaced, one copy per path.
pub const BACKUPS: &str = "install-backup";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
   /// The installer version that wrote it.
   pub installer: String,
   pub channel:   Channel,
   /// The Discord install picked, when the platform's launcher saves one.
   #[serde(default, skip_serializing_if = "Option::is_none")]
   pub discord:   Option<PathBuf>,
   pub entries:   Vec<Entry>,
   /// Keys under `HKEY_CURRENT_USER` the install created.
   #[serde(default, skip_serializing_if = "Vec::is_empty")]
   pub registry:  Vec<String>,
}

/// One path outside Ember's home that the install wrote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
   pub path:   PathBuf,
   /// The SHA-256 of the file the install left, none for a folder or link.
   #[serde(default, skip_serializing_if = "Option::is_none")]
   pub sha256: Option<String>,
   /// Its copy of what was there before, in [`BACKUPS`]; none when nothing
   /// was.
   #[serde(default, skip_serializing_if = "Option::is_none")]
   pub backup: Option<String>,
}

impl Manifest {
   /// The manifest in `home`, `None` when Ember is not installed there.
   pub fn load(home: &Path) -> io::Result<Option<Self>> {
      let text = match fs::read_to_string(home.join(FILE)) {
         Ok(text) => text,
         Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
         Err(err) => return Err(err),
      };
      serde_json::from_str(&text).map(Some).map_err(|err| {
         io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} is damaged: {err}", home.join(FILE).display()),
         )
      })
   }

   pub fn save(&self, home: &Path) -> io::Result<()> {
      let text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
      let fresh = home.join(format!("{FILE}.new"));
      fs::write(&fresh, text + "\n")?;
      fs::rename(&fresh, home.join(FILE))
   }

   pub fn entry(&self, path: &Path) -> Option<&Entry> {
      self.entries.iter().find(|entry| entry.path == path)
   }

   /// The entries whose path no longer holds what the install left.
   pub fn changed(&self) -> Vec<&Entry> {
      self
         .entries
         .iter()
         .filter(|entry| {
            entry.sha256.as_ref().map_or_else(
               || !exists(&entry.path),
               |hash| {
                  fs::read(&entry.path).map_or(true, |bytes| crate::sums::sha256(&bytes) != *hash)
               },
            )
         })
         .collect()
   }
}

/// Whether anything is at `path`, a dangling link included.
pub fn exists(path: &Path) -> bool {
   fs::symlink_metadata(path).is_ok()
}

/// Removes whatever is at `path`: a file, a link (never what it points at)
/// or a folder.
pub fn remove_any(path: &Path) -> io::Result<()> {
   match fs::symlink_metadata(path) {
      Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
      Err(err) => Err(err),
      Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
      // A link to a folder on Windows is removed as a folder.
      Ok(_) => fs::remove_file(path).or_else(|_| fs::remove_dir(path)),
   }
}

/// Copies `from` to `to`, a folder with everything in it and a link as the
/// link itself.
pub fn copy_any(from: &Path, to: &Path) -> io::Result<()> {
   let meta = fs::symlink_metadata(from)?;
   if let Some(parent) = to.parent() {
      fs::create_dir_all(parent)?;
   }
   if meta.is_symlink() {
      #[cfg(unix)]
      return std::os::unix::fs::symlink(fs::read_link(from)?, to);
   }
   if meta.is_dir() {
      fs::create_dir_all(to)?;
      for entry in fs::read_dir(from)? {
         let entry = entry?;
         copy_any(&entry.path(), &to.join(entry.file_name()))?;
      }
      return Ok(());
   }
   fs::copy(from, to).map(drop)
}

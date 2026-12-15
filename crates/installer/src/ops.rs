//! Install, repair and uninstall, the same on every OS: download and check
//! the platform's assets, copy every path the platform will write, let it
//! write, and record it all in the manifest that uninstalling undoes.

use std::{
   fs,
   path::{
      Path,
      PathBuf,
   },
};

use crate::{
   cli::{
      Channel,
      Code,
      Failure,
   },
   manifest::{
      self,
      Entry,
      Manifest,
   },
};

/// What differs between operating systems.
pub trait Platform {
   /// Ember's home, which holds the launcher, the loader, the plugins and
   /// the manifest.
   fn home(&self) -> PathBuf;
   /// The paths outside the home that [`Platform::apply`] may write, each
   /// copied first so uninstalling can put it back.
   fn tracked(&self) -> Vec<PathBuf>;
   /// The files in the home that are Ember's program rather than the
   /// user's data, removed even when data is kept.
   fn program_files(&self) -> &'static [&'static str];
   /// What Ember itself creates outside the home while it runs (a login
   /// item, its settings), removed on uninstall; with `keep_data`, only what
   /// would start the removed launcher.
   fn leftovers(&self, keep_data: bool) -> Vec<PathBuf>;
   /// The installer's own name in the home.
   fn installer_name(&self) -> &'static str;
   /// The Discord Phoenix installs found, for picking one.
   fn installs(&self) -> Vec<PathBuf>;
   /// The install to use: the one asked for, else one found. `None` when the
   /// platform's install script finds it itself.
   fn discord(&self, asked: Option<&Path>) -> Result<Option<PathBuf>, Failure>;
   /// The release assets [`Platform::apply`] needs.
   fn assets(&self) -> Vec<String>;
   /// Writes the install. Returns the registry keys it created.
   fn apply(&self, job: &Job<'_>) -> Result<Vec<String>, Failure>;
   /// Undoes what [`Platform::apply`] changed that no manifest entry covers,
   /// before the entries are put back.
   fn before_remove(&self, _manifest: &Manifest) {}
   fn remove_registry(&self, _keys: &[String]) {}
   /// Moves the running installer out of the home, where it would stop the
   /// home from being deleted.
   fn move_aside(&self, _me: &Path) {}
}

/// Where the release assets come from.
pub trait Source {
   fn get(&self, channel: Channel, asset: &str) -> Result<Vec<u8>, String>;
}

/// What [`Platform::apply`] installs.
pub struct Job<'a> {
   pub channel: Channel,
   pub discord: Option<&'a Path>,
   pub home:    &'a Path,
   pub assets:  &'a [(String, Vec<u8>)],
   pub log:     &'a dyn Fn(&str),
}

impl Job<'_> {
   /// A downloaded asset; every asset [`Platform::assets`] names is there.
   pub fn asset(&self, name: &str) -> &[u8] {
      self
         .assets
         .iter()
         .find(|(asset, _)| asset == name)
         .map_or(&[], |(_, bytes)| bytes)
   }
}

/// The install in `platform`'s home, if any.
pub fn status(platform: &dyn Platform) -> Result<Option<Manifest>, Failure> {
   Manifest::load(&platform.home()).map_err(Failure::from)
}

/// Downloads every asset and checks it against the release's `SHA256SUMS`.
fn download(
   platform: &dyn Platform,
   source: &dyn Source,
   channel: Channel,
   log: &dyn Fn(&str),
) -> Result<Vec<(String, Vec<u8>)>, Failure> {
   let failed = |err: String| Failure::new(Code::Download, err);
   let sums = source.get(channel, "SHA256SUMS").map_err(failed)?;
   let sums = String::from_utf8(sums).map_err(|_| failed("SHA256SUMS is not text".into()))?;
   platform
      .assets()
      .into_iter()
      .map(|asset| {
         log(&format!("Downloading {asset} from the {} channel", channel.name()));
         let bytes = source.get(channel, &asset).map_err(failed)?;
         crate::sums::verify(&sums, &asset, &bytes).map_err(failed)?;
         Ok((asset, bytes))
      })
      .collect()
}

/// The name of `path`'s copy in the backups: the same for the same path, so
/// an install that runs again finds the copy it made.
fn backup_name(path: &Path) -> String {
   crate::sums::sha256(path.as_os_str().as_encoded_bytes())[..16].to_owned()
}

/// Installs Ember, or updates the install there. `me` is the installer,
/// copied into the home for uninstalling later.
pub fn install(
   platform: &dyn Platform,
   source: &dyn Source,
   channel: Channel,
   asked: Option<&Path>,
   me: Option<&Path>,
   log: &dyn Fn(&str),
) -> Result<Manifest, Failure> {
   let home = platform.home();
   let previous = status(platform)?;
   let discord = platform.discord(asked)?;
   let assets = download(platform, source, channel, log)?;

   let had_home = manifest::exists(&home);
   let backups = home.join(manifest::BACKUPS);
   fs::create_dir_all(&backups)?;
   // What each tracked path held before Ember. A path an earlier install
   // wrote keeps that install's copy, never one of Ember's own files.
   let mut snapshot = Vec::new();
   for path in platform.tracked() {
      let backup = if let Some(entry) = previous.as_ref().and_then(|had| had.entry(&path)) {
         entry.backup.clone()
      } else if manifest::exists(&path) {
         let name = backup_name(&path);
         if !manifest::exists(&backups.join(&name)) {
            manifest::copy_any(&path, &backups.join(&name))?;
         }
         Some(name)
      } else {
         None
      };
      snapshot.push((path, backup));
   }

   let job = Job { channel, discord: discord.as_deref(), home: &home, assets: &assets, log };
   let registry = match platform.apply(&job) {
      Ok(registry) => registry,
      Err(failure) => {
         if previous.is_none() {
            log("Putting back what the install changed");
            restore(&snapshot, &backups, log);
            if !had_home {
               let _ = fs::remove_dir_all(&home);
            }
         }
         return Err(failure);
      },
   };

   if let Some(me) = me {
      let copy = home.join(platform.installer_name());
      if !same_file(me, &copy) {
         let fresh = home.join(format!("{}.new", platform.installer_name()));
         fs::copy(me, &fresh).and_then(|_| fs::rename(&fresh, &copy)).map_err(|err| {
            Failure::failed(format!("copying the installer to {}: {err}", copy.display()))
         })?;
      }
   }

   let mut entries = Vec::new();
   for (path, backup) in snapshot {
      let sha256 = fs::read(&path).ok().map(|bytes| crate::sums::sha256(&bytes));
      if manifest::exists(&path) || backup.is_some() {
         entries.push(Entry { path, sha256, backup });
      }
   }
   let mut keys = previous.map(|had| had.registry).unwrap_or_default();
   for key in registry {
      if !keys.contains(&key) {
         keys.push(key);
      }
   }
   let manifest = Manifest {
      installer: env!("CARGO_PKG_VERSION").to_owned(),
      channel,
      discord,
      entries,
      registry: keys,
   };
   manifest.save(&home)?;
   log("Ember is installed");
   Ok(manifest)
}

/// Installs again from the saved channel and Discord, after reporting what
/// no longer matches.
pub fn repair(
   platform: &dyn Platform,
   source: &dyn Source,
   me: Option<&Path>,
   log: &dyn Fn(&str),
) -> Result<Manifest, Failure> {
   let Some(had) = status(platform)? else {
      return Err(Failure::new(Code::NotInstalled, "Ember is not installed"));
   };
   for entry in had.changed() {
      log(&format!("{} changed since the install", entry.path.display()));
   }
   install(platform, source, had.channel, had.discord.as_deref(), me, log)
}

/// Removes each path the manifest names and puts back what was there.
/// Errors are reported once every step ran.
fn restore(
   entries: &[(PathBuf, Option<String>)],
   backups: &Path,
   log: &dyn Fn(&str),
) -> Vec<String> {
   let mut errors = Vec::new();
   for (path, backup) in entries.iter().rev() {
      if let Err(err) = manifest::remove_any(path) {
         errors.push(format!("removing {}: {err}", path.display()));
         continue;
      }
      if let Some(name) = backup {
         log(&format!("Putting back {}", path.display()));
         if let Err(err) = manifest::copy_any(&backups.join(name), path) {
            errors.push(format!("putting back {}: {err}", path.display()));
         }
      }
   }
   errors
}

/// Uninstalls Ember. With `keep_data`, the plugins and settings in the
/// home stay for a later install.
pub fn uninstall(
   platform: &dyn Platform,
   keep_data: bool,
   me: Option<&Path>,
   log: &dyn Fn(&str),
) -> Result<(), Failure> {
   let home = platform.home();
   let Some(manifest) = status(platform)? else {
      return Err(Failure::new(Code::NotInstalled, "Ember is not installed"));
   };
   platform.before_remove(&manifest);
   let entries: Vec<_> =
      manifest.entries.iter().map(|entry| (entry.path.clone(), entry.backup.clone())).collect();
   let mut errors = restore(&entries, &home.join(manifest::BACKUPS), log);
   platform.remove_registry(&manifest.registry);
   for path in platform.leftovers(keep_data) {
      if let Err(err) = manifest::remove_any(&path) {
         errors.push(format!("removing {}: {err}", path.display()));
      }
   }
   if let Some(me) = me.filter(|me| me.starts_with(&home)) {
      platform.move_aside(me);
   }
   let mut gone: Vec<PathBuf> = vec![home.join(manifest::FILE), home.join(manifest::BACKUPS)];
   if keep_data {
      gone.extend(platform.program_files().iter().map(|file| home.join(file)));
   } else {
      gone = vec![home];
   }
   for path in gone {
      if let Err(err) = manifest::remove_any(&path) {
         errors.push(format!("removing {}: {err}", path.display()));
      }
   }
   if errors.is_empty() {
      log(if keep_data {
         "Ember is uninstalled. Your plugins and settings are kept."
      } else {
         "Ember is uninstalled. Discord itself was not changed."
      });
      Ok(())
   } else {
      Err(Failure::failed(errors.join("\n")))
   }
}

fn same_file(left: &Path, right: &Path) -> bool {
   match (left.canonicalize(), right.canonicalize()) {
      (Ok(left), Ok(right)) => left == right,
      _ => false,
   }
}

#[cfg(test)]
mod tests {
   use std::{
      cell::Cell,
      collections::BTreeMap,
      sync::atomic::{
         AtomicU32,
         Ordering,
      },
   };

   use super::*;

   /// A folder under the system's temp folder, deleted when dropped.
   struct Scratch(PathBuf);

   impl Scratch {
      fn new() -> Self {
         static NEXT: AtomicU32 = AtomicU32::new(0);
         let dir = std::env::temp_dir().join(format!(
            "ember-installer-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
         ));
         let _ = fs::remove_dir_all(&dir);
         fs::create_dir_all(&dir).unwrap();
         Self(dir)
      }
   }

   impl Drop for Scratch {
      fn drop(&mut self) {
         let _ = fs::remove_dir_all(&self.0);
      }
   }

   /// Every file and folder under `root`, with each file's bytes.
   fn tree(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
      fn walk(root: &Path, dir: &Path, into: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
         for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let rel = path.strip_prefix(root).unwrap().to_owned();
            if path.is_dir() {
               into.insert(rel, None);
               walk(root, &path, into);
            } else {
               into.insert(rel, Some(fs::read(&path).unwrap()));
            }
         }
      }
      let mut into = BTreeMap::new();
      walk(root, root, &mut into);
      into
   }

   /// A platform whose home and outside paths are all under one folder.
   struct Fake {
      root: PathBuf,
      fail: Cell<bool>,
   }

   impl Fake {
      fn new(root: &Path) -> Self {
         Self { root: root.to_owned(), fail: Cell::new(false) }
      }

      fn out(&self, name: &str) -> PathBuf {
         self.root.join("out").join(name)
      }
   }

   impl Platform for Fake {
      fn home(&self) -> PathBuf {
         self.root.join("home")
      }

      fn tracked(&self) -> Vec<PathBuf> {
         vec![self.out("Ember.lnk"), self.out("discord.desktop"), self.out("Ember.app")]
      }

      fn program_files(&self) -> &'static [&'static str] {
         &["launcher", "ember-installer"]
      }

      fn leftovers(&self, keep_data: bool) -> Vec<PathBuf> {
         let mut paths = vec![self.out("autostart.desktop")];
         if !keep_data {
            paths.push(self.out("settings"));
         }
         paths
      }

      fn installer_name(&self) -> &'static str {
         "ember-installer"
      }

      fn installs(&self) -> Vec<PathBuf> {
         vec![self.root.join("discord")]
      }

      fn discord(&self, asked: Option<&Path>) -> Result<Option<PathBuf>, Failure> {
         match asked {
            Some(path) if !path.exists() => Err(Failure::new(Code::NoDiscord, "no Discord")),
            Some(path) => Ok(Some(path.to_owned())),
            None => Ok(Some(self.root.join("discord"))),
         }
      }

      fn assets(&self) -> Vec<String> {
         vec!["launcher".into()]
      }

      fn apply(&self, job: &Job<'_>) -> Result<Vec<String>, Failure> {
         fs::write(job.home.join("launcher"), job.asset("launcher"))?;
         fs::create_dir_all(self.out("Ember.app/Contents"))?;
         fs::write(self.out("Ember.app/Contents/ember"), b"bundle")?;
         fs::write(self.out("Ember.lnk"), b"ember shortcut")?;
         if self.fail.get() {
            return Err(Failure::failed("apply failed"));
         }
         fs::write(self.out("discord.desktop"), b"[Desktop Entry]\nExec=ember\n")?;
         Ok(vec!["Uninstall\\Ember".into()])
      }
   }

   struct Release {
      launcher: Vec<u8>,
      corrupt:  bool,
   }

   impl Source for Release {
      fn get(&self, _channel: Channel, asset: &str) -> Result<Vec<u8>, String> {
         match asset {
            "SHA256SUMS" => {
               Ok(format!("{}  launcher\n", crate::sums::sha256(&self.launcher)).into_bytes())
            },
            "launcher" if self.corrupt => Ok(b"tampered".to_vec()),
            "launcher" => Ok(self.launcher.clone()),
            _ => Err(format!("no asset {asset}")),
         }
      }
   }

   fn release() -> Release {
      Release { launcher: b"launcher v1".to_vec(), corrupt: false }
   }

   /// A computer with Discord, someone else's `discord.desktop` and an old
   /// `Ember.app` folder, but no Ember.
   fn computer() -> (Scratch, Fake) {
      let scratch = Scratch::new();
      let fake = Fake::new(&scratch.0);
      fs::create_dir_all(scratch.0.join("discord")).unwrap();
      fs::create_dir_all(fake.out("Ember.app/Contents")).unwrap();
      fs::write(fake.out("Ember.app/Contents/old"), b"old bundle").unwrap();
      fs::write(fake.out("discord.desktop"), b"[Desktop Entry]\nExec=discord\n").unwrap();
      (scratch, fake)
   }

   fn quiet(_: &str) {}

   #[test]
   fn uninstall_puts_back_exactly_what_install_found() {
      let (scratch, fake) = computer();
      let before = tree(&scratch.0);
      let me = scratch.0.join("discord").join("..").join("installer-download");
      fs::write(&me, b"installer").unwrap();
      let before_with_me = tree(&scratch.0);

      let manifest = install(&fake, &release(), Channel::Prerelease, None, Some(&me), &quiet)
         .unwrap();
      assert_eq!(fs::read(fake.home().join("launcher")).unwrap(), b"launcher v1");
      assert_eq!(fs::read(fake.home().join("ember-installer")).unwrap(), b"installer");
      assert_eq!(manifest.channel, Channel::Prerelease);
      assert_eq!(manifest.registry, ["Uninstall\\Ember"]);
      assert_eq!(manifest.entries.len(), 3);
      assert!(manifest.changed().is_empty());
      assert_eq!(Manifest::load(&fake.home()).unwrap().unwrap(), manifest);
      // Ember at work: a plugin, a login item and its settings.
      fs::create_dir_all(fake.home().join("plugins")).unwrap();
      fs::write(fake.home().join("plugins/a.wasm"), b"plugin").unwrap();
      fs::write(fake.out("autostart.desktop"), b"login").unwrap();
      fs::create_dir_all(fake.out("settings")).unwrap();

      uninstall(&fake, false, None, &quiet).unwrap();
      assert_eq!(tree(&scratch.0), before_with_me);
      fs::remove_file(&me).unwrap();
      assert_eq!(tree(&scratch.0), before);
   }

   #[test]
   fn keeping_data_removes_only_the_program() {
      let (scratch, fake) = computer();
      install(&fake, &release(), Channel::Stable, None, None, &quiet).unwrap();
      fs::create_dir_all(fake.home().join("plugins")).unwrap();
      fs::write(fake.home().join("plugins/a.wasm"), b"plugin").unwrap();
      fs::write(fake.home().join("launcher.conf"), b"channel=stable\n").unwrap();
      fs::create_dir_all(fake.out("settings")).unwrap();
      uninstall(&fake, true, None, &quiet).unwrap();
      let left = tree(&fake.home());
      assert_eq!(left.keys().collect::<Vec<_>>(), [
         Path::new("launcher.conf"),
         Path::new("plugins"),
         Path::new("plugins/a.wasm"),
      ]);
      assert!(fake.out("settings").exists());
      let theirs = fs::read(fake.out("discord.desktop")).unwrap();
      assert_eq!(theirs, b"[Desktop Entry]\nExec=discord\n");
      assert!(Manifest::load(&fake.home()).unwrap().is_none());
      drop(scratch);
   }

   #[test]
   fn reinstalling_keeps_the_first_copy() {
      let (scratch, fake) = computer();
      let before = tree(&scratch.0);
      install(&fake, &release(), Channel::Stable, None, None, &quiet).unwrap();
      install(&fake, &release(), Channel::Prerelease, None, None, &quiet).unwrap();
      fs::remove_file(fake.out("Ember.lnk")).unwrap();
      let messages = std::cell::RefCell::new(Vec::new());
      let manifest =
         repair(&fake, &release(), None, &|line| messages.borrow_mut().push(line.to_owned()))
            .unwrap();
      assert_eq!(manifest.channel, Channel::Prerelease);
      assert!(messages.borrow().iter().any(|line| line.contains("Ember.lnk changed")));
      assert!(fake.out("Ember.lnk").exists());
      uninstall(&fake, false, None, &quiet).unwrap();
      assert_eq!(tree(&scratch.0), before);
   }

   #[test]
   fn a_bad_download_changes_nothing() {
      let (scratch, fake) = computer();
      let before = tree(&scratch.0);
      let release = Release { corrupt: true, ..release() };
      let failure = install(&fake, &release, Channel::Stable, None, None, &quiet).unwrap_err();
      assert_eq!(failure.code, Code::Download);
      assert!(failure.message.contains("SHA-256"), "{}", failure.message);
      assert_eq!(tree(&scratch.0), before);
   }

   #[test]
   fn a_failed_install_is_rolled_back() {
      let (scratch, fake) = computer();
      let before = tree(&scratch.0);
      fake.fail.set(true);
      let failure = install(&fake, &release(), Channel::Stable, None, None, &quiet).unwrap_err();
      assert_eq!(failure.message, "apply failed");
      assert_eq!(tree(&scratch.0), before);
   }

   #[test]
   fn reports_what_is_missing() {
      let (scratch, fake) = computer();
      let missing = scratch.0.join("nowhere");
      let failure =
         install(&fake, &release(), Channel::Stable, Some(&missing), None, &quiet).unwrap_err();
      assert_eq!(failure.code, Code::NoDiscord);
      assert_eq!(uninstall(&fake, false, None, &quiet).unwrap_err().code, Code::NotInstalled);
      assert_eq!(repair(&fake, &release(), None, &quiet).unwrap_err().code, Code::NotInstalled);
      fs::create_dir_all(fake.home()).unwrap();
      fs::write(fake.home().join(manifest::FILE), b"{").unwrap();
      assert!(status(&fake).unwrap_err().message.contains("damaged"));
   }
}

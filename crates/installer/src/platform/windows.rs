//! Windows: `ember.exe` in `%LOCALAPPDATA%\Ember`, which starts Discord with
//! the loader, its Start Menu and Desktop shortcuts, and an entry in
//! Settings' installed apps, all for the current user only.

use std::{
   env,
   ffi::{
      OsStr,
      c_void,
   },
   fs,
   io,
   os::windows::ffi::OsStrExt as _,
   path::{
      Path,
      PathBuf,
   },
   ptr,
};

use ember_launcher::{
   discord,
   shortcuts,
};

use crate::{
   cli::{
      Channel,
      Code,
      Failure,
   },
   manifest::Manifest,
   ops::{
      Job,
      Platform,
   },
};

const LAUNCHER_ASSET: &str = if cfg!(target_arch = "aarch64") {
   "ember-windows-aarch64.exe"
} else {
   "ember-windows-x86_64.exe"
};
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Ember";
/// Where Ember's "start with Windows" setting adds itself.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// `HKEY_CURRENT_USER`, a sign-extended predefined handle.
const HKEY_CURRENT_USER: isize = 0x8000_0001_u32.cast_signed() as isize;
const KEY_WRITE: u32 = 0x0002_0006;
const REG_SZ: u32 = 1;
const REG_DWORD: u32 = 4;

#[link(name = "advapi32")]
unsafe extern "system" {
   fn RegCreateKeyExW(
      key: isize,
      subkey: *const u16,
      reserved: u32,
      class: *const u16,
      options: u32,
      access: u32,
      security: *const c_void,
      result: *mut isize,
      disposition: *mut u32,
   ) -> i32;
   fn RegSetValueExW(
      key: isize,
      name: *const u16,
      reserved: u32,
      kind: u32,
      data: *const u8,
      size: u32,
   ) -> i32;
   fn RegCloseKey(key: isize) -> i32;
   fn RegDeleteTreeW(key: isize, subkey: *const u16) -> i32;
   fn RegDeleteKeyValueW(key: isize, subkey: *const u16, value: *const u16) -> i32;
}

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
   text.as_ref().encode_wide().chain([0]).collect()
}

pub struct Windows {
   local: PathBuf,
}

impl Windows {
   pub fn new() -> Result<Self, Failure> {
      let local = env::var_os("LOCALAPPDATA")
         .filter(|dir| !dir.is_empty())
         .map(PathBuf::from)
         .ok_or_else(|| {
            Failure::failed("Windows didn't say where AppData is (LOCALAPPDATA is unset)")
         })?;
      Ok(Self { local })
   }

   fn launcher(&self) -> PathBuf {
      self.home().join("ember.exe")
   }
}

/// `conf` with its `channel=` lines replaced by one for `channel`, as the
/// launcher saves it.
fn with_channel(conf: &str, channel: Channel) -> String {
   let mut text: String = conf
      .lines()
      .filter(|line| line.split_once('=').is_none_or(|(key, _)| key.trim() != "channel"))
      .flat_map(|line| [line, "\n"])
      .collect();
   text.push_str("channel=");
   text.push_str(channel.name());
   text.push('\n');
   text
}

/// Writes `bytes` to `path` through a fresh file, so a failure leaves the old
/// one.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
   let mut fresh = path.as_os_str().to_owned();
   fresh.push(".installer.new");
   fs::write(&fresh, bytes)?;
   fs::rename(&fresh, path).inspect_err(|_| {
      let _ = fs::remove_file(&fresh);
   })
}

/// A key under `HKEY_CURRENT_USER`, created if missing.
struct Key(isize);

impl Key {
   fn create(path: &str) -> Result<Self, Failure> {
      let mut key = 0;
      let path = wide(path);
      // SAFETY: `path` is NUL-terminated and `key` is written on success only.
      let status = unsafe {
         RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            ptr::null(),
            0,
            KEY_WRITE,
            ptr::null(),
            &raw mut key,
            ptr::null_mut(),
         )
      };
      if status == 0 {
         Ok(Self(key))
      } else {
         Err(Failure::failed(format!("creating the registry key failed ({status})")))
      }
   }

   fn set(&self, name: &str, kind: u32, data: &[u8]) -> Result<(), Failure> {
      let name = wide(name);
      let size = u32::try_from(data.len()).map_err(|_| Failure::failed("registry value too long"))?;
      // SAFETY: an open key, a NUL-terminated name, and `size` bytes of data.
      let status = unsafe { RegSetValueExW(self.0, name.as_ptr(), 0, kind, data.as_ptr(), size) };
      if status == 0 {
         Ok(())
      } else {
         Err(Failure::failed(format!("writing the registry value failed ({status})")))
      }
   }

   fn text(&self, name: &str, value: impl AsRef<OsStr>) -> Result<(), Failure> {
      let data: Vec<u8> = wide(value).iter().flat_map(|unit| unit.to_le_bytes()).collect();
      self.set(name, REG_SZ, &data)
   }

   fn number(&self, name: &str, value: u32) -> Result<(), Failure> {
      self.set(name, REG_DWORD, &value.to_le_bytes())
   }
}

impl Drop for Key {
   fn drop(&mut self) {
      // SAFETY: opened by `create`, closed once.
      unsafe { RegCloseKey(self.0) };
   }
}

impl Platform for Windows {
   fn home(&self) -> PathBuf {
      self.local.join("Ember")
   }

   fn tracked(&self) -> Vec<PathBuf> {
      shortcuts::ember_links().map(Vec::from).unwrap_or_default()
   }

   fn program_files(&self) -> &'static [&'static str] {
      &[
         "ember.exe",
         "ember.exe.old",
         "phoenix.dll",
         "version.txt",
         "discord",
         "ember-installer.exe",
      ]
   }

   fn leftovers(&self, _keep_data: bool) -> Vec<PathBuf> {
      Vec::new()
   }

   fn installer_name(&self) -> &'static str {
      "ember-installer.exe"
   }

   fn installs(&self) -> Vec<PathBuf> {
      discord::installs(&self.local)
   }

   fn discord(&self, asked: Option<&Path>) -> Result<Option<PathBuf>, Failure> {
      if let Some(dir) = asked {
         return discord::app_in(dir).map(Some).ok_or_else(|| {
            let message = format!("There is no Discord Phoenix in {}", dir.display());
            Failure::new(Code::NoDiscord, message)
         });
      }
      let mut found = self.installs();
      match found.len() {
         0 => Err(Failure::new(
            Code::NoDiscord,
            "No Discord Phoenix install was found. Install Discord Phoenix, or name its folder \
             with --discord.",
         )),
         1 => Ok(found.pop()),
         _ => {
            let list: Vec<String> =
               found.iter().map(|app| format!("  {}", app.display())).collect();
            Err(Failure::new(
               Code::Usage,
               format!(
                  "Found several Discord Phoenix installs. Pick one with --discord:\n{}",
                  list.join("\n")
               ),
            ))
         },
      }
   }

   fn assets(&self) -> Vec<String> {
      vec![LAUNCHER_ASSET.to_owned()]
   }

   fn apply(&self, job: &Job<'_>) -> Result<Vec<String>, Failure> {
      let app = job.discord.ok_or_else(|| Failure::new(Code::NoDiscord, "no Discord picked"))?;
      let launcher = self.launcher();
      (job.log)(&format!("Writing {}", launcher.display()));
      replace(&launcher, job.asset(LAUNCHER_ASSET)).map_err(|err| {
         Failure::failed(format!(
            "writing {}: {err}. Quit Discord and Ember, then try again.",
            launcher.display()
         ))
      })?;
      // What the launcher reads on every start: the Discord to run and the
      // channel to update from.
      let saved = discord::saved_path(app);
      fs::write(job.home.join("discord.txt"), saved.as_os_str().as_encoded_bytes())?;
      let conf = job.home.join("launcher.conf");
      let had = fs::read_to_string(&conf).unwrap_or_default();
      fs::write(&conf, with_channel(&had, job.channel))?;

      (job.log)("Adding the Start Menu and Desktop shortcuts");
      shortcuts::sync(app, &launcher, false)
         .map_err(|err| Failure::failed(format!("adding the shortcuts: {err}")))?;
      // Discord's own shortcuts start Ember too. The launcher routes them
      // again on every start, and uninstalling points them back.
      let _ = shortcuts::route(app, &launcher);

      (job.log)("Adding Ember to Settings' installed apps");
      let key = Key::create(UNINSTALL_KEY)?;
      let installer = job.home.join(self.installer_name());
      let quoted = format!("\"{}\"", installer.display());
      key.text("DisplayName", "Ember")?;
      key.text("DisplayVersion", env!("CARGO_PKG_VERSION"))?;
      key.text("Publisher", "Ember contributors")?;
      key.text("URLInfoAbout", "https://github.com/Comasss/ember")?;
      key.text("DisplayIcon", &launcher)?;
      key.text("InstallLocation", job.home)?;
      key.text("UninstallString", format!("{quoted} --uninstall"))?;
      key.text("QuietUninstallString", format!("{quoted} --uninstall --yes"))?;
      key.text("ModifyPath", &quoted)?;
      key.number("NoRepair", 1)?;
      Ok(vec![UNINSTALL_KEY.to_owned()])
   }

   fn before_remove(&self, manifest: &Manifest) {
      // Removes Ember's shortcuts and points Discord's back at Discord.
      let app = manifest.discord.clone().unwrap_or_else(|| self.local.join(r"DiscordPhoenix\app"));
      let _ = shortcuts::sync(&app, &self.launcher(), true);
      let (run, name) = (wide(RUN_KEY), wide("Ember"));
      // SAFETY: both strings are NUL-terminated. A value that isn't there is
      // not an error worth reporting.
      unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), name.as_ptr()) };
   }

   fn remove_registry(&self, keys: &[String]) {
      for key in keys {
         let key = wide(key);
         // SAFETY: a NUL-terminated path under `HKEY_CURRENT_USER`.
         unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr()) };
      }
   }

   fn move_aside(&self, me: &Path) {
      // A running program can't be deleted, but it can be moved. The temp
      // folder is on the same drive as AppData unless someone moved it.
      let aside = env::temp_dir().join(format!("ember-installer-{}.exe", std::process::id()));
      let _ = fs::rename(me, aside);
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn saves_the_channel_like_the_launcher() {
      assert_eq!(with_channel("", Channel::Stable), "channel=stable\n");
      assert_eq!(
         with_channel("theme=dark\nchannel = stable\nx=1", Channel::Prerelease),
         "theme=dark\nx=1\nchannel=prerelease\n"
      );
   }

   #[test]
   #[ignore = "writes to HKEY_CURRENT_USER, so only CI runs it (--include-ignored)"]
   fn writes_and_removes_a_registry_key() {
      let path = format!(r"Software\Ember installer test {}", std::process::id());
      let key = Key::create(&path).unwrap();
      key.text("DisplayName", "Ember").unwrap();
      key.number("NoRepair", 1).unwrap();
      drop(key);
      let platform = Windows { local: env::temp_dir() };
      platform.remove_registry(std::slice::from_ref(&path));
      let wide_path = wide(&path);
      // SAFETY: a NUL-terminated path; the key is gone, so this fails.
      let status = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide_path.as_ptr()) };
      assert_eq!(status, 2, "the key should be gone (ERROR_FILE_NOT_FOUND)");
   }
}

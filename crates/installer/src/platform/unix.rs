//! Linux and macOS, where the release's `ember-linux.sh` and `ember-macos.sh`
//! do the install: on Linux an `LD_PRELOAD` launcher and desktop entries, on
//! macOS an ad hoc signed `Ember.app` in `~/Applications`. The installer
//! checks the script's SHA-256, copies every path it writes first, and runs
//! it.

use std::{
   env,
   fs,
   io::{
      BufRead as _,
      BufReader,
   },
   os::unix::fs::PermissionsExt as _,
   path::{
      Path,
      PathBuf,
   },
   process::{
      Command,
      Stdio,
   },
};

use crate::{
   cli::{
      Code,
      Failure,
   },
   ops::{
      Job,
      Platform,
   },
};

pub struct Unix {
   /// The user's home folder.
   user: PathBuf,
   macos: bool,
}

impl Unix {
   pub fn new() -> Result<Self, Failure> {
      let user = env::var_os("HOME")
         .filter(|home| !home.is_empty())
         .map(PathBuf::from)
         .ok_or_else(|| Failure::failed("HOME is unset, so there is nowhere to install Ember"))?;
      Ok(Self { user, macos: cfg!(target_os = "macos") })
   }

   /// `$XDG_DATA_HOME`, else `~/.local/share`.
   fn data(&self) -> PathBuf {
      xdg("XDG_DATA_HOME").unwrap_or_else(|| self.user.join(".local/share"))
   }

   const fn script(&self) -> &'static str {
      if self.macos { "ember-macos.sh" } else { "ember-linux.sh" }
   }
}

fn xdg(var: &str) -> Option<PathBuf> {
   env::var_os(var).filter(|dir| !dir.is_empty()).map(PathBuf::from)
}

impl Platform for Unix {
   fn home(&self) -> PathBuf {
      if self.macos {
         self.user.join("Library/Application Support/Ember")
      } else {
         self.data().join("ember")
      }
   }

   fn tracked(&self) -> Vec<PathBuf> {
      if self.macos {
         // The script removes an Ember.app in the other location.
         vec![self.user.join("Applications/Ember.app"), PathBuf::from("/Applications/Ember.app")]
      } else {
         let apps = self.data().join("applications");
         vec![
            self.user.join(".local/bin/ember"),
            apps.join("com.discord.libdiscord.desktop"),
            apps.join("ember.desktop"),
            self.data().join("icons/hicolor/scalable/apps/tools.ember.Ember.svg"),
         ]
      }
   }

   fn program_files(&self) -> &'static [&'static str] {
      if self.macos {
         &["libphoenix.dylib", "version", "installer.crc", "Ember.icns", "ember-installer"]
      } else {
         &["ember", "ember.new", "libphoenix.so", "version", "installer.crc", "ember-installer"]
      }
   }

   fn leftovers(&self, keep_data: bool) -> Vec<PathBuf> {
      if self.macos {
         // The login item Ember's settings add.
         return vec![self.user.join("Library/LaunchAgents/tools.ember.launcher.plist")];
      }
      let config = xdg("XDG_CONFIG_HOME").unwrap_or_else(|| self.user.join(".config"));
      let mut paths = vec![config.join("autostart/ember.desktop")];
      if !keep_data {
         // The launcher's settings, beside Discord's data.
         let discord =
            xdg("LIBDISCORD_DATA_DIR").unwrap_or_else(|| self.data().join("discord-phoenix"));
         paths.push(discord.join("ember"));
      }
      paths
   }

   fn installer_name(&self) -> &'static str {
      "ember-installer"
   }

   fn installs(&self) -> Vec<PathBuf> {
      // The script looks in more places than this would.
      Vec::new()
   }

   fn discord(&self, asked: Option<&Path>) -> Result<Option<PathBuf>, Failure> {
      match asked {
         Some(path) if !path.exists() => Err(Failure::new(
            Code::NoDiscord,
            format!("There is no Discord Phoenix at {}", path.display()),
         )),
         asked => Ok(asked.map(Path::to_owned)),
      }
   }

   fn assets(&self) -> Vec<String> {
      vec![self.script().to_owned()]
   }

   fn apply(&self, job: &Job<'_>) -> Result<Vec<String>, Failure> {
      let script = job.home.join(".install.sh");
      fs::write(&script, job.asset(self.script()))?;
      fs::set_permissions(&script, fs::Permissions::from_mode(0o700))?;
      let mut command = Command::new("/bin/sh");
      command.arg(&script).args(["--channel", job.channel.name()]);
      if let Some(discord) = job.discord {
         command.arg(discord);
      }
      if self.macos {
         command.env("EMBER_USER_APPLICATIONS", "1");
      }
      (job.log)(&format!("Running {}", self.script()));
      let mut child = command
         .stdin(Stdio::null())
         .stdout(Stdio::piped())
         .stderr(Stdio::piped())
         .spawn()
         .map_err(|err| Failure::failed(format!("starting /bin/sh: {err}")))?;
      // Read on its own thread, so a full stderr pipe never stalls the
      // script while stdout is read.
      let stderr = child.stderr.take();
      let errors = std::thread::spawn(move || {
         stderr.map_or_else(Vec::new, |err| {
            BufReader::new(err).lines().map_while(Result::ok).collect::<Vec<_>>()
         })
      });
      if let Some(out) = child.stdout.take() {
         for line in BufReader::new(out).lines().map_while(Result::ok) {
            (job.log)(&line);
         }
      }
      let errors = errors.join().unwrap_or_default();
      for line in &errors {
         (job.log)(line);
      }
      let last = errors
         .iter()
         .rev()
         .find(|line| !line.trim().is_empty())
         .cloned()
         .unwrap_or_default();
      let status = child.wait()?;
      let _ = fs::remove_file(&script);
      match status.code() {
         Some(0) => Ok(Vec::new()),
         Some(3) => Err(Failure::new(Code::NoDiscord, last)),
         _ => Err(Failure::failed(format!("{} failed: {last}", self.script()))),
      }
   }
}

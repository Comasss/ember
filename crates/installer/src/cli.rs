//! The command line: what to do, and the exit code that says how it went.

use std::{
   ffi::OsString,
   path::PathBuf,
};

pub const USAGE: &str = "\
Installs Ember for Discord Phoenix. Without an action it opens a window.

Usage: ember-installer [--install | --uninstall | --repair] [options]

Actions:
  --install            Install Ember, or update it in place
  --uninstall          Remove Ember and put back what it replaced
  --repair             Install again with the saved Discord and channel

Options:
  --discord <path>     The Discord Phoenix install to use
  --channel <name>     stable (the default) or prerelease
  --keep-data          With --uninstall, keep plugins and settings
  --yes                Don't ask before changing anything
  --help               Show this and exit
  --version            Show the installer's version and exit

Exit codes:
  0  Done
  1  Failed; the message says why
  2  The command line is wrong
  3  No Discord Phoenix install was found, or --discord names none
  4  A download failed or did not match its SHA-256
  5  Ember is not installed (for --uninstall and --repair)
  6  Cancelled at the question, or asked with no terminal and no --yes
";

/// How a run ended, as the process exit code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Code {
   Done         = 0,
   Failed       = 1,
   Usage        = 2,
   NoDiscord    = 3,
   Download     = 4,
   NotInstalled = 5,
   Cancelled    = 6,
}

/// A run that stopped, with what to tell the user.
#[derive(Debug, PartialEq, Eq)]
pub struct Failure {
   pub code:    Code,
   pub message: String,
}

impl Failure {
   pub fn new(code: Code, message: impl Into<String>) -> Self {
      Self { code, message: message.into() }
   }

   pub fn failed(message: impl Into<String>) -> Self {
      Self::new(Code::Failed, message)
   }
}

impl From<std::io::Error> for Failure {
   fn from(err: std::io::Error) -> Self {
      Self::failed(err.to_string())
   }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
   Install,
   Uninstall,
   Repair,
}

/// Where Ember updates from: the latest GitHub release, or the rolling
/// `prerelease` one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
   #[default]
   Stable,
   Prerelease,
}

impl Channel {
   pub const ALL: [Self; 2] = [Self::Stable, Self::Prerelease];

   pub const fn name(self) -> &'static str {
      match self {
         Self::Stable => "stable",
         Self::Prerelease => "prerelease",
      }
   }

   pub fn parse(name: &str) -> Option<Self> {
      Self::ALL.into_iter().find(|channel| channel.name() == name)
   }
}

#[derive(Debug, Default, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "one for each flag on the command line")]
pub struct Args {
   pub action:    Option<Action>,
   pub discord:   Option<PathBuf>,
   pub channel:   Option<Channel>,
   pub keep_data: bool,
   pub yes:       bool,
   pub help:      bool,
   pub version:   bool,
}

/// The arguments after the program name.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Args, Failure> {
   let usage = |message: String| Failure::new(Code::Usage, message);
   let mut parsed = Args::default();
   let mut args = args.into_iter();
   while let Some(arg) = args.next() {
      let text = arg.to_string_lossy();
      let (flag, inline) = match text.split_once('=') {
         Some((flag, value)) if flag.starts_with("--") => (flag.to_owned(), Some(value.to_owned())),
         _ => (text.into_owned(), None),
      };
      let mut value = |name: &str| -> Result<OsString, Failure> {
         let value = match &inline {
            Some(value) => OsString::from(value),
            None => args.next().ok_or_else(|| usage(format!("{name} needs a value")))?,
         };
         if value.is_empty() {
            return Err(usage(format!("{name} needs a value")));
         }
         Ok(value)
      };
      let action = match flag.as_str() {
         "--install" => Some(Action::Install),
         "--uninstall" => Some(Action::Uninstall),
         "--repair" => Some(Action::Repair),
         "--discord" => {
            parsed.discord = Some(PathBuf::from(value("--discord")?));
            None
         },
         "--channel" => {
            let name = value("--channel")?;
            let name = name.to_string_lossy();
            parsed.channel = Some(Channel::parse(&name).ok_or_else(|| {
               usage(format!("there is no channel named '{name}': use stable or prerelease"))
            })?);
            None
         },
         "--keep-data" => {
            parsed.keep_data = true;
            None
         },
         "--yes" | "-y" => {
            parsed.yes = true;
            None
         },
         "--help" | "-h" => {
            parsed.help = true;
            None
         },
         "--version" | "-V" => {
            parsed.version = true;
            None
         },
         _ => return Err(usage(format!("unknown argument '{flag}'"))),
      };
      if inline.is_some() && !matches!(flag.as_str(), "--discord" | "--channel") {
         return Err(usage(format!("{flag} takes no value")));
      }
      if let Some(action) = action {
         if parsed.action.is_some_and(|had| had != action) {
            return Err(usage("pick one of --install, --uninstall and --repair".into()));
         }
         parsed.action = Some(action);
      }
   }
   if parsed.keep_data && parsed.action != Some(Action::Uninstall) {
      return Err(usage("--keep-data only goes with --uninstall".into()));
   }
   let picks = parsed.channel.is_some() || parsed.discord.is_some();
   if parsed.action == Some(Action::Uninstall) && picks {
      return Err(usage("--uninstall takes neither --channel nor --discord".into()));
   }
   Ok(parsed)
}

#[cfg(test)]
mod tests {
   use super::*;

   fn parse(args: &[&str]) -> Result<Args, Failure> {
      super::parse(args.iter().map(OsString::from))
   }

   #[test]
   fn reads_actions_and_options() {
      assert_eq!(parse(&[]).unwrap(), Args::default());
      let args = parse(&["--install", "--channel", "prerelease", "--discord=C:\\D", "--yes"]);
      assert_eq!(args.unwrap(), Args {
         action: Some(Action::Install),
         discord: Some(PathBuf::from("C:\\D")),
         channel: Some(Channel::Prerelease),
         yes: true,
         ..Args::default()
      });
      let args = parse(&["--uninstall", "--keep-data", "-y"]).unwrap();
      assert_eq!(args.action, Some(Action::Uninstall));
      assert!(args.keep_data && args.yes);
      assert_eq!(parse(&["--repair", "--repair"]).unwrap().action, Some(Action::Repair));
      assert!(parse(&["--help"]).unwrap().help);
   }

   #[test]
   fn refuses_what_it_cannot_do() {
      for args in [
         &["--install", "--uninstall"][..],
         &["--channel", "beta"],
         &["--channel"],
         &["--discord", ""],
         &["--keep-data"],
         &["--install", "--keep-data"],
         &["--uninstall", "--channel", "stable"],
         &["--yes=1"],
         &["install"],
      ] {
         assert_eq!(parse(args).unwrap_err().code, Code::Usage, "{args:?}");
      }
   }

   #[test]
   fn names_every_exit_code() {
      for code in 0..=6 {
         assert!(USAGE.contains(&format!("\n  {code}  ")), "{code}");
      }
   }
}

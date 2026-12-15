//! `ember-installer`: installs Ember for the current user, with no admin
//! rights, and uninstalls it by putting back everything the install changed.
//! Without an action it opens a window; `--help` lists the command line and
//! its exit codes.
//!
//! Discord's own files are never changed: Ember starts Discord with its
//! loader from a launcher of its own. Every download is checked against the
//! release's `SHA256SUMS` before anything is written.

mod cli;
mod fetch;
mod gui;
mod manifest;
mod ops;
mod platform;
mod sums;

use std::{
   io::{
      BufRead as _,
      IsTerminal as _,
      Write as _,
   },
   process::ExitCode,
};

use cli::{
   Action,
   Code,
   Failure,
};

fn exit(code: Code) -> ExitCode {
   ExitCode::from(code as u8)
}

fn main() -> ExitCode {
   let args = match cli::parse(std::env::args_os().skip(1)) {
      Ok(args) => args,
      Err(failure) => {
         eprintln!("ember-installer: {}\nRun ember-installer --help for usage.", failure.message);
         return exit(failure.code);
      },
   };
   if args.help {
      print!("{}", cli::USAGE);
      return exit(Code::Done);
   }
   if args.version {
      println!("ember-installer {}", env!("CARGO_PKG_VERSION"));
      return exit(Code::Done);
   }
   let platform = match platform::current() {
      Ok(platform) => platform,
      Err(failure) => {
         eprintln!("ember-installer: {}", failure.message);
         return exit(failure.code);
      },
   };
   let Some(action) = args.action else {
      hide_own_console();
      return match gui::run(platform) {
         Ok(()) => exit(Code::Done),
         Err(err) => {
            eprintln!(
               "ember-installer: couldn't open a window ({err}). Use --install, --uninstall or \
                --repair instead."
            );
            exit(Code::Failed)
         },
      };
   };

   let question = match action {
      Action::Install => "Install Ember for this user?",
      Action::Repair => "Repair Ember?",
      Action::Uninstall if args.keep_data => "Uninstall Ember, keeping plugins and settings?",
      Action::Uninstall => "Uninstall Ember and delete its plugins and settings?",
   };
   if !args.yes
      && let Err(failure) = confirm(question)
   {
      eprintln!("ember-installer: {}", failure.message);
      return exit(failure.code);
   }

   let log = |line: &str| println!("{line}");
   let me = std::env::current_exe().ok();
   let result = match action {
      Action::Uninstall => ops::uninstall(&*platform, args.keep_data, me.as_deref(), &log),
      Action::Install | Action::Repair => fetch::Releases::from_env()
         .map_err(|err| Failure::new(Code::Usage, err))
         .and_then(|releases| {
            if action == Action::Repair {
               ops::repair(&*platform, &releases, me.as_deref(), &log)
            } else {
               ops::install(
                  &*platform,
                  &releases,
                  args.channel.unwrap_or_default(),
                  args.discord.as_deref(),
                  me.as_deref(),
                  &log,
               )
            }
         })
         .map(drop),
   };
   match result {
      Ok(()) => exit(Code::Done),
      Err(failure) => {
         eprintln!("ember-installer: {}", failure.message);
         exit(failure.code)
      },
   }
}

/// Asks `question` on the terminal. Without one there is nobody to answer,
/// so it only goes ahead with `--yes`.
fn confirm(question: &str) -> Result<(), Failure> {
   if !std::io::stdin().is_terminal() {
      return Err(Failure::new(Code::Cancelled, "no terminal to ask on; pass --yes to go ahead"));
   }
   print!("{question} [y/N] ");
   let _ = std::io::stdout().flush();
   let mut answer = String::new();
   let _ = std::io::stdin().lock().read_line(&mut answer);
   if matches!(answer.trim(), "y" | "Y" | "yes" | "Yes") {
      Ok(())
   } else {
      Err(Failure::new(Code::Cancelled, "cancelled"))
   }
}

/// Closes the console Windows opened for a double-clicked installer, which
/// is the only process on it. A console the user started it from stays.
#[cfg(windows)]
fn hide_own_console() {
   #[link(name = "kernel32")]
   unsafe extern "system" {
      fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
      fn FreeConsole() -> i32;
   }
   let mut list = [0_u32; 2];
   // SAFETY: `list` holds the 2 ids the call may write.
   let count = unsafe { GetConsoleProcessList(list.as_mut_ptr(), 2) };
   if count == 1 {
      // SAFETY: detaching from a console has no preconditions.
      unsafe { FreeConsole() };
   }
}

#[cfg(not(windows))]
const fn hide_own_console() {}

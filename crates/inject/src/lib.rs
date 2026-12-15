//! What `ember.exe` and the Ember installer share on Windows: finding Discord
//! Phoenix installs, the Start Menu and Desktop shortcuts, and downloads over
//! `WinHTTP`.

#![cfg_attr(
   windows,
   allow(
      clippy::must_use_candidate,
      clippy::too_long_first_doc_paragraph,
      reason = "written as the launcher's private modules, which read every result and keep \
                their docs for this code's readers"
   )
)]

#[cfg(windows)] pub mod channel;
#[cfg(windows)] pub mod discord;
#[cfg(windows)] pub mod distro;
#[cfg(windows)] pub mod http;
#[cfg(windows)] pub mod install;
#[cfg(any(windows, test))] pub mod loaders;
#[cfg(windows)] pub mod shortcuts;
#[cfg(any(windows, test))] pub mod version_info;

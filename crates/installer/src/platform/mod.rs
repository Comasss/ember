//! The [`Platform`] for this OS.

#[cfg(unix)] mod unix;
#[cfg(windows)] mod windows;

use crate::{
   cli::Failure,
   ops::Platform,
};

/// This OS's platform, shared with the window's worker thread.
pub fn current() -> Result<std::sync::Arc<dyn Platform + Send + Sync>, Failure> {
   #[cfg(windows)]
   return Ok(std::sync::Arc::new(windows::Windows::new()?));
   #[cfg(unix)]
   return Ok(std::sync::Arc::new(unix::Unix::new()?));
}

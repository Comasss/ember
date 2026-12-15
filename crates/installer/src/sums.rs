//! SHA-256 and the release's `SHA256SUMS` (`scripts/release-assets.sh`),
//! which every downloaded asset must match.

use sha2::Digest as _;

/// `bytes`' SHA-256 as lowercase hex.
pub fn sha256(bytes: &[u8]) -> String {
   hex(&sha2::Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
   use std::fmt::Write as _;
   bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut text, byte| {
      let _ = write!(text, "{byte:02x}");
      text
   })
}

/// The hash `sums` lists for `name`: `sha256sum`'s lines, `<hex>  <name>` or
/// `<hex> *<name>` in binary mode.
pub fn listed<'a>(sums: &'a str, name: &str) -> Option<&'a str> {
   sums.lines().find_map(|line| {
      let (hash, file) = line.split_once(' ')?;
      let file = file.strip_prefix([' ', '*'])?;
      (file == name && hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
         .then_some(hash)
   })
}

/// Whether `bytes` are the `name` that `sums` lists.
pub fn verify(sums: &str, name: &str, bytes: &[u8]) -> Result<(), String> {
   let Some(want) = listed(sums, name) else {
      return Err(format!("SHA256SUMS does not list {name}"));
   };
   let got = sha256(bytes);
   if got.eq_ignore_ascii_case(want) {
      Ok(())
   } else {
      Err(format!("{name} has SHA-256 {got}, but SHA256SUMS lists {want}"))
   }
}

#[cfg(test)]
mod tests {
   const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

   #[test]
   fn hashes() {
      assert_eq!(super::sha256(b""), EMPTY);
      assert_eq!(
         super::sha256(b"abc"),
         "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
      );
   }

   #[test]
   fn checks_against_the_listed_hash() {
      let sums = format!("{EMPTY}  empty.sh\n{EMPTY} *binary.exe\nnot a line\n{EMPTY}  other\n");
      assert_eq!(super::listed(&sums, "empty.sh"), Some(EMPTY));
      assert_eq!(super::listed(&sums, "binary.exe"), Some(EMPTY));
      assert_eq!(super::listed(&sums, "empty"), None);
      assert!(super::verify(&sums, "empty.sh", b"").is_ok());
      assert!(super::verify(&sums, "empty.sh", b"changed").is_err());
      assert!(super::verify(&sums, "missing", b"").is_err());
      assert!(super::verify("zz  short\n", "short", b"").is_err());
   }
}

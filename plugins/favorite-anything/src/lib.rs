use std::cell::RefCell;

use ember::plugin::tweaks::{
   Held,
   take,
};
use ember_sdk::Tweak;

thread_local! {
   static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

struct FavoriteAnything;

#[ember_sdk::plugin(
   platform: ["android", "ios", "windows-x86_64", "linux-x86_64"],
   grants: [],
   description: "Adds the GIF favorite star to images, image links and videos (Windows, x86-64 Linux, Android and iOS media viewer)",
   version: "0.4.2",
   author: "TheUnrealZaka, Nouvborne",
)]
impl Plugin for FavoriteAnything {
   async fn init() -> Result<(), String> {
      let held = take(Tweak::FavoriteMedia.name())
         .map_err(|err| format!("Media favorite buttons are unavailable: {}", err.name()))?;
      HELD.set(Some(held));
      Ok(())
   }
}

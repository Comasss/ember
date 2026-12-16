//! Double click a message to reply to it, or your own to edit it.
//!
//! The double click half of
//! [Vencord's MessageClickActions](https://github.com/Vendicated/Vencord/tree/main/src/plugins/messageClickActions)
//! by V. Deleting by clicking while holding Backspace isn't ported:
//! [`quick-delete`](../quick-delete) deletes from the message's menu instead.
//! "Require a modifier" means Shift, where Vencord takes Shift or Ctrl, and
//! phones ignore it.

use std::cell::RefCell;

use ember::plugin::{
   entities::Message,
   host::current_user,
   log::{
      Level,
      write,
   },
   ui::{
      Gesture,
      Mounted,
      TapModifier,
      add_double_tap_with_modifier,
   },
};

#[derive(ember_sdk::Settings)]
struct Options {
   #[setting(
      key = "enableDoubleClickToEdit",
      title = "Double click to edit",
      description = "Double click one of your messages to edit it",
      default = true
   )]
   edit:     bool,
   #[setting(
      key = "enableDoubleClickToReply",
      title = "Double click to reply",
      description = "Double click someone else's message to reply to it",
      default = true
   )]
   reply:    bool,
   #[setting(
      key = "requireModifier",
      title = "Require Shift",
      description = "Only act on a double click while Shift is held (Desktop)",
      default = false
   )]
   modifier: bool,
}

thread_local! {
   static TAP: RefCell<Option<Mounted>> = const { RefCell::new(None) };
}

fn listen(options: &Options) {
   let modifier = options.modifier.then_some(TapModifier::Shift);
   match add_double_tap_with_modifier(0, modifier) {
      Ok(tap) => TAP.set(Some(tap)),
      Err(err) => write(Level::Warn, &format!("message-click-actions: {}", err.name())),
   }
}

struct MessageClickActions;

#[ember_sdk::plugin(
   settings: Options,
   grants: [],
   description: "Double click a message to reply to it, or your own to edit it",
   version: "1.0.0",
   author: "Ember, based on Vencord's MessageClickActions by V",
)]
impl Plugin for MessageClickActions {
   async fn init() -> Result<(), String> {
      listen(&Options::load());
      Ok(())
   }

   fn double_tapped(_tag: u32, message: &Message) -> Option<Gesture> {
      let options = Options::load();
      let me = current_user()?;
      let author = message.author().and_then(|author| author.id())?;
      if author == me {
         options.edit.then_some(Gesture::Edit)
      } else {
         options.reply.then_some(Gesture::Reply)
      }
   }

   async fn setting_changed(key: OptionsKey, options: Options) {
      if key == OptionsKey::Modifier {
         TAP.set(None);
         listen(&options);
      }
   }
}

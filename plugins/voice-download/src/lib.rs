//! Download a voice message from its menu.
//!
//! From [Vencord's VoiceDownload](https://github.com/Vendicated/Vencord/tree/main/src/plugins/voiceDownload)
//! by puv. The recording opens in the browser, as Vencord does on Discord's
//! desktop app. Vencord puts the button on the voice message's player; here
//! it is a row in the message's menu.

use std::cell::RefCell;

use ember::plugin::{
   entities::Message,
   http::open_url,
   log::{
      Level,
      write,
   },
   types::Icon,
   ui::{
      Action,
      Choice,
      MessageAction,
      add_message_action,
      toast,
   },
};

thread_local! {
   static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
}

/// The recording of a voice message.
fn recording(message: &Message) -> Option<String> {
   if !message.flags().contains(ember::plugin::entities::MessageFlags::IS_VOICE_MESSAGE) {
      return None;
   }
   message
      .attachments()
      .iter()
      .find_map(|attachment| attachment.url())
}

struct VoiceDownload;

#[ember_sdk::plugin(
   grants: [http],
   platform: ["desktop"],
   description: "Download voice messages from their menu",
   version: "1.0.0",
   author: "Ember, based on Vencord's VoiceDownload by puv",
)]
impl Plugin for VoiceDownload {
   async fn init() -> Result<(), String> {
      let action = add_message_action(0, &MessageAction {
         row:         Choice {
            label:  "Download Voice Message".to_owned(),
            icon:   Some(Icon::Mana("DownloadIcon".to_owned())),
            danger: false,
         },
         priority:    0,
         conditional: true,
         children:    Vec::new(),
      })
      .map_err(|err| err.name())?;
      ACTION.set(Some(action));
      Ok(())
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      recording(message).is_some()
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let Some(url) = recording(message) else {
         return;
      };
      if let Err(err) = open_url(&url) {
         write(Level::Warn, &format!("voice-download: {}", err.name()));
         toast("Couldn't open the voice message");
      }
   }
}

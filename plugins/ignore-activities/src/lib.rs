//! Keep chosen activities off your status, for others only.
//!
//! From [Vencord's IgnoreActivities](https://github.com/Vendicated/Vencord/tree/main/src/plugins/ignoreActivities)
//! by Nuckyz and Kylie. The activities are taken out of the presence updates
//! the client sends, so your own client still shows them. Vencord's toggles
//! on each game in Registered Games are not here: list a game in
//! `idsList` by its application id, or by its name for a detected game
//! without one. Desktop only.

use std::cell::RefCell;

use ember::plugin::{
   gateway_send::{
      SendHook,
      intercept,
   },
   json::{
      Kind,
      Value,
   },
};
use exports::ember::plugin::gateway_send_handler::Verdict;

/// A presence update.
const PRESENCE: u32 = 3;

#[derive(Clone, Copy, Default, PartialEq, Eq, ember_sdk::Choice)]
enum ListMode {
   #[default]
   #[choice(value = "whitelist", label = "Whitelist")]
   Whitelist,
   #[choice(value = "blacklist", label = "Blacklist")]
   Blacklist,
}

#[derive(ember_sdk::Settings)]
struct Options {
   #[setting(
      key = "listMode",
      title = "List mode",
      description = "Change the mode of the filter list",
      default = ListMode::Whitelist
   )]
   list_mode:        ListMode,
   #[setting(
      key = "idsList",
      title = "Activities list",
      description = "Application ids or game names, separated by commas. Whitelist keeps them \
                     whatever else is ignored, Blacklist always ignores them",
      default = ""
   )]
   ids_list:         String,
   #[setting(
      key = "ignorePlaying",
      title = "Ignore playing",
      description = "Ignore all playing activities (These are usually game and RPC activities)",
      default = false
   )]
   ignore_playing:   bool,
   #[setting(
      key = "ignoreStreaming",
      title = "Ignore streaming",
      description = "Ignore all streaming activities",
      default = false
   )]
   ignore_streaming: bool,
   #[setting(
      key = "ignoreListening",
      title = "Ignore listening",
      description = "Ignore all listening activities (These are usually Spotify activities)",
      default = false
   )]
   ignore_listening: bool,
   #[setting(
      key = "ignoreWatching",
      title = "Ignore watching",
      description = "Ignore all watching activities",
      default = false
   )]
   ignore_watching:  bool,
   #[setting(
      key = "ignoreCompeting",
      title = "Ignore competing",
      description = "Ignore all competing activities (These are normally special game activities)",
      default = false
   )]
   ignore_competing: bool,
}

impl Options {
   fn listed(&self, activity: &Value) -> bool {
      let keys = [activity.get("application_id"), activity.get("name")]
         .into_iter()
         .flatten()
         .filter_map(|value| value.text().or_else(|| value.unsigned().map(|id| id.to_string())))
         .collect::<Vec<_>>();
      self
         .ids_list
         .split(',')
         .map(str::trim)
         .filter(|entry| !entry.is_empty())
         .any(|entry| keys.iter().any(|key| key == entry))
   }

   fn ignores(&self, activity: &Value) -> bool {
      if self.listed(activity) {
         return self.list_mode == ListMode::Blacklist;
      }
      match activity.get("type").and_then(|kind| kind.integer()) {
         Some(0) => self.ignore_playing,
         Some(1) => self.ignore_streaming,
         Some(2) => self.ignore_listening,
         Some(3) => self.ignore_watching,
         Some(5) => self.ignore_competing,
         _ => false,
      }
   }
}

thread_local! {
   static HOOK: RefCell<Option<SendHook>> = const { RefCell::new(None) };
}

struct IgnoreActivities;

#[ember_sdk::plugin(
   settings: Options,
   grants: [gateway_send],
   platform: ["desktop"],
   description: "Ignore activities from showing up on your status ONLY",
   version: "1.0.0",
   author: "Ember, based on Vencord's IgnoreActivities by Nuckyz and Kylie",
)]
impl Plugin for IgnoreActivities {
   async fn init() -> Result<(), String> {
      let hook = intercept(0, PRESENCE).map_err(|_| "presence updates can't be hooked".to_owned())?;
      HOOK.set(Some(hook));
      Ok(())
   }

   fn gateway_send(_tag: u32, _op: u32, d: String) -> Verdict {
      let Some(presence) = Value::parse(&d) else {
         return Verdict::Keep;
      };
      let Some(activities) = presence.get("activities").filter(|list| list.kind() == Kind::Array)
      else {
         return Verdict::Keep;
      };
      let options = Options::load();
      let all = activities.items();
      let kept = all
         .iter()
         .filter(|activity| !options.ignores(activity))
         .map(Value::to_text)
         .collect::<Vec<_>>();
      if kept.len() == all.len() {
         return Verdict::Keep;
      }
      presence.set("activities", &format!("[{}]", kept.join(",")));
      Verdict::Replace(presence.to_text())
   }
}

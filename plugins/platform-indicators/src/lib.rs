//! Marks the names of people with the devices they're online on: Desktop,
//! phone, browser or console.
//!
//! A port of [Vencord's PlatformIndicators](https://github.com/Vendicated/Vencord/tree/main/src/plugins/platformIndicators)
//! by kemo, sunnie, Nuckyz and Ven. Each mark takes the color of the status on
//! that device. Profiles get no badges, and your own devices aren't marked.

use std::{
   cell::RefCell,
   collections::HashMap,
};

use ember::plugin::{
   gateway::{
      Filter,
      Payload,
      Subscription,
      subscribe,
   },
   json::Value,
   log::{
      Level,
      write,
   },
   ui::{
      Decorator,
      Glyph,
      GlyphArt,
      Piece,
      Rendered,
      decorate,
   },
};
use ember_sdk::{
   Decoration,
   Event,
};

#[derive(ember_sdk::Settings)]
struct Options {
   #[setting(
      key = "list",
      title = "Member list",
      description = "Show the marks in the member list",
      default = true
   )]
   list:     bool,
   #[setting(
      key = "messages",
      title = "Messages",
      description = "Show the marks beside the author of a message",
      default = true
   )]
   messages: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, ember_sdk::Tag)]
enum Hook {
   Presence,
   Supplemental,
   List,
   Messages,
}

/// The devices Discord reports, in the order they're drawn.
const CLIENTS: [(&str, &str, &str); 4] = [
   ("desktop", "\u{1F5A5}", DESKTOP),
   ("mobile", "\u{1F4F1}", MOBILE),
   ("web", "\u{1F310}", WEB),
   ("embedded", "\u{1F3AE}", CONSOLE),
];
const DESKTOP: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M4 3a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h7v2H8v2h8v-2h-3v-2h7a2 2 0 0 0 2-2V5a2 2 0 0 0-2-2z"/></svg>"#;
const MOBILE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M8 2a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2zm4 17a1 1 0 1 1 0 2a1 1 0 0 1 0-2z"/></svg>"#;
const WEB: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M12 2a10 10 0 1 0 0 20a10 10 0 0 0 0-20zm6.9 6h-3a15 15 0 0 0-1.3-3.9A8 8 0 0 1 18.9 8zM12 4a13 13 0 0 1 1.9 4h-3.8A13 13 0 0 1 12 4zM4.3 14a8 8 0 0 1 0-4h3.4a16 16 0 0 0 0 4zm.8 2h3a15 15 0 0 0 1.3 3.9A8 8 0 0 1 5.1 16zm3-8h-3a8 8 0 0 1 4.3-3.9A15 15 0 0 0 8.1 8zM12 20a13 13 0 0 1-1.9-4h3.8a13 13 0 0 1-1.9 4zm2.3-6H9.7a14 14 0 0 1 0-4h4.6a14 14 0 0 1 0 4zm.3 5.9a15 15 0 0 0 1.3-3.9h3a8 8 0 0 1-4.3 3.9zm1.7-5.9a16 16 0 0 0 0-4h3.4a8 8 0 0 1 0 4z"/></svg>"#;
const CONSOLE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M7 6a5 5 0 0 0-5 5v3a4 4 0 0 0 7.2 2.4L10 15h4l.8 1.4A4 4 0 0 0 22 14v-3a5 5 0 0 0-5-5zm-1 3h2v2h2v2H8v2H6v-2H4v-2h2zm10 0a1 1 0 1 1 0 2a1 1 0 0 1 0-2zm-2 2a1 1 0 1 1 0 2a1 1 0 0 1 0-2zm4 0a1 1 0 1 1 0 2a1 1 0 0 1 0-2zm-2 2a1 1 0 1 1 0 2a1 1 0 0 1 0-2z"/></svg>"#;

const ONLINE: u32 = 0xFF23_A55A;
const IDLE: u32 = 0xFFF0_B232;
const DND: u32 = 0xFFF2_3F43;

fn color(status: &str) -> Option<u32> {
   match status {
      "online" => Some(ONLINE),
      "idle" => Some(IDLE),
      "dnd" => Some(DND),
      _ => None,
   }
}

#[derive(Default)]
struct State {
   /// Each person's status on each device they're online on, in `CLIENTS` order.
   online:   HashMap<u64, Vec<(usize, u32)>>,
   hooks:    Vec<Subscription>,
   list:     Option<Decorator>,
   messages: Option<Decorator>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::new(State::default());
}

fn snowflake(value: &Value) -> Option<u64> {
   value
      .text()
      .and_then(|text| text.parse().ok())
      .or_else(|| value.unsigned())
}

fn devices(presence: &Value) -> Vec<(usize, u32)> {
   let Some(clients) = presence.get("client_status") else {
      return Vec::new();
   };
   CLIENTS
      .iter()
      .enumerate()
      .filter_map(|(at, (client, ..))| {
         let status = clients.get(client)?.text()?;
         Some((at, color(&status)?))
      })
      .collect()
}

impl State {
   fn track(&mut self, user: u64, devices: Vec<(usize, u32)>) {
      let changed = if devices.is_empty() {
         self.online.remove(&user).is_some()
      } else {
         self.online.insert(user, devices.clone()).as_ref() != Some(&devices)
      };
      if changed {
         for decorator in [&self.list, &self.messages].into_iter().flatten() {
            decorator.invalidate(Some(user));
         }
      }
   }

   fn read(&mut self, presences: &[Value], key: &str) {
      for presence in presences {
         let user = presence
            .get(key)
            .as_ref()
            .and_then(snowflake)
            .or_else(|| presence.get("user").and_then(|user| user.get("id")).as_ref().and_then(snowflake));
         if let Some(user) = user {
            self.track(user, devices(presence));
         }
      }
   }

   fn show(&mut self, hook: Hook, on: bool) {
      let (slot, place) = match hook {
         Hook::List => (&mut self.list, Decoration::MemberName),
         _ => (&mut self.messages, Decoration::AuthorName),
      };
      if !on {
         *slot = None;
      } else if slot.is_none() {
         match decorate(hook.into(), place.name(), 1) {
            Ok(decorator) => *slot = Some(decorator),
            Err(err) => write(Level::Warn, &format!("no marks at {}: {}", place.name(), err.name())),
         }
      }
   }
}

struct PlatformIndicators;

#[ember_sdk::plugin(
   settings: Options,
   grants: [gateway],
   tags: Hook,
   description: "Marks people's names with the devices they're online on",
   version: "1.0.0",
   author: "Ember, based on Vencord's PlatformIndicators by kemo, sunnie, Nuckyz and Ven",
)]
impl Plugin for PlatformIndicators {
   async fn init() -> Result<(), String> {
      let all = || {
         Filter {
            channel: None,
            guild:   None,
            author:  None,
         }
      };
      let hooks = vec![
         subscribe(Hook::Presence.into(), Event::PresenceUpdate.name(), all())
            .map_err(|err| err.name())?,
         subscribe(Hook::Supplemental.into(), Event::ReadySupplemental.name(), all())
            .map_err(|err| err.name())?,
      ];
      let options = Options::load();
      STATE.with_borrow_mut(|state| {
         state.hooks = hooks;
         state.show(Hook::List, options.list);
         state.show(Hook::Messages, options.messages);
      });
      Ok(())
   }

   async fn gateway_event(tag: Hook, payload: &Payload) {
      let json = payload.json();
      STATE.with_borrow_mut(|state| {
         match tag {
            Hook::Presence => state.read(&[json], "user_id"),
            Hook::Supplemental => {
               let Some(merged) = json.get("merged_presences") else {
                  return;
               };
               if let Some(friends) = merged.get("friends") {
                  state.read(&friends.items(), "user_id");
               }
               if let Some(guilds) = merged.get("guilds") {
                  for guild in guilds.items() {
                     state.read(&guild.items(), "user_id");
                  }
               }
            },
            Hook::List | Hook::Messages => {},
         }
      });
   }

   fn render(_tag: Hook, id: u64) -> Option<Rendered> {
      let devices = STATE.with_borrow(|state| state.online.get(&id).cloned())?;
      let (text, icons) = devices
         .iter()
         .map(|&(at, color)| {
            let (_, emoji, svg) = CLIENTS[at];
            (emoji, Glyph {
               art:   GlyphArt::Svg(svg.to_owned()),
               color: Some(color),
               uri:   None,
            })
         })
         .unzip::<_, _, String, Vec<_>>();
      Some(Rendered {
         pieces: vec![Piece {
            text,
            color: None,
            icons,
         }],
         tint:   None,
      })
   }

   async fn setting_changed(key: OptionsKey, options: Options) {
      STATE.with_borrow_mut(|state| {
         match key {
            OptionsKey::List => state.show(Hook::List, options.list),
            OptionsKey::Messages => state.show(Hook::Messages, options.messages),
         }
      });
   }
}

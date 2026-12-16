//! Reply to messages with Ctrl+Up and Ctrl+Down, and edit your own with
//! Ctrl+Shift+Up and Ctrl+Shift+Down (Command on macOS).
//!
//! From [Vencord's QuickReply](https://github.com/Vendicated/Vencord/tree/main/src/plugins/quickReply)
//! by fawn, V and pylix. Each press runs Discord's own Reply or Edit on the
//! next message up or down. Past the newest message the key is Discord's, so
//! the reply stays open where Vencord closes it: Escape closes it. Whether the
//! reply pings is Discord's own default, since Phoenix's Reply takes no
//! choice, and a message out of sight is not scrolled to. It starts off
//! until a client with Phoenix access has run its keys.

use std::{
   cell::RefCell,
   collections::{
      BTreeMap,
      HashSet,
   },
};

use ember::plugin::{
   discord::{
      Interceptor,
      Method,
      Request,
      Route,
      observe,
   },
   entities::{
      Body,
      Message,
   },
   gateway::{
      Filter,
      Payload,
      Subscription,
      subscribe,
   },
   host::{
      current_user,
      defer,
   },
   json::Value,
   log::{
      Level,
      write,
   },
   stores::{
      Cell,
      sql,
   },
   ui::{
      Mounted,
      add_message_keys,
   },
};
use ember_sdk::{
   Api,
   Event,
};
use exports::ember::plugin::message_key_handler::{
   Arrow,
   MessageStart,
};

/// Messages kept per channel, newest last.
const MOST_MESSAGES: usize = 500;
/// Channels kept, the least recently pressed in going first.
const MOST_CHANNELS: usize = 64;
/// A relationship's `type` when the user blocked them.
const BLOCKED: u64 = 2;
/// `MessageFlags.EPHEMERAL`.
const EPHEMERAL: u64 = 1 << 6;
/// The message types Discord lets a reply point at, as Vencord's
/// `MessageTypeSets.REPLYABLE` has them.
const REPLYABLE: [u64; 11] = [0, 7, 8, 9, 10, 11, 19, 20, 23, 25, 46];

#[derive(ember_sdk::Settings)]
struct Options {
   #[setting(
      key = "ignoreBlockedAndIgnored",
      title = "Skip blocked and ignored users",
      description = "Skip messages by people you blocked or ignored while moving through messages",
      default = true
   )]
   skip_blocked: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, ember_sdk::Tag)]
enum Hook {
   Keys,
   Created,
   Deleted,
   DeletedMany,
   Related,
   Unrelated,
   History,
   Load,
}

#[derive(Clone, Copy)]
struct Known {
   id:     u64,
   author: u64,
}

#[derive(Default)]
struct State {
   /// Each channel's replyable messages, oldest first, and when a key was
   /// last pressed in it.
   channels: BTreeMap<u64, (Vec<Known>, u64)>,
   /// The channels read from the cache already.
   loaded:   HashSet<u64>,
   blocked:  HashSet<u64>,
   /// The channel the last key was pressed in.
   here:     Option<u64>,
   replying: Option<u64>,
   editing:  Option<u64>,
   presses:  u64,
   _keys:    Option<Mounted>,
   _hooks:   Vec<Subscription>,
   _history: Option<Interceptor>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::new(State::default());
}

impl State {
   fn learn(&mut self, channel: u64, known: Known) {
      let presses = self.presses;
      let (messages, _) = self
         .channels
         .entry(channel)
         .or_insert_with(|| (Vec::new(), presses));
      if let Err(at) = messages.binary_search_by_key(&known.id, |held| held.id) {
         messages.insert(at, known);
         if messages.len() > MOST_MESSAGES {
            messages.remove(0);
         }
      }
      if self.channels.len() > MOST_CHANNELS
         && let Some(oldest) = self
            .channels
            .iter()
            .filter(|(id, _)| Some(**id) != self.here)
            .min_by_key(|(_, (_, pressed))| *pressed)
            .map(|(id, _)| *id)
      {
         self.channels.remove(&oldest);
         self.loaded.remove(&oldest);
      }
   }

   fn forget(&mut self, channel: u64, id: u64) {
      if let Some((messages, _)) = self.channels.get_mut(&channel) {
         messages.retain(|held| held.id != id);
      }
   }

   /// The message after `from` going up or down, the newest when there is
   /// no `from` or it is gone, and none past either end.
   fn next(&self, channel: u64, from: Option<u64>, up: bool, mine: Option<u64>) -> Option<u64> {
      let skip_blocked = Options::load().skip_blocked;
      let messages = self
         .channels
         .get(&channel)
         .map(|(messages, _)| messages.as_slice())
         .unwrap_or_default()
         .iter()
         .filter(|held| mine.is_none_or(|me| held.author == me))
         .filter(|held| !(skip_blocked && self.blocked.contains(&held.author)))
         .collect::<Vec<_>>();
      let newest = messages.last().map(|held| held.id);
      let Some(at) = from.and_then(|from| messages.iter().position(|held| held.id == from)) else {
         return newest;
      };
      let at = if up { at.checked_sub(1)? } else { at + 1 };
      messages.get(at).map(|held| held.id)
   }
}

/// A message's id and author, when a reply may point at it.
fn known(id: Option<u64>, author: Option<u64>, json: &Value) -> Option<Known> {
   let kind = json.get("type").and_then(|kind| kind.unsigned()).unwrap_or(0);
   let flags = json.get("flags").and_then(|flags| flags.unsigned()).unwrap_or(0);
   if !REPLYABLE.contains(&kind) || flags & EPHEMERAL != 0 {
      return None;
   }
   Some(Known {
      id:     id?,
      author: author?,
   })
}

fn from_message(message: &Message) -> Option<(u64, Known)> {
   let author = message.author().and_then(|author| author.id());
   Some((message.channel()?, known(message.id(), author, &message.json())?))
}

fn from_json(json: &Value) -> Option<(u64, Known)> {
   let id = |value: Option<Value>| value.and_then(|value| value.unsigned());
   let author = id(json.get("author").and_then(|author| author.get("id")));
   Some((id(json.get("channel_id"))?, known(id(json.get("id")), author, json)?))
}

fn text(cell: &Cell) -> Option<String> {
   match cell {
      Cell::Text(text) => Some(text.clone()),
      Cell::Blob(bytes) => String::from_utf8(bytes.clone()).ok(),
      _ => None,
   }
}

async fn column(query: String) -> Vec<Value> {
   match sql(query, Vec::new()).await {
      Ok(rows) => {
         rows
            .rows
            .iter()
            .filter_map(|row| row.first().and_then(text))
            .filter_map(|text| Value::parse(&text))
            .collect()
      },
      Err(err) => {
         write(Level::Warn, &format!("quick-reply: reading the cache: {err}"));
         Vec::new()
      },
   }
}

/// The messages Phoenix keeps for `channel`, under `<channel>:<message>`.
async fn load(channel: u64) {
   let query = format!(
      "SELECT CAST(v AS TEXT) FROM messages WHERE k > '{channel:020}:' AND k < '{channel:020};' \
       ORDER BY k DESC LIMIT {MOST_MESSAGES}"
   );
   let found = column(query).await;
   STATE.with_borrow_mut(|state| {
      for (_, known) in found.iter().filter_map(from_json) {
         state.learn(channel, known);
      }
   });
}

/// The user a relationship is with, and whether they are blocked or ignored.
fn blocking(relationship: &Value) -> Option<(u64, bool)> {
   let id = relationship.get("id").and_then(|id| id.unsigned())?;
   let blocked = relationship
      .get("type")
      .and_then(|kind| kind.unsigned())
      .is_some_and(|kind| kind == BLOCKED);
   let ignored = relationship
      .get("user_ignored")
      .and_then(|ignored| ignored.boolean())
      .unwrap_or(false);
   Some((id, blocked || ignored))
}

async fn load_blocked() {
   let blocked = column("SELECT CAST(v AS TEXT) FROM relationships".to_owned())
      .await
      .iter()
      .filter_map(blocking)
      .filter_map(|(id, blocked)| blocked.then_some(id))
      .collect::<HashSet<_>>();
   STATE.with_borrow_mut(|state| state.blocked.extend(blocked));
}

struct QuickReply;

#[ember_sdk::plugin(
   settings: Options,
   grants: [gateway, discord_read],
   tags: Hook,
   platform: ["desktop"],
   description: "Reply with Ctrl+Up and Ctrl+Down, edit your messages with Ctrl+Shift+Up and \
                 Ctrl+Shift+Down",
   version: "1.0.0",
   enabled: false,
   author: "Ember, based on Vencord's QuickReply by fawn, V and pylix",
)]
impl Plugin for QuickReply {
   async fn init() -> Result<(), String> {
      let all = || {
         Filter {
            channel: None,
            guild:   None,
            author:  None,
         }
      };
      let mut hooks = vec![
         subscribe(Hook::Created.into(), Event::MessageCreate.name(), all())
            .map_err(|err| err.name())?,
         subscribe(Hook::Deleted.into(), Event::MessageDelete.name(), all())
            .map_err(|err| err.name())?,
      ];
      hooks.extend(subscribe(Hook::DeletedMany.into(), Event::MessageDeleteBulk.name(), all()).ok());
      for (hook, event) in [
         (Hook::Related, Event::RelationshipAdd),
         (Hook::Related, Event::RelationshipUpdate),
         (Hook::Unrelated, Event::RelationshipRemove),
      ] {
         hooks.extend(subscribe(hook.into(), event.name(), all()).ok());
      }
      let history = observe(Hook::History.into(), &Route {
         method:   Some(Method::Get),
         endpoint: Api::Messages.into(),
      });
      let keys = add_message_keys(Hook::Keys.into()).map_err(|err| err.name())?;
      STATE.with_borrow_mut(|state| {
         state._keys = Some(keys);
         state._hooks = hooks;
         state._history = Some(history);
      });
      load_blocked().await;
      Ok(())
   }

   fn message_key(_tag: Hook, channel: u64, key: Arrow) -> Option<MessageStart> {
      let me = current_user()?;
      STATE.with_borrow_mut(|state| {
         state.presses += 1;
         if state.here != Some(channel) {
            state.here = Some(channel);
            state.replying = None;
            state.editing = None;
         }
         let presses = state.presses;
         if let Some((_, pressed)) = state.channels.get_mut(&channel) {
            *pressed = presses;
         }
         if state.loaded.insert(channel) {
            defer(Hook::Load.into(), channel);
         }
         if key.shift {
            state.editing = state.next(channel, state.editing, key.up, Some(me));
            state.editing.map(MessageStart::Edit)
         } else {
            state.replying = state.next(channel, state.replying, key.up, None);
            state.replying.map(MessageStart::Reply)
         }
      })
   }

   async fn deferred(tag: Hook, id: u64) {
      if tag == Hook::Load {
         load(id).await;
      }
   }

   async fn gateway_event(tag: Hook, payload: &Payload) {
      match tag {
         Hook::Created => {
            let Some((channel, known)) = payload.message().as_ref().and_then(from_message) else {
               return;
            };
            STATE.with_borrow_mut(|state| {
               state.learn(channel, known);
               // A message of the user's own in the channel sent the reply.
               if current_user() == Some(known.author) && state.here == Some(channel) {
                  state.replying = None;
               }
            });
         },
         Hook::Deleted => {
            if let (Some(channel), Some(id)) = (payload.channel(), payload.id()) {
               STATE.with_borrow_mut(|state| state.forget(channel, id));
            }
         },
         Hook::DeletedMany => {
            let json = payload.json();
            let channel = json.get("channel_id").and_then(|id| id.unsigned());
            let ids = json.get("ids").map(|ids| ids.items()).unwrap_or_default();
            if let Some(channel) = channel {
               STATE.with_borrow_mut(|state| {
                  for id in ids.iter().filter_map(Value::unsigned) {
                     state.forget(channel, id);
                  }
               });
            }
         },
         Hook::Related => {
            if let Some((user, blocked)) = blocking(&payload.json()) {
               STATE.with_borrow_mut(|state| {
                  if blocked {
                     state.blocked.insert(user);
                  } else {
                     state.blocked.remove(&user);
                  }
               });
            }
         },
         Hook::Unrelated => {
            if let Some((user, _)) = blocking(&payload.json()) {
               STATE.with_borrow_mut(|state| state.blocked.remove(&user));
            }
         },
         Hook::Keys | Hook::History | Hook::Load => {},
      }
   }

   async fn discord_response(_tag: Hook, request: Request, status: u16, body: &Body) {
      if !(200..300).contains(&status) || request.method != Method::Get {
         return;
      }
      let found = body
         .messages()
         .iter()
         .filter_map(from_message)
         .collect::<Vec<_>>();
      STATE.with_borrow_mut(|state| {
         for (channel, known) in found {
            state.learn(channel, known);
         }
      });
   }
}

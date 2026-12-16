//! Keeps deleted messages on screen, marked in red, and shows what edited
//! messages said before.
//!
//! A port of [Vencord's MessageLogger](https://github.com/Vendicated/Vencord/tree/main/src/plugins/messageLogger)
//! by rushii, V, AutumnVN, Nickyux, Kyuuhachi, sadan and f3tch. The log stays
//! on this device: it is never sent anywhere, it keeps at most the number of
//! messages set (500 by default, the oldest dropped first) with each text cut
//! to 1000 characters, and "Clear the log" empties it and takes the deleted
//! messages it kept off screen. Older versions show on a line under the
//! message rather than in place, and there is no overlay style.

use std::{
   cell::RefCell,
   collections::{
      HashMap,
      HashSet,
      VecDeque,
   },
};

use ember::plugin::{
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
   json::Value as Json,
   log::{
      Level,
      write,
   },
   rewrite::{
      enqueue,
      intercept,
   },
   settings::{
      Kind,
      Spec,
      SwitchSpec,
      Value,
      define,
      get,
   },
   storage,
   stores::find_message,
   types::Icon,
   entities::Message,
   ui::{
      Action,
      Choice,
      Decorator,
      MessageAction,
      Piece,
      Rendered,
      add_message_action,
      decorate,
      toast,
   },
};
use ember_sdk::{
   Decoration,
   Event,
};
use exports::ember::plugin::rewrite_handler::Verdict;

#[derive(Clone, Copy, PartialEq, Eq, ember_sdk::Tag)]
enum Hook {
   Created,
   Deleted,
   DeletedMany,
   Updated,
   Text,
   Line,
   Forget,
}

const LOG: &str = "log";
const MOST_CHARS: usize = 1000;
const MOST_EDITS: usize = 10;
/// Messages whose last text is kept in memory to log their next edit.
const KNOWN: usize = 4096;
const DEFAULT_KEPT: f64 = 500.0;
const RED: u32 = 0xFFF2_3F43;
const MUTED: u32 = 0xFF94_9BA4;
/// Mixed into a deleted message's text.
const RED_TINT: u32 = 0x66F2_3F43;

const fn switch(default: bool) -> Kind {
   Kind::Switch(SwitchSpec {
      default,
      holds: None,
   })
}

fn spec(key: &str, title: &str, description: &str, kind: Kind) -> Spec {
   Spec {
      key: key.to_owned(),
      title: title.to_owned(),
      description: (!description.is_empty()).then(|| description.to_owned()),
      kind,
   }
}

fn define_settings() {
   define(&[
      spec("logDeletes", "Log deletes", "Keep deleted messages on screen", switch(true)),
      spec("logEdits", "Log edits", "Show what edited messages said before", switch(true)),
      spec("ignoreBots", "Ignore bots", "Don't log messages by bots", switch(false)),
      spec("ignoreSelf", "Ignore yourself", "Don't log your own messages", switch(false)),
      spec(
         "ignoreUsers",
         "Ignored users",
         "User IDs to leave alone, separated by commas",
         Kind::Text(String::new()),
      ),
      spec(
         "ignoreChannels",
         "Ignored channels",
         "Channel IDs to leave alone, separated by commas",
         Kind::Text(String::new()),
      ),
      spec(
         "ignoreGuilds",
         "Ignored servers",
         "Server IDs to leave alone, separated by commas",
         Kind::Text(String::new()),
      ),
      spec(
         "maxMessages",
         "Messages kept",
         "The log keeps this many messages on this device, the oldest dropped first",
         Kind::Number(DEFAULT_KEPT),
      ),
      spec(
         "clearLog",
         "Clear the log",
         "Forget every logged message and take the deleted ones off screen",
         Kind::Button(None),
      ),
   ]);
}

fn on(key: &str, default: bool) -> bool {
   match get(key) {
      Value::Switch(on) => on,
      _ => default,
   }
}

fn ids(key: &str) -> HashSet<u64> {
   match get(key) {
      Value::Text(text) => text.split(',').filter_map(|id| id.trim().parse().ok()).collect(),
      _ => HashSet::new(),
   }
}

fn kept() -> usize {
   let kept = match get("maxMessages") {
      Value::Number(kept) if kept.is_finite() => kept,
      _ => DEFAULT_KEPT,
   };
   #[expect(
      clippy::cast_possible_truncation,
      clippy::cast_sign_loss,
      reason = "clamped to a small positive count"
   )]
   let kept = kept.clamp(1.0, 5000.0) as usize;
   kept
}

/// Whether a message by `author` in `channel` and `server` is left alone.
fn ignored(author: Option<(u64, bool)>, channel: Option<u64>, server: Option<u64>) -> bool {
   if let Some((author, bot)) = author {
      if bot && on("ignoreBots", false) {
         return true;
      }
      if Some(author) == current_user() && on("ignoreSelf", false) {
         return true;
      }
      if ids("ignoreUsers").contains(&author) {
         return true;
      }
   }
   channel.is_some_and(|channel| ids("ignoreChannels").contains(&channel))
      || server.is_some_and(|server| ids("ignoreGuilds").contains(&server))
}

fn cut(text: &str) -> String {
   let mut cut = text.chars().take(MOST_CHARS).collect::<String>();
   if text.chars().count() > MOST_CHARS {
      cut.push('\u{2026}');
   }
   cut
}

/// A logged message.
#[derive(Clone, Default)]
struct Entry {
   id:      u64,
   channel: u64,
   server:  Option<u64>,
   deleted: bool,
   /// What it said before each edit, oldest first.
   edits:   Vec<String>,
}

impl Entry {
   fn to_json(&self) -> String {
      let edits = self.edits.iter().map(|edit| quote(edit)).collect::<Vec<_>>();
      format!(
         "{{\"id\":\"{}\",\"channel\":\"{}\",\"server\":{},\"deleted\":{},\"edits\":[{}]}}",
         self.id,
         self.channel,
         self.server.map_or_else(|| "null".to_owned(), |server| format!("\"{server}\"")),
         self.deleted,
         edits.join(","),
      )
   }

   fn from_json(json: &Json) -> Option<Self> {
      Some(Self {
         id:      snowflake(&json.get("id")?)?,
         channel: snowflake(&json.get("channel")?)?,
         server:  json.get("server").as_ref().and_then(snowflake),
         deleted: json.get("deleted").and_then(|flag| flag.boolean()).unwrap_or(false),
         edits:   json
            .get("edits")
            .map(|list| list.items().iter().filter_map(Json::text).collect())
            .unwrap_or_default(),
      })
   }

   /// The `MESSAGE_DELETE` that takes it off screen.
   fn delete_json(&self) -> String {
      let server = self
         .server
         .map(|server| format!(",\"guild_id\":\"{server}\""))
         .unwrap_or_default();
      format!("{{\"id\":\"{}\",\"channel_id\":\"{}\"{server}}}", self.id, self.channel)
   }
}

fn quote(text: &str) -> String {
   let mut out = String::from("\"");
   for c in text.chars() {
      match c {
         '"' => out.push_str("\\\""),
         '\\' => out.push_str("\\\\"),
         c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
         c => out.push(c),
      }
   }
   out.push('"');
   out
}

fn snowflake(value: &Json) -> Option<u64> {
   value
      .text()
      .and_then(|text| text.parse().ok())
      .or_else(|| value.unsigned())
}

/// What is known of a message seen arriving: its text and author.
struct Known {
   content: String,
   author:  Option<(u64, bool)>,
}

#[derive(Default)]
struct State {
   log:     VecDeque<Entry>,
   known:   HashMap<u64, Known>,
   order:   VecDeque<u64>,
   /// Events held back until the message's text before them is read.
   held:    HashMap<u64, (Event, String)>,
   hooks:   Vec<Subscription>,
   text:    Option<Decorator>,
   line:    Option<Decorator>,
   _action: Option<Action>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::new(State::default());
}

impl State {
   fn entry(&mut self, id: u64, channel: u64, server: Option<u64>) -> &mut Entry {
      let at = if let Some(at) = self.log.iter().position(|entry| entry.id == id) {
         at
      } else {
         self.log.push_back(Entry {
            id,
            channel,
            server,
            ..Entry::default()
         });
         self.log.len() - 1
      };
      &mut self.log[at]
   }

   /// Drops the oldest messages past the limit, taking deleted ones off screen.
   fn trim(&mut self) {
      let kept = kept();
      while self.log.len() > kept {
         if let Some(old) = self.log.pop_front() {
            self.redraw(old.id);
            if old.deleted {
               let _ = enqueue(Event::MessageDelete.name(), &old.delete_json());
            }
         }
      }
   }

   fn remember(&mut self, id: u64, known: Known) {
      if self.known.insert(id, known).is_none() {
         self.order.push_back(id);
      }
      while self.order.len() > KNOWN {
         if let Some(old) = self.order.pop_front() {
            self.known.remove(&old);
         }
      }
   }

   fn redraw(&self, id: u64) {
      for decorator in [&self.text, &self.line].into_iter().flatten() {
         decorator.invalidate(Some(id));
      }
   }

   fn save(&self) {
      let entries = self.log.iter().map(Entry::to_json).collect::<Vec<_>>();
      if let Err(err) = storage::set(LOG, &format!("[{}]", entries.join(","))) {
         write(Level::Warn, &format!("message-logger: saving the log: {err}"));
      }
   }

   fn log_edit(&mut self, id: u64, channel: u64, server: Option<u64>, before: &str) {
      let entry = self.entry(id, channel, server);
      entry.edits.push(cut(before));
      if entry.edits.len() > MOST_EDITS {
         entry.edits.remove(0);
      }
      self.trim();
      self.save();
      self.redraw(id);
   }

   fn log_delete(&mut self, id: u64, channel: u64, server: Option<u64>) {
      self.entry(id, channel, server).deleted = true;
      self.trim();
      self.save();
      self.redraw(id);
   }
}

fn author_of(payload: &Payload) -> Option<(u64, bool)> {
   let author = payload.message()?.author()?;
   Some((author.id()?, author.bot()))
}

fn rewrite_delete(state: &mut State, json: &Json) -> Verdict {
   let Some(id) = json.get("id").as_ref().and_then(snowflake) else {
      return Verdict::Keep;
   };
   let channel = json.get("channel_id").as_ref().and_then(snowflake);
   let server = json.get("guild_id").as_ref().and_then(snowflake);
   if ignored(None, channel, server) {
      return Verdict::Keep;
   }
   if let Some(known) = state.known.get(&id) {
      if ignored(known.author, channel, server) {
         return Verdict::Keep;
      }
      if let Some(channel) = channel {
         state.log_delete(id, channel, server);
         return Verdict::Drop;
      }
   }
   state.held.insert(id, (Event::MessageDelete, json.to_text()));
   defer(Hook::Deleted.into(), id);
   Verdict::Drop
}

fn rewrite_update(state: &mut State, payload: &Payload) -> Verdict {
   let (Some(id), Some(channel), Some(content)) =
      (payload.id(), payload.channel(), payload.content())
   else {
      // An embed loading, not an edit.
      return Verdict::Keep;
   };
   let server = payload.guild();
   let author = author_of(payload);
   if ignored(author, Some(channel), server) {
      return Verdict::Keep;
   }
   if let Some(known) = state.known.get(&id) {
      let before = known.content.clone();
      let author = known.author.or(author);
      state.remember(id, Known { content: content.clone(), author });
      if before != content {
         state.log_edit(id, channel, server, &before);
      }
      return Verdict::Keep;
   }
   state.held.insert(id, (Event::MessageUpdate, payload.json().to_text()));
   defer(Hook::Updated.into(), id);
   Verdict::Drop
}

/// Logs held event `id` now that the message's text before it is read, and
/// lets Discord have it unless it was a delete to keep.
async fn release(id: u64) {
   let Some((event, json)) = STATE.with_borrow_mut(|state| state.held.remove(&id)) else {
      return;
   };
   let found = find_message(id).await;
   let before = found.as_ref().and_then(|message| message.content());
   let author = found
      .as_ref()
      .and_then(|message| message.author())
      .and_then(|author| Some((author.id()?, author.bot())));
   let payload = Json::parse(&json);
   let field = |key: &str| {
      payload
         .as_ref()
         .and_then(|payload| payload.get(key))
         .as_ref()
         .and_then(snowflake)
   };
   let (channel, server) = (field("channel_id"), field("guild_id"));
   let after = payload
      .as_ref()
      .and_then(|payload| payload.get("content"))
      .and_then(|content| content.text());
   let keep_off = STATE.with_borrow_mut(|state| {
      let (Some(channel), Some(before)) = (channel, before) else {
         return false;
      };
      if ignored(author, Some(channel), server) {
         return false;
      }
      match event {
         Event::MessageDelete => {
            state.log_delete(id, channel, server);
            true
         },
         _ => {
            if let Some(after) = &after {
               state.remember(id, Known { content: after.clone(), author });
               if *after != before {
                  state.log_edit(id, channel, server, &before);
               }
            }
            false
         },
      }
   });
   if !keep_off && let Err(err) = enqueue(event.name(), &json) {
      write(Level::Warn, &format!("message-logger: passing on {}: {err:?}", event.name()));
   }
}

fn forget(id: u64) {
   STATE.with_borrow_mut(|state| {
      let Some(at) = state.log.iter().position(|entry| entry.id == id) else {
         return;
      };
      if let Some(entry) = state.log.remove(at)
         && entry.deleted
      {
         let _ = enqueue(Event::MessageDelete.name(), &entry.delete_json());
      }
      state.save();
      state.redraw(id);
   });
}

struct MessageLogger;

#[ember_sdk::plugin(
   grants: [gateway, rewrite],
   tags: Hook,
   description: "Keeps deleted messages on screen in red and shows what edited messages said \
                 before. The log stays on this device",
   version: "1.0.0",
   author: "Ember, based on Vencord's MessageLogger by rushii, V, AutumnVN, Nickyux, \
            Kyuuhachi, sadan and f3tch",
)]
impl Plugin for MessageLogger {
   async fn init() -> Result<(), String> {
      define_settings();
      let all = || {
         Filter {
            channel: None,
            guild:   None,
            author:  None,
         }
      };
      let hooks = vec![
         subscribe(Hook::Created.into(), Event::MessageCreate.name(), all())
            .map_err(|err| err.name())?,
         intercept(Hook::Deleted.into(), Event::MessageDelete.name(), all())
            .map_err(|err| err.name())?,
         intercept(Hook::DeletedMany.into(), Event::MessageDeleteBulk.name(), all())
            .map_err(|err| err.name())?,
         intercept(Hook::Updated.into(), Event::MessageUpdate.name(), all())
            .map_err(|err| err.name())?,
      ];
      let text = decorate(Hook::Text.into(), Decoration::MessageText.name(), 0)?;
      let line = decorate(Hook::Line.into(), Decoration::MessageContent.name(), 0)?;
      let action = add_message_action(Hook::Forget.into(), &MessageAction {
         row:         Choice {
            label:  "Remove Message History".to_owned(),
            icon:   Some(Icon::Mana("TrashIcon".to_owned())),
            danger: true,
         },
         priority:    0,
         conditional: true,
         children:    Vec::new(),
      })
      .map_err(|err| err.name())?;
      let log = storage::get(LOG)
         .and_then(|text| Json::parse(&text))
         .map(|list| list.items().iter().filter_map(Entry::from_json).collect())
         .unwrap_or_default();
      STATE.with_borrow_mut(|state| {
         state.hooks = hooks;
         state.text = Some(text);
         state.line = Some(line);
         state._action = Some(action);
         state.log = log;
      });
      Ok(())
   }

   async fn gateway_event(_tag: Hook, payload: &Payload) {
      let (Some(id), Some(content)) = (payload.id(), payload.content()) else {
         return;
      };
      let author = author_of(payload);
      STATE.with_borrow_mut(|state| state.remember(id, Known { content, author }));
   }

   fn rewrite(tag: Hook, payload: &Payload) -> Verdict {
      let json = payload.json();
      STATE.with_borrow_mut(|state| {
         match tag {
            Hook::Deleted if on("logDeletes", true) => rewrite_delete(state, &json),
            Hook::DeletedMany if on("logDeletes", true) => {
               let channel = json.get("channel_id").map(|id| id.to_text()).unwrap_or_default();
               let server = json
                  .get("guild_id")
                  .map(|id| format!(",\"guild_id\":{}", id.to_text()))
                  .unwrap_or_default();
               for id in json.get("ids").map(|ids| ids.items()).unwrap_or_default() {
                  let one = format!("{{\"id\":{},\"channel_id\":{channel}{server}}}", id.to_text());
                  if let Some(one) = Json::parse(&one)
                     && rewrite_delete(state, &one) == Verdict::Keep
                  {
                     let _ = enqueue(Event::MessageDelete.name(), &one.to_text());
                  }
               }
               Verdict::Drop
            },
            Hook::Updated if on("logEdits", true) => rewrite_update(state, payload),
            _ => Verdict::Keep,
         }
      })
   }

   async fn deferred(_tag: Hook, id: u64) {
      release(id).await;
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      let entry = STATE.with_borrow(|state| state.log.iter().find(|entry| entry.id == id).cloned())?;
      match tag {
         Hook::Text if entry.deleted => {
            Some(Rendered {
               pieces: Vec::new(),
               tint:   Some(RED_TINT),
            })
         },
         Hook::Line => {
            let mut pieces = entry
               .edits
               .iter()
               .map(|before| {
                  Piece {
                     text:  format!("Before an edit: {before}\n"),
                     color: Some(MUTED),
                     icons: Vec::new(),
                  }
               })
               .collect::<Vec<_>>();
            if entry.deleted {
               pieces.push(Piece {
                  text:  "Deleted".to_owned(),
                  color: Some(RED),
                  icons: Vec::new(),
               });
            }
            (!pieces.is_empty()).then_some(Rendered {
               pieces,
               tint: None,
            })
         },
         _ => None,
      }
   }

   fn action_visible(_tag: Hook, message: &Message) -> bool {
      message.id().is_some_and(|id| {
         STATE.with_borrow(|state| state.log.iter().any(|entry| entry.id == id))
      })
   }

   async fn message_action(_tag: Hook, _child: Option<u32>, message: &Message) {
      if let Some(id) = message.id() {
         forget(id);
         toast("Removed its history");
      }
   }

   async fn setting_pressed(key: String) {
      if key != "clearLog" {
         return;
      }
      STATE.with_borrow_mut(|state| {
         for entry in std::mem::take(&mut state.log) {
            if entry.deleted {
               let _ = enqueue(Event::MessageDelete.name(), &entry.delete_json());
            }
            state.redraw(entry.id);
         }
         state.save();
      });
      toast("Cleared the message log");
   }

   async fn setting_changed(key: String, _value: Value) {
      if key == "maxMessages" {
         STATE.with_borrow_mut(|state| {
            state.trim();
            state.save();
         });
      }
   }
}

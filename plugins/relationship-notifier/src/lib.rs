//! Tells you when a friend, a group DM or a server removes you.
//!
//! A port of [Vencord's RelationshipNotifier](https://github.com/Vendicated/Vencord/tree/main/src/plugins/relationshipNotifier)
//! by nick. Vencord patches Discord's leave and unfriend functions to tell
//! your own removals apart; this port watches the requests Discord sends for
//! them instead. A notification can't open the profile, and "Notices" makes it
//! stay until dismissed rather than showing a bar at the top.

use std::{
   cell::RefCell,
   collections::{
      BTreeMap,
      BTreeSet,
   },
};

use ember::plugin::{
   discord::{
      Endpoint,
      Interceptor,
      Method,
      Pattern,
      Request,
      Route,
      observe,
   },
   entities::Body,
   gateway::{
      Filter,
      Payload,
      Subscription,
      subscribe,
   },
   host::{
      current_user,
      sleep,
   },
   json::Value,
   log::{
      Level,
      write,
   },
   storage,
   stores::{
      Cell,
      sql,
   },
   ui::notify,
};
use ember_sdk::Event;

#[derive(ember_sdk::Settings)]
struct Options {
   #[setting(
      key = "notices",
      title = "Keep on screen",
      description = "Keep each notification until you dismiss it, so you don't miss one",
      default = false
   )]
   notices:         bool,
   #[setting(
      key = "offlineRemovals",
      title = "Removals while away",
      description = "When Discord starts, tell you of removals that happened while it was closed",
      default = true
   )]
   offline:         bool,
   #[setting(
      key = "friends",
      title = "Friends",
      description = "Tell you when a friend removes you",
      default = true
   )]
   friends:         bool,
   #[setting(
      key = "friendRequestCancels",
      title = "Friend requests",
      description = "Tell you when someone takes back their friend request",
      default = true
   )]
   request_cancels: bool,
   #[setting(
      key = "servers",
      title = "Servers",
      description = "Tell you when you are removed from a server",
      default = true
   )]
   servers:         bool,
   #[setting(
      key = "groups",
      title = "Group DMs",
      description = "Tell you when you are removed from a group DM",
      default = true
   )]
   groups:          bool,
}

#[derive(Clone, Copy, PartialEq, Eq, ember_sdk::Tag)]
enum Hook {
   Ready,
   Joined,
   GuildGone,
   GroupGone,
   RelationshipGone,
   Left,
}

/// How long a removal waits for the request that shows it was the account's own.
const GRACE_MS: u32 = 1500;
/// How long after READY the cache is read, as Vencord waits after starting.
const SETTLE_MS: u32 = 5000;
const FRIEND: u64 = 1;
const INCOMING: u64 = 3;
const GROUP_DM: u64 = 3;

/// What the account is in and who it knows, as last seen.
#[derive(Default, PartialEq, Eq)]
struct Snapshot {
   servers:  BTreeMap<u64, String>,
   groups:   BTreeMap<u64, String>,
   friends:  BTreeSet<u64>,
   requests: BTreeSet<u64>,
}

impl Snapshot {
   fn is_empty(&self) -> bool {
      self.servers.is_empty()
         && self.groups.is_empty()
         && self.friends.is_empty()
         && self.requests.is_empty()
   }

   fn to_json(&self) -> String {
      let names = |map: &BTreeMap<u64, String>| {
         let pairs = map
            .iter()
            .map(|(id, name)| format!("\"{id}\":{}", quote(name)))
            .collect::<Vec<_>>();
         format!("{{{}}}", pairs.join(","))
      };
      let ids = |set: &BTreeSet<u64>| {
         let ids = set.iter().map(|id| format!("\"{id}\"")).collect::<Vec<_>>();
         format!("[{}]", ids.join(","))
      };
      format!(
         "{{\"servers\":{},\"groups\":{},\"friends\":{},\"requests\":{}}}",
         names(&self.servers),
         names(&self.groups),
         ids(&self.friends),
         ids(&self.requests),
      )
   }

   fn from_json(text: &str) -> Option<Self> {
      let json = Value::parse(text)?;
      let names = |key: &str| {
         json
            .get(key)
            .map(|map| {
               map.entries()
                  .into_iter()
                  .filter_map(|(id, name)| Some((id.parse().ok()?, name.text()?)))
                  .collect()
            })
            .unwrap_or_default()
      };
      let ids = |key: &str| {
         json
            .get(key)
            .map(|list| list.items().iter().filter_map(snowflake).collect())
            .unwrap_or_default()
      };
      Some(Self {
         servers:  names("servers"),
         groups:   names("groups"),
         friends:  ids("friends"),
         requests: ids("requests"),
      })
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

fn snowflake(value: &Value) -> Option<u64> {
   value
      .text()
      .and_then(|text| text.parse().ok())
      .or_else(|| value.unsigned())
}

#[derive(Default)]
struct State {
   seen:   Snapshot,
   /// Ids the account removed itself, waiting for the event that follows.
   own:    BTreeSet<u64>,
   _hooks: Vec<Subscription>,
   _watch: Vec<Interceptor>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::new(State::default());
}

fn key(me: u64) -> String {
   format!("seen-{me}")
}

fn text(cell: &Cell) -> Option<String> {
   match cell {
      Cell::Text(text) => Some(text.clone()),
      Cell::Blob(bytes) => String::from_utf8(bytes.clone()).ok(),
      Cell::Integer(n) => Some(n.to_string()),
      _ => None,
   }
}

async fn rows(query: &str) -> Vec<Value> {
   match sql(query.to_owned(), Vec::new()).await {
      Ok(rows) => {
         rows
            .rows
            .iter()
            .filter_map(|row| row.first().and_then(text))
            .filter_map(|text| Value::parse(&text))
            .collect()
      },
      Err(err) => {
         write(Level::Warn, &format!("relationship-notifier: reading the cache: {err}"));
         Vec::new()
      },
   }
}

async fn user_name(id: u64) -> String {
   let query = format!("SELECT CAST(v AS TEXT) FROM users WHERE k = '{id:020}'");
   rows(&query)
      .await
      .first()
      .and_then(|user| {
         let username = user.get("username").and_then(|name| name.text());
         user
            .get("global_name")
            .and_then(|name| name.text())
            .map(|global| {
               match &username {
                  Some(username) => format!("{global} ({username})"),
                  None => global,
               }
            })
            .or(username)
      })
      .unwrap_or_else(|| format!("user {id}"))
}

/// What the cache says the account is in and who it knows.
async fn read_cache() -> Snapshot {
   let mut now = Snapshot::default();
   // A guild row keeps its id in the key.
   for guild in rows("SELECT json_set(CAST(v AS TEXT), '$.ember_key', k) FROM guilds").await {
      let Some(id) = guild
         .get("ember_key")
         .as_ref()
         .and_then(snowflake)
         .or_else(|| guild.get("id").as_ref().and_then(snowflake))
      else {
         continue;
      };
      let name = guild
         .get("properties")
         .and_then(|props| props.get("name"))
         .or_else(|| guild.get("name"))
         .and_then(|name| name.text())
         .unwrap_or_else(|| format!("server {id}"));
      now.servers.insert(id, name);
   }
   for channel in rows("SELECT CAST(v AS TEXT) FROM channels").await {
      if channel.get("type").and_then(|kind| kind.unsigned()) != Some(GROUP_DM) {
         continue;
      }
      let Some(id) = channel.get("id").as_ref().and_then(snowflake) else {
         continue;
      };
      let name = channel
         .get("name")
         .and_then(|name| name.text())
         .filter(|name| !name.is_empty())
         .unwrap_or_else(|| "without a name".to_owned());
      now.groups.insert(id, name);
   }
   for relationship in rows("SELECT CAST(v AS TEXT) FROM relationships").await {
      let Some(id) = relationship.get("id").as_ref().and_then(snowflake) else {
         continue;
      };
      match relationship.get("type").and_then(|kind| kind.unsigned()) {
         Some(FRIEND) => {
            now.friends.insert(id);
         },
         Some(INCOMING) => {
            now.requests.insert(id);
         },
         _ => {},
      }
   }
   now
}

fn tell(title: &str) {
   notify(title, None, Options::load().notices);
}

/// Reads the cache again, and when `away` tells of what went missing since
/// the snapshot kept from the last time Discord ran.
async fn sync(away: bool) {
   let Some(me) = current_user() else {
      return;
   };
   let now = read_cache().await;
   if now.is_empty() {
      // The cache isn't loaded yet; an empty one would read as removals.
      return;
   }
   let before = if away {
      storage::get(&key(me)).and_then(|text| Snapshot::from_json(&text))
   } else {
      None
   };
   if let Some(before) = before
      && Options::load().offline
   {
      report_away(&before, &now).await;
   }
   if let Err(err) = storage::set(&key(me), &now.to_json()) {
      write(Level::Warn, &format!("relationship-notifier: keeping what it saw: {err}"));
   }
   STATE.with_borrow_mut(|state| state.seen = now);
}

async fn report_away(before: &Snapshot, now: &Snapshot) {
   let options = Options::load();
   if options.groups {
      for (id, name) in &before.groups {
         if !now.groups.contains_key(id) {
            tell(&format!("You are no longer in the group {name}"));
         }
      }
   }
   if options.servers {
      for (id, name) in &before.servers {
         if !now.servers.contains_key(id) {
            tell(&format!("You are no longer in the server {name}"));
         }
      }
   }
   if options.friends {
      for id in before.friends.difference(&now.friends) {
         tell(&format!("You are no longer friends with {}", user_name(*id).await));
      }
   }
   if options.request_cancels {
      for id in before.requests.difference(&now.requests) {
         if !now.friends.contains(id) {
            tell(&format!(
               "The friend request from {} was taken back",
               user_name(*id).await
            ));
         }
      }
   }
}

/// Whether the account removed `id` itself, which forgets it.
async fn own(id: u64) -> bool {
   sleep(GRACE_MS).await;
   STATE.with_borrow_mut(|state| state.own.remove(&id))
}

async fn server_gone(json: &Value) {
   let Some(id) = json.get("id").as_ref().and_then(snowflake) else {
      return;
   };
   // An outage, not a removal.
   if json.get("unavailable").and_then(|flag| flag.boolean()) == Some(true) {
      return;
   }
   let name = STATE.with_borrow_mut(|state| state.seen.servers.remove(&id));
   if own(id).await || !Options::load().servers {
      return;
   }
   if let Some(name) = name {
      tell(&format!("You were removed from the server {name}"));
   }
}

async fn group_gone(json: &Value) {
   if json.get("type").and_then(|kind| kind.unsigned()) != Some(GROUP_DM) {
      return;
   }
   let Some(id) = json.get("id").as_ref().and_then(snowflake) else {
      return;
   };
   let name = STATE.with_borrow_mut(|state| state.seen.groups.remove(&id));
   if own(id).await || !Options::load().groups {
      return;
   }
   if let Some(name) = name {
      tell(&format!("You were removed from the group {name}"));
   }
}

async fn relationship_gone(json: &Value) {
   let Some(id) = json.get("id").as_ref().and_then(snowflake) else {
      return;
   };
   let kind = json.get("type").and_then(|kind| kind.unsigned());
   STATE.with_borrow_mut(|state| {
      state.seen.friends.remove(&id);
      state.seen.requests.remove(&id);
   });
   if own(id).await {
      return;
   }
   let options = Options::load();
   match kind {
      Some(FRIEND) if options.friends => {
         tell(&format!("{} removed you as a friend", user_name(id).await));
      },
      Some(INCOMING) if options.request_cancels => {
         tell(&format!("The friend request from {} was taken back", user_name(id).await));
      },
      _ => {},
   }
}

fn watch(prefix: &str) -> Interceptor {
   observe(u32::from(Hook::Left), &Route {
      method:   Some(Method::Delete),
      endpoint: Endpoint::Path(Pattern {
         prefix: prefix.to_owned(),
         suffix: None,
      }),
   })
}

struct RelationshipNotifier;

#[ember_sdk::plugin(
   settings: Options,
   grants: [gateway, discord_read],
   tags: Hook,
   description: "Tells you when a friend, a group DM or a server removes you",
   version: "1.0.0",
   author: "Ember, based on Vencord's RelationshipNotifier by nick",
)]
impl Plugin for RelationshipNotifier {
   async fn init() -> Result<(), String> {
      let all = || {
         Filter {
            channel: None,
            guild:   None,
            author:  None,
         }
      };
      let mut hooks = Vec::new();
      for (hook, event) in [
         (Hook::Ready, Event::Ready),
         (Hook::Joined, Event::GuildCreate),
         (Hook::Joined, Event::ChannelCreate),
         (Hook::Joined, Event::RelationshipAdd),
         (Hook::GuildGone, Event::GuildDelete),
         (Hook::GroupGone, Event::ChannelDelete),
         (Hook::RelationshipGone, Event::RelationshipRemove),
      ] {
         hooks.push(subscribe(hook.into(), event.name(), all()).map_err(|err| err.name())?);
      }
      let watch = vec![
         watch("/users/@me/guilds/"),
         watch("/users/@me/relationships/"),
         watch("/channels/"),
      ];
      STATE.with_borrow_mut(|state| {
         state._hooks = hooks;
         state._watch = watch;
      });
      sync(true).await;
      Ok(())
   }

   async fn gateway_event(tag: Hook, payload: &Payload) {
      let json = payload.json();
      match tag {
         Hook::Ready => {
            sleep(SETTLE_MS).await;
            sync(true).await;
         },
         Hook::Joined => {
            sleep(GRACE_MS).await;
            sync(false).await;
         },
         Hook::GuildGone => server_gone(&json).await,
         Hook::GroupGone => group_gone(&json).await,
         Hook::RelationshipGone => relationship_gone(&json).await,
         Hook::Left => {},
      }
   }

   async fn discord_response(_tag: Hook, request: Request, status: u16, _body: &Body) {
      if !(200..300).contains(&status) {
         return;
      }
      let path = request.path.split('?').next().unwrap_or_default();
      if let Some(id) = path.rsplit('/').next().and_then(|id| id.parse().ok()) {
         STATE.with_borrow_mut(|state| state.own.insert(id));
      }
   }
}

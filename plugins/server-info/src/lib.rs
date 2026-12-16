//! Shows facts about a server, and which of your friends and blocked users are
//! in it, from the menu on the server.
//!
//! A port of [Vencord's ServerInfo](https://github.com/Vendicated/Vencord/tree/main/src/plugins/serverInfo)
//! by Ven and Nuckyz. The lists only hold members Discord has loaded, ignored
//! users aren't listed, and the icon and banner don't open in a viewer.
//! Desktop only: phones have no menu on servers.

use std::{
   cell::RefCell,
   collections::BTreeSet,
};

use ember::plugin::{
   discord,
   host::{
      current_user,
      local_offset,
   },
   json::Value,
   stores::{
      Cell,
      sql,
   },
   ui::{
      Action,
      Align,
      Choice,
      Component,
      MenuAction,
      MenuTarget,
      Mounted,
      Node,
      Space,
      Stack,
      Text,
      TextStyle,
      add_menu_action,
      open_page,
      toast,
   },
};

const DISCORD_EPOCH: u64 = 1_420_070_400_000;
const FRIEND: u64 = 1;
const BLOCKED: u64 = 2;
const LEVELS: [&str; 5] = ["None", "Low", "Medium", "High", "Highest"];

#[derive(Default)]
struct State {
   row:  Option<Action>,
   page: Option<Mounted>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::new(State::default());
}

fn cell_text(cell: &Cell) -> Option<String> {
   match cell {
      Cell::Text(text) => Some(text.clone()),
      Cell::Blob(bytes) => String::from_utf8(bytes.clone()).ok(),
      Cell::Integer(n) => Some(n.to_string()),
      _ => None,
   }
}

async fn column(query: &str, args: Vec<String>) -> Vec<String> {
   sql(query.to_owned(), args)
      .await
      .map(|rows| {
         rows
            .rows
            .iter()
            .filter_map(|row| row.first().and_then(cell_text))
            .collect()
      })
      .unwrap_or_default()
}

fn snowflake(value: &Value) -> Option<u64> {
   value
      .text()
      .and_then(|text| text.parse().ok())
      .or_else(|| value.unsigned())
}

/// Days since 1970-01-01 as a civil date, after Howard Hinnant's algorithm.
fn civil(days: i64) -> (i64, u32, u32) {
   let z = days + 719_468;
   let era = z.div_euclid(146_097);
   let doe = z.rem_euclid(146_097);
   let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
   let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
   let mp = (5 * doy + 2) / 153;
   let day = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
   let month = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
   let year = yoe + era * 400 + i64::from(month <= 2);
   (year, month, day)
}

/// `ms` since the Unix epoch, in the device's local time.
fn when(ms: u64) -> String {
   let offset = local_offset(ms).map_or(0, i64::from);
   let local = i64::try_from(ms / 1000).unwrap_or(i64::MAX) + offset;
   let (year, month, day) = civil(local.div_euclid(86_400));
   let seconds = local.rem_euclid(86_400);
   format!(
      "{year}-{month:02}-{day:02} {:02}:{:02}",
      seconds / 3600,
      seconds % 3600 / 60
   )
}

async fn user_name(id: u64) -> String {
   let found = column(
      "SELECT CAST(v AS TEXT) FROM users WHERE k = ? LIMIT 1",
      vec![format!("{id:020}")],
   )
   .await;
   found
      .first()
      .and_then(|text| Value::parse(text))
      .and_then(|user| {
         user
            .get("global_name")
            .and_then(|name| name.text())
            .or_else(|| user.get("username").and_then(|name| name.text()))
      })
      .unwrap_or_else(|| format!("user {id}"))
}

/// What the server's page lists, in order.
struct Facts {
   name:    String,
   fields:  Vec<(&'static str, String)>,
   friends: Vec<String>,
   blocked: Vec<String>,
}

async fn facts(server: u64) -> Facts {
   let cached = column(
      "SELECT CAST(v AS TEXT) FROM guilds WHERE k = ? LIMIT 1",
      vec![format!("{server:020}")],
   )
   .await
   .first()
   .and_then(|text| Value::parse(text));
   let remote = match discord::get(format!("/guilds/{server}?with_counts=true")).await {
      Ok(response) if response.status == 200 => Value::parse(&response.body),
      _ => None,
   };
   let get = |key: &str| {
      remote.as_ref().and_then(|guild| guild.get(key)).or_else(|| {
         cached.as_ref().and_then(|guild| {
            guild
               .get("properties")
               .and_then(|props| props.get(key))
               .or_else(|| guild.get(key))
         })
      })
   };
   let name = get("name")
      .and_then(|name| name.text())
      .unwrap_or_else(|| format!("server {server}"));
   let me = current_user();
   let owner = match get("owner_id").as_ref().and_then(snowflake) {
      Some(owner) if Some(owner) == me => "You".to_owned(),
      Some(owner) => user_name(owner).await,
      None => "-".to_owned(),
   };
   let joined = cached
      .as_ref()
      .and_then(|guild| guild.get("joined_at_ms"))
      .and_then(|at| at.unsigned())
      .filter(|&at| at > 0)
      .map_or_else(|| "-".to_owned(), when);
   let level = get("verification_level")
      .and_then(|level| level.unsigned())
      .and_then(|level| LEVELS.get(usize::try_from(level).ok()?))
      .map_or("?", |level| level);
   let boosts = get("premium_subscription_count")
      .and_then(|count| count.unsigned())
      .unwrap_or(0);
   let tier = get("premium_tier")
      .and_then(|tier| tier.unsigned())
      .unwrap_or(0);
   let mut fields = vec![
      ("Server Owner", owner),
      ("Created At", when((server >> 22) + DISCORD_EPOCH)),
      ("Joined At", joined),
      (
         "Vanity Link",
         get("vanity_url_code")
            .and_then(|code| code.text())
            .map_or_else(|| "-".to_owned(), |code| format!("discord.gg/{code}")),
      ),
      (
         "Preferred Locale",
         get("preferred_locale")
            .and_then(|locale| locale.text())
            .unwrap_or_else(|| "-".to_owned()),
      ),
      ("Verification Level", level.to_owned()),
      ("Server Boosts", format!("{boosts} (Level {tier})")),
   ];
   if let Some(members) = get("approximate_member_count").and_then(|count| count.unsigned()) {
      fields.push(("Members", members.to_string()));
   }

   let members = column(
      "SELECT substr(k, 22) FROM members WHERE substr(k, 1, 20) = ?",
      vec![format!("{server:020}")],
   )
   .await
   .iter()
   .filter_map(|id| id.parse::<u64>().ok())
   .collect::<BTreeSet<_>>();
   let mut friends = Vec::new();
   let mut blocked = Vec::new();
   for text in column("SELECT CAST(v AS TEXT) FROM relationships", Vec::new()).await {
      let Some(relationship) = Value::parse(&text) else {
         continue;
      };
      let Some(id) = relationship.get("id").as_ref().and_then(snowflake) else {
         continue;
      };
      if !members.contains(&id) {
         continue;
      }
      match relationship.get("type").and_then(|kind| kind.unsigned()) {
         Some(FRIEND) => friends.push(user_name(id).await),
         Some(BLOCKED) => blocked.push(user_name(id).await),
         _ => {},
      }
   }
   friends.sort();
   blocked.sort();
   Facts {
      name,
      fields,
      friends,
      blocked,
   }
}

fn node(tag: u32, component: &Component) -> Result<Node, String> {
   Node::create(tag, component).map_err(|err| err.name().to_owned())
}

fn text(value: &str, style: TextStyle) -> Result<Node, String> {
   node(0, &Component::Text(Text {
      value: value.to_owned(),
      style,
      color: None,
   }))
}

fn column_stack() -> Component {
   Component::Column(Stack {
      gap:   Space::Md,
      align: Align::Stretch,
      wrap:  false,
   })
}

fn show(facts: &Facts) -> Result<(), String> {
   let root = node(1, &column_stack())?;
   for (name, value) in &facts.fields {
      root.insert(&text(name, TextStyle::Label)?, None);
      root.insert(&text(value, TextStyle::Body)?, None);
   }
   for (title, people) in [("Friends", &facts.friends), ("Blocked Users", &facts.blocked)] {
      root.insert(&text(&format!("{title} ({})", people.len()), TextStyle::Heading)?, None);
      if people.is_empty() {
         root.insert(&text("None that Discord has loaded", TextStyle::Muted)?, None);
      }
      for person in people {
         root.insert(&text(person, TextStyle::Body)?, None);
      }
   }
   let mounted = open_page(&facts.name, &root).map_err(|err| err.name())?;
   STATE.with_borrow_mut(|state| state.page = Some(mounted));
   Ok(())
}

struct ServerInfo;

#[ember_sdk::plugin(
   grants: [gateway, discord_read],
   platform: ["desktop"],
   description: "Adds Server Info to the menu on a server, with its owner, dates, boosts and \
                 the friends you have in it (Desktop)",
   version: "1.0.0",
   author: "Ember, based on Vencord's ServerInfo by Ven and Nuckyz",
)]
impl Plugin for ServerInfo {
   async fn init() -> Result<(), String> {
      let row = add_menu_action(0, MenuTarget::Guild, &MenuAction {
         row:         Choice {
            label:  "Server Info".to_owned(),
            icon:   None,
            danger: false,
         },
         priority:    0,
         conditional: false,
         children:    Vec::new(),
      })
      .map_err(|err| err.name())?;
      STATE.with_borrow_mut(|state| state.row = Some(row));
      Ok(())
   }

   async fn menu_action(_tag: u32, _child: Option<u32>, _target: MenuTarget, id: u64) {
      if let Err(err) = show(&facts(id).await) {
         toast(&format!("Couldn't open the server info: {err}"));
      }
   }
}

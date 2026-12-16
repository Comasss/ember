//! Shows the permissions of a member, the overwrites of a channel and the
//! roles of a server, from the menu on each.
//!
//! A port of [Vencord's PermissionsViewer](https://github.com/Vendicated/Vencord/tree/main/src/plugins/permissionsViewer)
//! by Nuckyz and Ven. The menu on a person shows their permissions in the
//! server open on screen, as Ember's menus don't say which server a person was
//! right clicked in. There is no button in the profile popout. Desktop only:
//! phones have no menus on people, channels or servers.

use std::{
   cell::RefCell,
   collections::BTreeMap,
};

use ember::plugin::{
   discord,
   host::current_user,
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
      current_place,
      open_page,
      toast,
   },
};

#[derive(Clone, Copy, PartialEq, Eq, ember_sdk::Choice)]
enum Order {
   #[choice(value = "highest", label = "Highest role")]
   Highest,
   #[choice(value = "lowest", label = "Lowest role")]
   Lowest,
}

#[derive(ember_sdk::Settings)]
struct Options {
   #[setting(
      key = "permissionsSortOrder",
      title = "Credit to",
      description = "Which of a member's roles a permission is shown as coming from, when \
                     several give it",
      default = Order::Highest
   )]
   order: Order,
}

#[derive(Clone, Copy, PartialEq, Eq, ember_sdk::Tag)]
enum Hook {
   User,
   Channel,
   Server,
}

const ADMINISTRATOR: u32 = 3;

/// Discord's permission bits and their names in its role settings.
const NAMES: [(u32, &str); 51] = [
   (0, "Create Invite"),
   (1, "Kick Members"),
   (2, "Ban Members"),
   (3, "Administrator"),
   (4, "Manage Channels"),
   (5, "Manage Server"),
   (6, "Add Reactions"),
   (7, "View Audit Log"),
   (8, "Priority Speaker"),
   (9, "Video"),
   (10, "View Channels"),
   (11, "Send Messages"),
   (12, "Send Text-to-Speech Messages"),
   (13, "Manage Messages"),
   (14, "Embed Links"),
   (15, "Attach Files"),
   (16, "Read Message History"),
   (17, "Mention @everyone, @here and All Roles"),
   (18, "Use External Emoji"),
   (19, "View Server Insights"),
   (20, "Connect"),
   (21, "Speak"),
   (22, "Mute Members"),
   (23, "Deafen Members"),
   (24, "Move Members"),
   (25, "Use Voice Activity"),
   (26, "Change Nickname"),
   (27, "Manage Nicknames"),
   (28, "Manage Roles"),
   (29, "Manage Webhooks"),
   (30, "Manage Expressions"),
   (31, "Use Application Commands"),
   (32, "Request to Speak"),
   (33, "Manage Events"),
   (34, "Manage Threads"),
   (35, "Create Public Threads"),
   (36, "Create Private Threads"),
   (37, "Use External Stickers"),
   (38, "Send Messages in Threads"),
   (39, "Use Activities"),
   (40, "Time Out Members"),
   (41, "View Creator Monetization Analytics"),
   (42, "Use Soundboard"),
   (43, "Create Expressions"),
   (44, "Create Events"),
   (45, "Use External Sounds"),
   (46, "Send Voice Messages"),
   (49, "Create Polls"),
   (50, "Use External Apps"),
   (51, "Pin Messages"),
   (52, "Bypass Slowmode"),
];

fn names(bits: u64) -> Vec<String> {
   (0..64)
      .filter(|bit| bits & (1 << bit) != 0)
      .map(|bit| {
         NAMES
            .iter()
            .find(|(known, _)| *known == bit)
            .map_or_else(|| format!("Permission bit {bit}"), |(_, name)| (*name).to_owned())
      })
      .collect()
}

fn listed(bits: u64) -> String {
   if bits == 0 {
      "None".to_owned()
   } else {
      names(bits).join(", ")
   }
}

#[derive(Default)]
struct State {
   rows: Vec<Action>,
   page: Option<Mounted>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::new(State::default());
}

struct Role {
   id:       u64,
   name:     String,
   bits:     u64,
   position: i64,
}

fn snowflake(value: &Value) -> Option<u64> {
   value
      .text()
      .and_then(|text| text.parse().ok())
      .or_else(|| value.unsigned())
}

fn bits(value: Option<Value>) -> u64 {
   value
      .and_then(|bits| bits.text().and_then(|text| text.parse().ok()).or_else(|| bits.unsigned()))
      .unwrap_or(0)
}

async fn read(path: String) -> Result<Value, String> {
   let response = discord::get(path).await.map_err(|err| err.name().to_owned())?;
   if response.status != 200 {
      return Err(format!("Discord answered {}", response.status));
   }
   Value::parse(&response.body).ok_or_else(|| "Discord answered something unreadable".to_owned())
}

/// Server `server`'s roles, highest first.
async fn roles(server: u64) -> Result<Vec<Role>, String> {
   let mut roles = read(format!("/guilds/{server}/roles"))
      .await?
      .items()
      .iter()
      .filter_map(|role| {
         Some(Role {
            id:       role.get("id").as_ref().and_then(snowflake)?,
            name:     role.get("name").and_then(|name| name.text()).unwrap_or_default(),
            bits:     bits(role.get("permissions")),
            position: role.get("position").and_then(|at| at.integer()).unwrap_or(0),
         })
      })
      .collect::<Vec<_>>();
   roles.sort_by(|a, b| b.position.cmp(&a.position).then(b.id.cmp(&a.id)));
   Ok(roles)
}

fn cell_text(cell: &Cell) -> Option<String> {
   match cell {
      Cell::Text(text) => Some(text.clone()),
      Cell::Blob(bytes) => String::from_utf8(bytes.clone()).ok(),
      _ => None,
   }
}

async fn cached(query: &str, key: String) -> Option<Value> {
   let rows = sql(query.to_owned(), vec![key]).await.ok()?;
   let text = rows.rows.first()?.first().and_then(cell_text)?;
   Value::parse(&text)
}

async fn user_name(id: u64) -> String {
   if Some(id) == current_user() {
      return "You".to_owned();
   }
   cached("SELECT CAST(v AS TEXT) FROM users WHERE k = ? LIMIT 1", format!("{id:020}"))
      .await
      .and_then(|user| {
         user
            .get("global_name")
            .and_then(|name| name.text())
            .or_else(|| user.get("username").and_then(|name| name.text()))
      })
      .unwrap_or_else(|| format!("user {id}"))
}

/// A page: a title, then sections of a heading and lines.
struct Sheet {
   title:    String,
   sections: Vec<(String, Vec<String>)>,
}

fn node(component: &Component) -> Result<Node, String> {
   Node::create(0, component).map_err(|err| err.name().to_owned())
}

fn text(value: &str, style: TextStyle) -> Result<Node, String> {
   node(&Component::Text(Text {
      value: value.to_owned(),
      style,
      color: None,
   }))
}

fn show(sheet: &Sheet) -> Result<(), String> {
   let root = node(&Component::Column(Stack {
      gap:   Space::Md,
      align: Align::Stretch,
      wrap:  false,
   }))?;
   for (heading, lines) in &sheet.sections {
      root.insert(&text(heading, TextStyle::Heading)?, None);
      for line in lines {
         root.insert(&text(line, TextStyle::Body)?, None);
      }
   }
   let mounted = open_page(&sheet.title, &root).map_err(|err| err.name())?;
   STATE.with_borrow_mut(|state| state.page = Some(mounted));
   Ok(())
}

async fn server_sheet(server: u64) -> Result<Sheet, String> {
   let name = read(format!("/guilds/{server}"))
      .await
      .ok()
      .and_then(|guild| guild.get("name").and_then(|name| name.text()))
      .unwrap_or_else(|| format!("server {server}"));
   let sections = roles(server)
      .await?
      .into_iter()
      .map(|role| {
         let line = if role.bits & (1 << ADMINISTRATOR) != 0 {
            "Administrator: every permission".to_owned()
         } else {
            listed(role.bits)
         };
         (role.name, vec![line])
      })
      .collect();
   Ok(Sheet {
      title: format!("{name} · roles"),
      sections,
   })
}

async fn member_sheet(server: u64, user: u64) -> Result<Sheet, String> {
   let member = cached(
      "SELECT CAST(v AS TEXT) FROM members WHERE k = ? LIMIT 1",
      format!("{server:020}:{user:020}"),
   )
   .await
   .ok_or("They aren't a member of the server open on screen, as far as Discord has loaded")?;
   let theirs = member
      .get("roles")
      .map(|ids| ids.items().iter().filter_map(snowflake).collect::<Vec<_>>())
      .unwrap_or_default();
   let mut held = roles(server)
      .await?
      .into_iter()
      .filter(|role| role.id == server || theirs.contains(&role.id))
      .collect::<Vec<_>>();
   if Options::load().order == Order::Lowest {
      held.reverse();
   }
   let owner = read(format!("/guilds/{server}"))
      .await
      .ok()
      .and_then(|guild| guild.get("owner_id").as_ref().and_then(snowflake));
   let total = held.iter().fold(0, |all, role| all | role.bits);
   let mut from = BTreeMap::new();
   for role in &held {
      for bit in 0..64 {
         if role.bits & (1 << bit) != 0 {
            from.entry(bit).or_insert_with(|| role.name.clone());
         }
      }
   }
   let mut permissions = Vec::new();
   if owner == Some(user) {
      permissions.push("Every permission, as the server's owner".to_owned());
   } else if total & (1 << ADMINISTRATOR) != 0 {
      permissions.push(format!(
         "Every permission, as Administrator from {}",
         from.get(&ADMINISTRATOR).cloned().unwrap_or_default()
      ));
   }
   for (bit, role) in &from {
      permissions.push(format!("{}: from {role}", names(1 << bit).concat()));
   }
   if permissions.is_empty() {
      permissions.push("None".to_owned());
   }
   let nick = member.get("nick").and_then(|nick| nick.text());
   let title = match nick {
      Some(nick) => nick,
      None => user_name(user).await,
   };
   Ok(Sheet {
      title:    format!("{title} · permissions"),
      sections: vec![
         ("Roles".to_owned(), held.iter().map(|role| role.name.clone()).collect()),
         ("Permissions".to_owned(), permissions),
      ],
   })
}

async fn channel_sheet(channel: u64) -> Result<Sheet, String> {
   let room = read(format!("/channels/{channel}")).await?;
   let server = room
      .get("guild_id")
      .as_ref()
      .and_then(snowflake)
      .or_else(|| current_place().guild);
   let names = match server {
      Some(server) => {
         roles(server)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|role| (role.id, role.name))
            .collect::<BTreeMap<_, _>>()
      },
      None => BTreeMap::new(),
   };
   let mut sections = Vec::new();
   let overwrites = room
      .get("permission_overwrites")
      .map(|list| list.items())
      .unwrap_or_default();
   for overwrite in overwrites {
      let Some(id) = overwrite.get("id").as_ref().and_then(snowflake) else {
         continue;
      };
      let who = if overwrite.get("type").and_then(|kind| kind.unsigned()) == Some(1) {
         user_name(id).await
      } else {
         names.get(&id).cloned().unwrap_or_else(|| format!("role {id}"))
      };
      sections.push((who, vec![
         format!("Allowed: {}", listed(bits(overwrite.get("allow")))),
         format!("Denied: {}", listed(bits(overwrite.get("deny")))),
      ]));
   }
   if sections.is_empty() {
      sections.push((
         "No overwrites".to_owned(),
         vec!["It follows the server's roles".to_owned()],
      ));
   }
   let name = room
      .get("name")
      .and_then(|name| name.text())
      .unwrap_or_else(|| format!("channel {channel}"));
   Ok(Sheet {
      title: format!("#{name} · permissions"),
      sections,
   })
}

fn row(tag: Hook, target: MenuTarget, conditional: bool) -> Result<Action, String> {
   add_menu_action(tag.into(), target, &MenuAction {
      row: Choice {
         label:  "View Permissions".to_owned(),
         icon:   None,
         danger: false,
      },
      priority: 0,
      conditional,
      children: Vec::new(),
   })
   .map_err(|err| err.name().to_owned())
}

struct PermissionsViewer;

#[ember_sdk::plugin(
   settings: Options,
   grants: [gateway, discord_read],
   tags: Hook,
   platform: ["desktop"],
   description: "Adds View Permissions to the menus on people, channels and servers (Desktop)",
   version: "1.0.0",
   author: "Ember, based on Vencord's PermissionsViewer by Nuckyz and Ven",
)]
impl Plugin for PermissionsViewer {
   async fn init() -> Result<(), String> {
      let rows = vec![
         row(Hook::User, MenuTarget::User, true)?,
         row(Hook::Channel, MenuTarget::Channel, false)?,
         row(Hook::Server, MenuTarget::Guild, false)?,
      ];
      STATE.with_borrow_mut(|state| state.rows = rows);
      Ok(())
   }

   fn menu_action_visible(tag: Hook, _target: MenuTarget, _id: u64) -> bool {
      tag != Hook::User || current_place().guild.is_some()
   }

   async fn menu_action(tag: Hook, _child: Option<u32>, _target: MenuTarget, id: u64) {
      let sheet = match tag {
         Hook::Server => server_sheet(id).await,
         Hook::Channel => channel_sheet(id).await,
         Hook::User => {
            match current_place().guild {
               Some(server) => member_sheet(server, id).await,
               None => Err("Open a server to see someone's permissions in it".to_owned()),
            }
         },
      };
      if let Err(err) = sheet.and_then(|sheet| show(&sheet)) {
         toast(&err);
      }
   }
}

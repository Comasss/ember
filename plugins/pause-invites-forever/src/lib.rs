//! Pause a server's invites with no end date.
//!
//! From [Vencord's PauseInvitesForever](https://github.com/Vendicated/Vencord/tree/main/src/plugins/pauseInvitesForever)
//! by Dolfies and amia. Vencord adds "Pause Indefinitely" to Discord's own
//! pause invites dialog; here it is "Pause Invites Indefinitely" in a
//! server's menu, which asks first. Discord's server settings resume them.
//! The row shows on servers this device has not seen paused, and the server
//! is read again before the change, so nothing happens without the Manage
//! Server permission or when invites are already paused.

use std::{
   cell::RefCell,
   collections::BTreeSet,
};

use ember::plugin::{
   discord::get,
   discord_write::{
      Write,
      WriteMethod,
      send,
   },
   host::current_user,
   json::Value,
   stores::{
      Cell,
      sql,
   },
   types::Icon,
   ui::{
      Action,
      Choice,
      MenuAction,
      MenuTarget,
      add_menu_action,
      choose,
      toast,
   },
};

const PAUSED: &str = "INVITES_DISABLED";
const ADMINISTRATOR: u64 = 1 << 3;
const MANAGE_GUILD: u64 = 1 << 5;

#[derive(Default)]
struct State {
   _row:   Option<Action>,
   /// Servers seen with their invites paused.
   paused: BTreeSet<u64>,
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

fn texts(value: Option<Value>) -> Vec<String> {
   value.map_or_else(Vec::new, |list| {
      list.items().iter().filter_map(Value::text).collect()
   })
}

/// The ids of the roles the account holds in `server`, as Discord's cache
/// has them.
async fn my_roles(server: u64, me: u64) -> Option<Vec<u64>> {
   let rows = sql(
      "SELECT CAST(v AS TEXT) FROM members WHERE k = ? LIMIT 1".to_owned(),
      vec![format!("{server:020}:{me:020}")],
   )
   .await
   .ok()?;
   let text = match rows.rows.first()?.first()? {
      Cell::Text(text) => text.clone(),
      Cell::Blob(bytes) => String::from_utf8(bytes.clone()).ok()?,
      _ => return None,
   };
   let member = Value::parse(&text)?;
   Some(
      member
         .get("roles")
         .map(|ids| ids.items().iter().filter_map(snowflake).collect())
         .unwrap_or_default(),
   )
}

/// Whether the account may change `guild`'s settings. `None` when it can't
/// tell, in which case Discord decides.
async fn may_manage(server: u64, guild: &Value) -> Option<bool> {
   let me = current_user()?;
   if guild.get("owner_id").as_ref().and_then(snowflake) == Some(me) {
      return Some(true);
   }
   let held = my_roles(server, me).await?;
   let bits = guild
      .get("roles")?
      .items()
      .iter()
      .filter(|role| {
         role
            .get("id")
            .as_ref()
            .and_then(snowflake)
            .is_some_and(|id| id == server || held.contains(&id))
      })
      .filter_map(|role| role.get("permissions")?.text()?.parse::<u64>().ok())
      .fold(0, |all, bits| all | bits);
   Some(bits & (ADMINISTRATOR | MANAGE_GUILD) != 0)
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

async fn pause(server: u64) -> &'static str {
   let Some(guild) = get(format!("/guilds/{server}"))
      .await
      .ok()
      .filter(|response| response.status == 200)
      .and_then(|response| Value::parse(&response.body))
   else {
      return "Couldn't read the server";
   };
   // Without them the change would drop the server's other features.
   let Some(features) = guild.get("features").map(Some).map(texts) else {
      return "Couldn't read the server";
   };
   if features.iter().any(|feature| feature == PAUSED) {
      STATE.with_borrow_mut(|state| state.paused.insert(server));
      return "Invites are already paused";
   }
   if may_manage(server, &guild).await == Some(false) {
      return "Pausing invites needs the Manage Server permission";
   }
   let name = guild.get("name").and_then(|name| name.text()).unwrap_or_default();
   let confirm = Choice {
      label:  "Pause Invites".to_owned(),
      icon:   None,
      danger: true,
   };
   let asked = choose(
      Some(format!("Pause invites to {name} indefinitely?")),
      Some("Nobody can join with an invite until invites are resumed in the server's settings".to_owned()),
      vec![confirm],
   )
   .await;
   if asked != Some(0) {
      return "";
   }
   let body = features
      .iter()
      .map(String::as_str)
      .chain([PAUSED])
      .map(quote)
      .collect::<Vec<_>>()
      .join(",");
   let sent = send(Write {
      method: WriteMethod::Patch,
      path:   format!("/guilds/{server}"),
      body:   Some(format!("{{\"features\":[{body}]}}")),
   })
   .await;
   match sent {
      Ok(response) if (200..300).contains(&response.status) => {
         STATE.with_borrow_mut(|state| state.paused.insert(server));
         "Invites are paused until you resume them"
      },
      Ok(response) if response.status == 403 => {
         "Pausing invites needs the Manage Server permission"
      },
      _ => "Couldn't pause invites",
   }
}

struct PauseInvitesForever;

#[ember_sdk::plugin(
   grants: [gateway, discord_read, discord_write],
   platform: ["desktop"],
   description: "Pause a server's invites with no end date, from its menu",
   version: "1.0.0",
   author: "Ember, based on Vencord's PauseInvitesForever by Dolfies and amia",
)]
impl Plugin for PauseInvitesForever {
   async fn init() -> Result<(), String> {
      let row = add_menu_action(0, MenuTarget::Guild, &MenuAction {
         row:         Choice {
            label:  "Pause Invites Indefinitely".to_owned(),
            icon:   Some(Icon::Mana("LinkIcon".to_owned())),
            danger: false,
         },
         priority:    0,
         conditional: true,
         children:    Vec::new(),
      })
      .map_err(|err| err.name())?;
      STATE.with_borrow_mut(|state| state._row = Some(row));
      Ok(())
   }

   fn menu_action_visible(_tag: u32, target: MenuTarget, id: u64) -> bool {
      target == MenuTarget::Guild && STATE.with_borrow(|state| !state.paused.contains(&id))
   }

   async fn menu_action(_tag: u32, _child: Option<u32>, _target: MenuTarget, id: u64) {
      let said = pause(id).await;
      if !said.is_empty() {
         toast(said);
      }
   }
}

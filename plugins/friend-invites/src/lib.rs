//! Create, list and revoke friend invite links with a slash command.
//!
//! From [Vencord's FriendInvites](https://github.com/Vendicated/Vencord/tree/main/src/plugins/friendInvites)
//! by afn and Dziurwa. Vencord's three commands, "create friend invite",
//! "view friend invites" and "revoke friend invites", are the subcommands
//! `/friendinvites create`, `view` and `revoke` here, since a command's name
//! takes no spaces. The answers are shown only to you.

use std::cell::RefCell;

use ember::plugin::{
   commands::{
      Branch,
      Command,
      CommandShape,
      Invocation,
      Outcome,
      Subcommand,
      declare_command,
   },
   discord::get,
   discord_write::{
      Write,
      WriteMethod,
      send,
   },
   json::{
      Kind,
      Value,
   },
   types::Place,
};

const INVITES: &str = "/users/@me/invites";

thread_local! {
   static COMMAND: RefCell<Option<Command>> = const { RefCell::new(None) };
}

fn leaf(name: &str, description: &str) -> Branch {
   Branch::Subcommand(Subcommand {
      name:        name.to_owned(),
      description: description.to_owned(),
      options:     Vec::new(),
   })
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
   let year = if month <= 2 { year - 1 } else { year };
   let era = year.div_euclid(400);
   let of_era = year - era * 400;
   let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
   let of_cycle = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
   era * 146_097 + of_cycle - 719_468
}

/// Seconds since the epoch of an ISO 8601 time like Discord's
/// `2026-12-23T10:00:00.123000+00:00`.
fn unix_seconds(iso: &str) -> Option<i64> {
   let number = |range: std::ops::Range<usize>| iso.get(range)?.parse::<i64>().ok();
   let days = days_from_civil(number(0..4)?, number(5..7)?, number(8..10)?);
   let mut seconds = days * 86_400 + number(11..13)? * 3_600 + number(14..16)? * 60 + number(17..19)?;
   let zone = iso[19..].trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
   if let Some(sign) = zone.chars().next().filter(|c| matches!(c, '+' | '-')) {
      let offset = number_at(zone, 1..3)? * 3_600 + number_at(zone, 4..6)? * 60;
      seconds -= if sign == '+' { offset } else { -offset };
   }
   Some(seconds)
}

fn number_at(text: &str, range: std::ops::Range<usize>) -> Option<i64> {
   text.get(range)?.parse().ok()
}

fn expires(invite: &Value) -> String {
   invite
      .get("expires_at")
      .and_then(|at| at.text())
      .and_then(|at| unix_seconds(&at))
      .map_or_else(|| "never".to_owned(), |at| format!("<t:{at}:R>"))
}

fn number(invite: &Value, key: &str) -> i64 {
   invite.get(key).and_then(|value| value.integer()).unwrap_or(0)
}

fn code(invite: &Value) -> String {
   invite.get("code").and_then(|code| code.text()).unwrap_or_default()
}

async fn create() -> String {
   let made = send(Write {
      method: WriteMethod::Post,
      path:   INVITES.to_owned(),
      body:   Some("{}".to_owned()),
   })
   .await;
   let Some(invite) = made
      .ok()
      .filter(|response| (200..300).contains(&response.status))
      .and_then(|response| Value::parse(&response.body))
   else {
      return "Couldn't create a friend invite".to_owned();
   };
   format!(
      "discord.gg/{} · Expires: {} · Max uses: `{}`",
      code(&invite),
      expires(&invite),
      number(&invite, "max_uses")
   )
}

async fn view() -> String {
   let Some(list) = get(INVITES.to_owned())
      .await
      .ok()
      .filter(|response| (200..300).contains(&response.status))
      .and_then(|response| Value::parse(&response.body))
      .filter(|list| list.kind() == Kind::Array)
   else {
      return "Couldn't load your friend invites".to_owned();
   };
   let lines = list
      .items()
      .iter()
      .map(|invite| {
         format!(
            "_discord.gg/{}_ · Expires: {} · Times used: `{}/{}`",
            code(invite),
            expires(invite),
            number(invite, "uses"),
            number(invite, "max_uses")
         )
      })
      .collect::<Vec<_>>();
   if lines.is_empty() {
      "You have no active friend invites!".to_owned()
   } else {
      lines.join("\n")
   }
}

async fn revoke() -> String {
   let revoked = send(Write {
      method: WriteMethod::Delete,
      path:   INVITES.to_owned(),
      body:   None,
   })
   .await
   .is_ok_and(|response| (200..300).contains(&response.status));
   if revoked {
      "All friend invites have been revoked.".to_owned()
   } else {
      "Couldn't revoke your friend invites".to_owned()
   }
}

struct FriendInvites;

#[ember_sdk::plugin(
   grants: [discord_read, discord_write],
   description: "Create and manage friend invite links with /friendinvites",
   version: "1.0.0",
   author: "Ember, based on Vencord's FriendInvites by afn and Dziurwa",
)]
impl Plugin for FriendInvites {
   async fn init() -> Result<(), String> {
      let command = declare_command(
         0,
         "friendinvites",
         "Create, view or revoke your friend invite links",
         None,
         &CommandShape::Subcommands(vec![
            leaf("create", "Generates a friend invite link"),
            leaf("view", "Lists your friend invites"),
            leaf("revoke", "Revokes all your friend invites"),
         ]),
      )
      .map_err(|_| "/friendinvites is unavailable".to_owned())?;
      COMMAND.set(Some(command));
      Ok(())
   }

   async fn invoked(_tag: u32, invocation: Invocation, _place: Place) -> Outcome {
      let reply = match invocation.path.first().map(String::as_str) {
         Some("create") => create().await,
         Some("view") => view().await,
         Some("revoke") => revoke().await,
         _ => return Outcome::None,
      };
      Outcome::Reply(reply)
   }
}


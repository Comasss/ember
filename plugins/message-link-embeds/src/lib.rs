//! Quotes the messages that Discord message links point to, under the
//! message with the link.
//!
//! A port of [Vencord's MessageLinkEmbeds](https://github.com/Vendicated/Vencord/tree/main/src/plugins/messageLinkEmbeds)
//! by sunnie, V and RyanCaoDev. The quote is Discord markup: the author, the
//! channel and the text, with a count of attachments and embeds, rather than a
//! rich or AutoMod style embed. It reads at most three links in a message.

use std::{
   cell::RefCell,
   collections::{
      HashMap,
      HashSet,
      VecDeque,
   },
};

use ember::plugin::{
   discord,
   host::defer,
   json::Value,
   stores::find_message,
   ui::{
      Decorator,
      Piece,
      Rendered,
      decorate,
   },
};
use ember_sdk::Decoration;

#[derive(Clone, Copy, PartialEq, Eq, ember_sdk::Choice)]
enum ListMode {
   #[choice(value = "blacklist", label = "Skip the listed")]
   Blacklist,
   #[choice(value = "whitelist", label = "Only the listed")]
   Whitelist,
}

#[derive(ember_sdk::Settings)]
struct Options {
   #[setting(
      key = "listMode",
      title = "ID list",
      description = "Whether the IDs below are skipped, or the only ones quoted",
      default = ListMode::Blacklist
   )]
   list_mode: ListMode,
   #[setting(
      key = "idList",
      title = "IDs",
      description = "Server, channel and user IDs, separated by commas",
      default = ""
   )]
   id_list:   String,
}

/// Links read in one message.
const MOST_LINKS: usize = 3;
/// Messages and quotes kept, the oldest dropped first.
const KEPT: usize = 512;
/// Characters of a linked message quoted.
const MOST_CHARS: usize = 400;

/// A message link: its server (none for a DM), channel and message.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Link {
   server:  Option<u64>,
   channel: u64,
   message: u64,
}

#[derive(Default)]
struct State {
   decorator: Option<Decorator>,
   /// The markup under each message read, `None` when it links to nothing.
   drawn:     HashMap<u64, Option<String>>,
   order:     VecDeque<u64>,
   reading:   HashSet<u64>,
   /// The quote for each linked message read, `None` when it can't be read.
   quotes:    HashMap<u64, Option<String>>,
   quoted:    VecDeque<u64>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::new(State::default());
}

fn digits(text: &str) -> Option<u64> {
   (17..=20)
      .contains(&text.len())
      .then(|| text.parse().ok())
      .flatten()
}

/// The message links in `content` not wrapped in `<>`, which hides their embed.
fn links(content: &str) -> Vec<Link> {
   let mut found = Vec::new();
   let mut rest = content;
   while let Some(at) = rest.find("/channels/") {
      let before = &rest[..at];
      let after = &rest[at + "/channels/".len()..];
      rest = after;
      let Some(start) = before.rfind("http") else {
         continue;
      };
      let host = &before[start..];
      let wrapped = before[..start].ends_with('<');
      let discord = ["://discord.com", "://discordapp.com"]
         .iter()
         .any(|known| host.ends_with(known))
         || ["ptb", "canary"]
            .iter()
            .any(|sub| host.ends_with(&format!("://{sub}.discord.com")));
      if wrapped || !discord || host.contains(char::is_whitespace) {
         continue;
      }
      let mut parts = after
         .split(|c: char| !(c.is_ascii_alphanumeric() || c == '@' || c == '/'))
         .next()
         .unwrap_or_default()
         .split('/');
      let (Some(server), Some(channel), Some(message)) = (parts.next(), parts.next(), parts.next())
      else {
         continue;
      };
      let server = if server == "@me" {
         None
      } else {
         let Some(server) = digits(server) else {
            continue;
         };
         Some(server)
      };
      if let (Some(channel), Some(message)) = (digits(channel), digits(message)) {
         let link = Link {
            server,
            channel,
            message,
         };
         if !found.contains(&link) {
            found.push(link);
         }
      }
      if found.len() == MOST_LINKS {
         break;
      }
   }
   found
}

fn listed(link: Link, author: Option<u64>) -> bool {
   let options = Options::load();
   let ids = options
      .id_list
      .split(',')
      .filter_map(|id| id.trim().parse::<u64>().ok())
      .collect::<HashSet<_>>();
   let named = [link.server, Some(link.channel), author]
      .into_iter()
      .flatten()
      .any(|id| ids.contains(&id));
   match options.list_mode {
      ListMode::Blacklist => named,
      ListMode::Whitelist => !named,
   }
}

fn snowflake(value: &Value) -> Option<u64> {
   value
      .text()
      .and_then(|text| text.parse().ok())
      .or_else(|| value.unsigned())
}

/// Markup that quotes `message`, read from `link`'s channel.
fn quote(link: Link, message: &Value) -> String {
   let author = message.get("author");
   let name = author
      .as_ref()
      .and_then(|author| {
         author
            .get("global_name")
            .and_then(|name| name.text())
            .or_else(|| author.get("username").and_then(|name| name.text()))
      })
      .unwrap_or_else(|| "Someone".to_owned());
   let content = message
      .get("content")
      .and_then(|text| text.text())
      .unwrap_or_default();
   let mut text = content.chars().take(MOST_CHARS).collect::<String>();
   if content.chars().count() > MOST_CHARS {
      text.push('\u{2026}');
   }
   let mut lines = vec![format!("> **{name}** in <#{}>", link.channel)];
   lines.extend(text.lines().map(|line| format!("> {line}")));
   let count = |key: &str| message.get(key).map_or(0, |list| list.items().len());
   let (files, embeds) = (count("attachments"), count("embeds"));
   if files + embeds > 0 {
      let mut extra = Vec::new();
      if files > 0 {
         extra.push(format!("{files} attachment{}", if files == 1 { "" } else { "s" }));
      }
      if embeds > 0 {
         extra.push(format!("{embeds} embed{}", if embeds == 1 { "" } else { "s" }));
      }
      lines.push(format!("> *{}*", extra.join(", ")));
   }
   lines.join("\n")
}

/// The quote for `link`, read once and then kept.
async fn read(link: Link) -> Option<String> {
   if let Some(kept) = STATE.with_borrow(|state| state.quotes.get(&link.message).cloned()) {
      return kept;
   }
   let path = format!(
      "/channels/{}/messages?around={}&limit=1",
      link.channel, link.message
   );
   let found = match discord::get(path).await {
      Ok(response) if response.status == 200 => {
         Value::parse(&response.body).and_then(|list| {
            list
               .items()
               .into_iter()
               .find(|item| item.get("id").as_ref().and_then(snowflake) == Some(link.message))
         })
      },
      _ => None,
   };
   let made = found.and_then(|message| {
      let author = message
         .get("author")
         .and_then(|author| author.get("id"))
         .as_ref()
         .and_then(snowflake);
      (!listed(link, author)).then(|| quote(link, &message))
   });
   STATE.with_borrow_mut(|state| {
      if state.quotes.insert(link.message, made.clone()).is_none() {
         state.quoted.push_back(link.message);
      }
      while state.quoted.len() > KEPT {
         if let Some(old) = state.quoted.pop_front() {
            state.quotes.remove(&old);
         }
      }
   });
   made
}

struct MessageLinkEmbeds;

#[ember_sdk::plugin(
   settings: Options,
   grants: [gateway, discord_read],
   description: "Quotes the messages that Discord message links point to, under the link",
   version: "1.0.0",
   author: "Ember, based on Vencord's MessageLinkEmbeds by sunnie, V and RyanCaoDev",
)]
impl Plugin for MessageLinkEmbeds {
   async fn init() -> Result<(), String> {
      let decorator = decorate(0, Decoration::MessageContentMarkup.name(), 0)?;
      STATE.with_borrow_mut(|state| state.decorator = Some(decorator));
      Ok(())
   }

   fn render(_tag: u32, id: u64) -> Option<Rendered> {
      let drawn = STATE.with_borrow_mut(|state| {
         if let Some(drawn) = state.drawn.get(&id) {
            return Some(drawn.clone());
         }
         if state.reading.insert(id) {
            defer(0, id);
         }
         None
      })??;
      Some(Rendered {
         pieces: vec![Piece {
            text:  drawn,
            color: None,
            icons: Vec::new(),
         }],
         tint:   None,
      })
   }

   async fn deferred(_tag: u32, id: u64) {
      let content = find_message(id)
         .await
         .and_then(|message| message.content())
         .unwrap_or_default();
      let mut quotes = Vec::new();
      for link in links(&content) {
         if link.message != id
            && let Some(quote) = read(link).await
         {
            quotes.push(quote);
         }
      }
      let drawn = (!quotes.is_empty()).then(|| quotes.join("\n\n"));
      STATE.with_borrow_mut(|state| {
         state.reading.remove(&id);
         if state.drawn.insert(id, drawn).is_none() {
            state.order.push_back(id);
         }
         while state.order.len() > KEPT {
            if let Some(old) = state.order.pop_front() {
               state.drawn.remove(&old);
            }
         }
         if let Some(decorator) = &state.decorator {
            decorator.invalidate(Some(id));
         }
      });
   }

   async fn setting_changed(_key: OptionsKey, _options: Options) {
      STATE.with_borrow_mut(|state| {
         state.drawn.clear();
         state.order.clear();
         state.quotes.clear();
         state.quoted.clear();
         if let Some(decorator) = &state.decorator {
            decorator.invalidate(None);
         }
      });
   }
}

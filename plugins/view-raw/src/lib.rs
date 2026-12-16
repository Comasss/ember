//! Opens the raw text and JSON of a message, and on Desktop of a channel or a
//! server as the cache holds it.
//!
//! The channel and server rows are a port of the menus of
//! [Vencord's ViewRaw](https://github.com/Vendicated/Vencord/tree/main/src/plugins/viewRaw)
//! by King Fish, V, rad and lillith <3.

use std::cell::RefCell;

use exports::ember::plugin::ui_handler::Event;
use ember::plugin::{
   entities::Message,
   log::{
      Level,
      write,
   },
   stores::{
      Cell,
      sql,
   },
   types::Icon,
   ui::{
      Action,
      Align,
      Button,
      ButtonStyle,
      Choice,
      Component,
      MenuAction,
      MenuTarget,
      MessageAction,
      Mounted,
      Node,
      Space,
      Stack,
      Text,
      TextStyle,
      UiError,
      add_menu_action,
      add_message_action,
      copy,
      open_page,
      toast,
   },
};

#[derive(Clone, Copy, PartialEq, Eq, ember_sdk::Tag)]
enum Hook {
   Root,
   CopyRaw,
   CopyJson,
   CopyId,
   Channel,
   Server,
}

/// What a page shows the raw data of.
#[derive(Clone, Copy)]
enum Kind {
   Message,
   Channel,
   Server,
}

impl Kind {
   const fn noun(self) -> &'static str {
      match self {
         Self::Message => "message",
         Self::Channel => "channel",
         Self::Server => "server",
      }
   }
}

struct Page {
   _mounted: Mounted,
   raw:      Option<String>,
   json:     String,
   id:       String,
   kind:     Kind,
}

thread_local! {
   static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
   static ACTIONS: RefCell<Vec<Action>> = const { RefCell::new(Vec::new()) };
}

fn stack(gap: Space, align: Align) -> Stack {
   Stack {
      gap,
      align,
      wrap: false,
   }
}

fn text_node(value: &str, style: TextStyle, tag: u32) -> Result<Node, String> {
   Node::create(
      tag,
      &Component::Text(Text {
         value: value.to_owned(),
         style,
         color: None,
      }),
   )
   .map_err(|err| err.name().to_owned())
}

fn button(label: &str, tag: Hook) -> Result<Node, String> {
   Node::create(
      u32::from(tag),
      &Component::Button(Button {
         label:    label.to_owned(),
         icon:     None,
         style:    ButtonStyle::Secondary,
         active:   false,
         disabled: false,
      }),
   )
   .map_err(|err| err.name().to_owned())
}

/// The JSON of channel or server `id` in the cache, as text.
async fn cached(kind: Kind, id: u64) -> Result<Option<String>, String> {
   let query = match kind {
      Kind::Channel => "SELECT CAST(v AS TEXT) FROM channels WHERE substr(k, 22) = ? LIMIT 1",
      Kind::Server => "SELECT CAST(v AS TEXT) FROM guilds WHERE k = ? LIMIT 1",
      Kind::Message => return Ok(None),
   };
   let rows = sql(query.to_owned(), vec![format!("{id:020}")]).await?;
   Ok(rows.rows.first().and_then(|row| {
      match row.first()? {
         Cell::Text(text) => Some(text.clone()),
         Cell::Blob(bytes) => String::from_utf8(bytes.clone()).ok(),
         _ => None,
      }
   }))
}

/// Opens the page for channel or server `id`.
async fn show_cached(kind: Kind, id: u64) {
   let found = match cached(kind, id).await {
      Ok(found) => found,
      Err(err) => {
         write(Level::Warn, &format!("view-raw: reading the cache: {err}"));
         None
      },
   };
   let Some(value) = found.and_then(|text| ember::plugin::json::Value::parse(&text)) else {
      toast(&format!("This {} is not cached, nothing to show", kind.noun()));
      return;
   };
   let title = match kind {
      Kind::Channel => "View Raw · channel",
      _ => "View Raw · server",
   };
   if let Err(err) = open(kind, title, None, &value.to_pretty_text(), id.to_string()) {
      write(Level::Warn, &format!("view-raw: open page failed: {err}"));
   }
}

fn show(message: &ember::plugin::json::Value) -> Result<(), String> {
   let json = message.to_pretty_text();
   let raw = message
      .get("content")
      .and_then(|value| value.text())
      .unwrap_or_default()
      .to_owned();
   let author = message
      .get("author")
      .and_then(|author| author.get("global_name"))
      .and_then(|name| name.text())
      .filter(|name| !name.is_empty())
      .or_else(|| {
         message
            .get("author")
            .and_then(|author| author.get("username"))
            .and_then(|name| name.text())
            .filter(|name| !name.is_empty())
      });
   let title = match author {
      Some(author) => format!("View Raw · {author}"),
      None => "View Raw".to_owned(),
   };
   let raw_id = message
      .get("id")
      .and_then(|id| id.text())
      .unwrap_or_default()
      .to_owned();
   let raw = if raw.is_empty() { None } else { Some(raw) };
   open(Kind::Message, &title, raw, &json, raw_id)
}

/// A page with `raw` text, if any, and `json`.
fn open(
   kind: Kind,
   title: &str,
   raw: Option<String>,
   json: &str,
   raw_id: String,
) -> Result<(), String> {
   let root = Node::create(
      u32::from(Hook::Root),
      &Component::Column(stack(Space::Md, Align::Stretch)),
   )
   .map_err(|err| err.name())?;

   let actions = Node::create(
      100,
      &Component::Row(Stack {
         wrap: true,
         ..stack(Space::Sm, Align::Center)
      }),
   )
   .map_err(|err| err.name())?;
   if raw.is_some() {
      actions.insert(&button("Copy raw message", Hook::CopyRaw)?, None);
   }
   actions.insert(&button("Copy raw JSON", Hook::CopyJson)?, None);
   actions.insert(&button(&format!("Copy {} ID", kind.noun()), Hook::CopyId)?, None);

   root.insert(&text_node("Actions", TextStyle::Heading, 200)?, None);
   root.insert(&actions, None);

   if let Some(raw) = &raw {
      root.insert(&text_node("Raw message", TextStyle::Heading, 201)?, None);
      root.insert(&text_node(raw, TextStyle::Code, 202)?, None);
   }
   root.insert(&text_node("Raw JSON", TextStyle::Heading, 203)?, None);
   let code = text_node(json, TextStyle::Code, 204)?;
   code.set_code_highlight(true).map_err(|err| err.name())?;
   root.insert(&code, None);

   let mounted = open_page(title, &root).map_err(|err| err.name())?;
   PAGE.set(Some(Page {
      _mounted: mounted,
      raw,
      json: json.to_owned(),
      id: raw_id,
      kind,
   }));
   Ok(())
}

/// A row in the menu on a channel or a server. Phones have neither menu.
fn menu_row(tag: Hook, target: MenuTarget) -> Result<Option<Action>, String> {
   let action = MenuAction {
      row:         Choice {
         label:  "View Raw".to_owned(),
         icon:   Some(Icon::Mana("AngleBrackets".to_owned())),
         danger: false,
      },
      priority:    0,
      conditional: false,
      children:    Vec::new(),
   };
   match add_menu_action(u32::from(tag), target, &action) {
      Ok(row) => Ok(Some(row)),
      Err(UiError::NotOnThisPlatform) => Ok(None),
      Err(err) => Err(err.name().to_owned()),
   }
}

struct ViewRaw;

#[ember_sdk::plugin(
   grants: [gateway],
   tags: Hook,
   description: "Opens the raw text and JSON of a message, and on Desktop of a channel or a \
                 server, in a viewer",
   version: "1.3.0",
   author: "cmdr-chara; channel and server menus based on Vencord's ViewRaw by King Fish, V, \
            rad and lillith <3",
)]
impl Plugin for ViewRaw {
   async fn init() -> Result<(), String> {
      let action = add_message_action(u32::from(Hook::Root), &MessageAction {
         row:         Choice {
            label:  "View raw".to_owned(),
            icon:   Some(Icon::Mana("AngleBrackets".to_owned())),
            danger: false,
         },
         priority:    0,
         conditional: false,
         children:    vec![],
      })
      .map_err(|err| err.name())?;
      let mut actions = vec![action];
      actions.extend(menu_row(Hook::Channel, MenuTarget::Channel)?);
      actions.extend(menu_row(Hook::Server, MenuTarget::Guild)?);
      ACTIONS.set(actions);
      Ok(())
   }

   async fn ui_event(tag: Hook, event: Event, _place: ember::plugin::types::Place) {
      if matches!(event, Event::Dismissed) && tag == Hook::Root {
         PAGE.set(None);
         return;
      }
      if !matches!(event, Event::Press) {
         return;
      }
      PAGE.with_borrow(|page| {
         let Some(page) = page.as_ref() else {
            return;
         };
         match tag {
            Hook::CopyRaw => {
               if let Some(raw) = &page.raw {
                  copy(raw);
                  toast("Copied raw message");
               }
            },
            Hook::CopyJson => {
               copy(&page.json);
               toast("Copied raw JSON");
            },
            Hook::CopyId => {
               copy(&page.id);
               toast(&format!("Copied {} ID", page.kind.noun()));
            },
            Hook::Root | Hook::Channel | Hook::Server => {},
         }
      });
   }

   async fn menu_action(tag: Hook, _child: Option<u32>, _target: MenuTarget, id: u64) {
      match tag {
         Hook::Channel => show_cached(Kind::Channel, id).await,
         Hook::Server => show_cached(Kind::Server, id).await,
         _ => {},
      }
   }

   async fn message_action(_tag: Hook, _child: Option<u32>, message: &Message) {
      let found = message.json();
      if found.kind() != ember::plugin::json::Kind::Object {
         toast("Message is not cached, nothing to show");
         return;
      }
      if let Err(err) = show(&found) {
         write(Level::Warn, &format!("view-raw: open page failed: {err}"));
      }
   }
}

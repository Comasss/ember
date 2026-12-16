//! Hide the attachments and embeds of single messages.
//!
//! From [Vencord's HideMedia](https://github.com/Vendicated/Vencord/tree/main/src/plugins/hideAttachments)
//! by V and c0nnorgg. "Hide Media" and "Show Media" are rows in the message's
//! menu, where Vencord has a button on the message. A hidden message shows
//! "Media hidden" under its text. Messages it forwards keep their media. What
//! is hidden is kept on this device, up to 500 messages, the oldest going
//! first.
//!
//! It holds the `http` grant only because showing a message's media again
//! points Discord back at its links. It fetches nothing.

use std::{
   cell::RefCell,
   collections::BTreeSet,
};

use ember::plugin::{
   discord::{
      Interceptor,
      Method,
      Request,
      Response,
      Route,
   },
   discord_write::intercept_responses,
   entities::{
      Body,
      Message,
   },
   gateway::{
      Filter,
      Payload,
      Subscription,
   },
   json::{
      Kind,
      Value,
   },
   log::{
      Level,
      write,
   },
   rewrite::{
      enqueue,
      intercept,
      set_raw_json,
   },
   storage,
   types::Icon,
   ui::{
      Action,
      Choice,
      Decorator,
      MessageAction,
      Piece,
      Rendered,
      add_message_action,
      decorate,
   },
};
use ember_sdk::{
   Api,
   Decoration,
   Event,
};
use exports::ember::plugin::rewrite_handler::Verdict;

/// Messages kept hidden, the oldest shown again past it.
const MOST_HIDDEN: usize = 500;
const MUTED: u32 = 0xFF94_9BA4;
/// What a message's media are under, which hiding empties.
const MEDIA: [&str; 4] = ["attachments", "embeds", "sticker_items", "components"];

#[derive(Clone, Copy, PartialEq, Eq, ember_sdk::Tag)]
enum Hook {
   Hide,
   Show,
   Updated,
   History,
   Line,
}

#[derive(Default)]
struct State {
   hidden:    BTreeSet<u64>,
   _actions:  Vec<Action>,
   _updated:  Option<Subscription>,
   _history:  Option<Interceptor>,
   decorator: Option<Decorator>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Where a hidden message's own JSON is kept, to show it again.
fn key(id: u64) -> String {
   format!("m-{id}")
}

fn is_hidden(id: u64) -> bool {
   STATE.with_borrow(|state| state.hidden.contains(&id))
}

fn has_media(json: &Value) -> bool {
   MEDIA.iter().any(|field| {
      json
         .get(field)
         .is_some_and(|list| list.kind() == Kind::Array && !list.items().is_empty())
   })
}

/// `json` with its media emptied, as JSON text.
fn stripped(json: &Value) -> Option<String> {
   let copy = Value::parse(&json.to_text())?;
   for field in MEDIA {
      if copy.get(field).is_some() {
         copy.set(field, "[]");
      }
   }
   Some(copy.to_text())
}

fn id_of(json: &Value) -> Option<u64> {
   json.get("id").and_then(|id| id.unsigned())
}

fn redraw(id: u64) {
   STATE.with_borrow(|state| {
      if let Some(decorator) = &state.decorator {
         decorator.invalidate(Some(id));
      }
   });
}

fn hide(message: &Message) {
   let json = message.json();
   let (Some(id), Some(gone)) = (message.id(), stripped(&json)) else {
      return;
   };
   if storage::set(&key(id), &json.to_text()).is_err() {
      write(Level::Warn, "hide-attachments: couldn't keep the message");
      return;
   }
   let oldest = STATE.with_borrow_mut(|state| {
      state.hidden.insert(id);
      if state.hidden.len() > MOST_HIDDEN {
         state.hidden.pop_first()
      } else {
         None
      }
   });
   if let Err(err) = enqueue(Event::MessageUpdate.name(), &gone) {
      write(Level::Warn, &format!("hide-attachments: {}", err.name()));
   }
   if let Some(oldest) = oldest {
      show(oldest);
   }
   redraw(id);
}

fn show(id: u64) {
   STATE.with_borrow_mut(|state| state.hidden.remove(&id));
   if let Some(original) = storage::get(&key(id))
      && let Err(err) = enqueue(Event::MessageUpdate.name(), &original)
   {
      write(Level::Warn, &format!("hide-attachments: {}", err.name()));
   }
   storage::delete(&key(id));
   redraw(id);
}

fn action(tag: Hook, label: &str, icon: &str) -> Result<Action, String> {
   add_message_action(tag.into(), &MessageAction {
      row:         Choice {
         label:  label.to_owned(),
         icon:   Some(Icon::Mana(icon.to_owned())),
         danger: false,
      },
      priority:    0,
      conditional: true,
      children:    Vec::new(),
   })
   .map_err(|err| err.name().to_owned())
}

struct HideAttachments;

#[ember_sdk::plugin(
   grants: [rewrite, discord_write, http],
   tags: Hook,
   description: "Hide the attachments and embeds of single messages from their menu",
   version: "1.0.0",
   author: "Ember, based on Vencord's HideMedia by V and c0nnorgg",
)]
impl Plugin for HideAttachments {
   async fn init() -> Result<(), String> {
      let hidden = storage::keys()
         .iter()
         .filter_map(|key| key.strip_prefix("m-")?.parse().ok())
         .collect();
      let actions = vec![
         action(Hook::Hide, "Hide Media", "ImageOffIcon")?,
         action(Hook::Show, "Show Media", "ImageIcon")?,
      ];
      let all = Filter {
         channel: None,
         guild:   None,
         author:  None,
      };
      let updated = intercept(Hook::Updated.into(), Event::MessageUpdate.name(), all)
         .map_err(|err| err.name())?;
      let history = intercept_responses(Hook::History.into(), &Route {
         method:   Some(Method::Get),
         endpoint: Api::Messages.into(),
      });
      let decorator = decorate(Hook::Line.into(), Decoration::MessageContent.name(), 0)?;
      STATE.set(State {
         hidden,
         _actions: actions,
         _updated: Some(updated),
         _history: Some(history),
         decorator: Some(decorator),
      });
      Ok(())
   }

   fn action_visible(tag: Hook, message: &Message) -> bool {
      let Some(id) = message.id() else {
         return false;
      };
      match tag {
         Hook::Hide => !is_hidden(id) && has_media(&message.json()),
         Hook::Show => is_hidden(id),
         _ => false,
      }
   }

   async fn message_action(tag: Hook, _child: Option<u32>, message: &Message) {
      match tag {
         Hook::Hide => hide(message),
         Hook::Show => {
            if let Some(id) = message.id() {
               show(id);
            }
         },
         _ => {},
      }
   }

   fn rewrite(_tag: Hook, payload: &Payload) -> Verdict {
      let json = payload.json();
      let Some(id) = id_of(&json).filter(|id| is_hidden(*id)) else {
         return Verdict::Keep;
      };
      // An edit brings the message as it is now, which showing it again
      // puts back.
      if has_media(&json) {
         let _ = storage::set(&key(id), &json.to_text());
      }
      if let Some(gone) = stripped(&json) {
         let _ = set_raw_json(payload, &gone);
      }
      Verdict::Keep
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      (tag == Hook::Line && is_hidden(id)).then(|| {
         Rendered {
            pieces: vec![Piece {
               text:  "Media hidden".to_owned(),
               color: Some(MUTED),
               icons: Vec::new(),
            }],
            tint:   None,
         }
      })
   }

   async fn discord_rewrite_response(
      _tag: Hook,
      _request: Request,
      status: u16,
      body: &Body,
   ) -> Option<Response> {
      if !(200..300).contains(&status) {
         return None;
      }
      let list = body.json()?;
      if list.kind() != Kind::Array {
         return None;
      }
      let mut changed = false;
      let items = list
         .items()
         .iter()
         .map(|item| {
            if id_of(item).is_some_and(is_hidden)
               && let Some(gone) = stripped(item)
            {
               changed = true;
               gone
            } else {
               item.to_text()
            }
         })
         .collect::<Vec<_>>();
      changed.then(|| {
         Response {
            status,
            body: format!("[{}]", items.join(",")),
         }
      })
   }
}

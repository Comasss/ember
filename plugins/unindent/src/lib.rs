//! Trims the indentation every line of a code block shares.
//!
//! From [Vencord's Unindent](https://github.com/Vendicated/Vencord/tree/main/src/plugins/unindent)
//! by V. Code blocks in messages that arrive or load are trimmed for this
//! device only, and those in the account's own messages and edits before they
//! go out. Tabs count as four spaces, since Discord turns typed tabs into
//! spaces but a bot can send them.

use exports::ember::plugin::{
   discord_write_handler::RequestVerdict,
   messages_handler,
   rewrite_handler::Verdict,
};
use ember::plugin::{
   discord::{
      Interceptor,
      Method,
      Request,
      Response,
      Route,
   },
   discord_write::{
      intercept_requests,
      intercept_responses,
   },
   entities::Body,
   gateway::{
      Filter,
      Payload,
      Subscription,
   },
   json::{
      Kind,
      Value,
   },
   messages::{
      SendHook,
      hook_send,
   },
   rewrite::{
      intercept,
      set_content,
   },
   types::Place,
};
use ember_sdk::{
   Api,
   Event,
};

const FENCE: &str = "```";

#[derive(Clone, Copy, PartialEq, Eq, ember_sdk::Tag)]
enum Hook {
   Send,
   Received,
   Edit,
   History,
}

struct Held {
   _send:     SendHook,
   _received: Vec<Subscription>,
   _edit:     Interceptor,
   _history:  Interceptor,
}

thread_local! {
   static HELD: std::cell::RefCell<Option<Held>> = const { std::cell::RefCell::new(None) };
}

/// `text` with the spaces every line that holds more than spaces starts
/// with taken off.
fn unindent(text: &str) -> String {
   let text = text.replace('\t', "    ");
   let shared = text
      .lines()
      .filter(|line| !line.trim().is_empty())
      .map(|line| line.len() - line.trim_start_matches(' ').len())
      .min()
      .unwrap_or(0);
   if shared == 0 {
      return text;
   }
   let cut = " ".repeat(shared);
   text
      .split('\n')
      .map(|line| line.strip_prefix(cut.as_str()).unwrap_or(line))
      .collect::<Vec<_>>()
      .join("\n")
}

/// One fenced block, its first line (the fence and language) kept as is.
fn unindent_block(block: &str) -> String {
   let mut lines = block.split('\n').collect::<Vec<_>>();
   if lines.len() < 2 {
      return block.to_owned();
   }
   let close = (lines.last() == Some(&FENCE)).then(|| lines.pop()).flatten();
   let first = lines.remove(0);
   let body = unindent(&lines.join("\n"));
   match close {
      Some(close) => format!("{first}\n{body}\n{close}"),
      None => format!("{first}\n{body}"),
   }
}

/// `content` with each fenced code block unindented, `None` when nothing
/// changed.
fn unindent_message(content: &str) -> Option<String> {
   let mut out = String::with_capacity(content.len());
   let mut rest = content;
   while let Some(start) = rest.find(FENCE) {
      let after = start + FENCE.len();
      let Some(end) = rest[after..].find(FENCE).map(|at| after + at + FENCE.len()) else {
         break;
      };
      out.push_str(&rest[..start]);
      out.push_str(&unindent_block(&rest[start..end]));
      rest = &rest[end..];
   }
   out.push_str(rest);
   (out != content).then_some(out)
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

/// `json`, a message or an edit, with its text unindented.
fn unindented_json(json: &Value) -> Option<String> {
   let content = json.get("content")?.text()?;
   let content = unindent_message(&content)?;
   let copy = Value::parse(&json.to_text())?;
   copy.set("content", &quote(&content));
   Some(copy.to_text())
}

struct Unindent;

#[ember_sdk::plugin(
   grants: [rewrite, messages, discord_write],
   tags: Hook,
   description: "Trims the indentation shared by every line of a code block",
   version: "1.0.0",
   author: "Ember, based on Vencord's Unindent by V",
)]
impl Plugin for Unindent {
   async fn init() -> Result<(), String> {
      let all = || {
         Filter {
            channel: None,
            guild:   None,
            author:  None,
         }
      };
      let received = vec![
         intercept(Hook::Received.into(), Event::MessageCreate.name(), all())
            .map_err(|err| err.name())?,
         intercept(Hook::Received.into(), Event::MessageUpdate.name(), all())
            .map_err(|err| err.name())?,
      ];
      HELD.set(Some(Held {
         _send:     hook_send(Hook::Send.into()),
         _received: received,
         _edit:     intercept_requests(Hook::Edit.into(), &Route {
            method:   Some(Method::Patch),
            endpoint: Api::Message.into(),
         }),
         _history:  intercept_responses(Hook::History.into(), &Route {
            method:   Some(Method::Get),
            endpoint: Api::Messages.into(),
         }),
      }));
      Ok(())
   }

   fn send(_tag: Hook, text: String, _place: Place) -> messages_handler::Verdict {
      unindent_message(&text).map_or(messages_handler::Verdict::Keep, messages_handler::Verdict::Replace)
   }

   fn rewrite(_tag: Hook, payload: &Payload) -> Verdict {
      if let Some(content) = payload.content().as_deref().and_then(unindent_message) {
         let _ = set_content(payload, &content);
      }
      Verdict::Keep
   }

   fn discord_request(_tag: Hook, _request: Request, body: &Body) -> RequestVerdict {
      body
         .json()
         .as_ref()
         .and_then(unindented_json)
         .map_or(RequestVerdict::Keep, RequestVerdict::Replace)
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
            unindented_json(item).map_or_else(
               || item.to_text(),
               |text| {
                  changed = true;
                  text
               },
            )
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

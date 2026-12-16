//! Show an author's pronouns after their name in chat.
//!
//! From [Vencord's UserMessagesPronouns](https://github.com/Vendicated/Vencord/tree/main/src/plugins/userMessagesPronouns)
//! by Tyman, TheKodeToad, Ven and Elvyra. Like Vencord, it shows only the
//! pronouns of profiles Discord already loaded, such as one opened in a
//! popout, and asks Discord for none. A server profile's pronouns win over
//! the account's own, from the last server profile loaded. Windows and Linux,
//! where message headers take decorations.

use std::{
   cell::RefCell,
   collections::HashMap,
};

use ember::plugin::{
   discord::{
      Interceptor,
      Method,
      Request,
      Route,
      observe,
   },
   entities::Body,
   host::current_user,
   ui::{
      Decorator,
      Piece,
      Rendered,
      decorate,
   },
};
use ember_sdk::{
   Api,
   Decoration,
};

const MUTED: u32 = 0xFF94_9BA4;

#[derive(Clone, Copy, Default, PartialEq, Eq, ember_sdk::Choice)]
enum PronounsFormat {
   #[default]
   #[choice(value = "LOWERCASE", label = "Lowercase")]
   Lowercase,
   #[choice(value = "CAPITALIZED", label = "Capitalized")]
   Capitalized,
}

#[derive(ember_sdk::Settings)]
struct Options {
   #[setting(
      key = "pronounsFormat",
      title = "Pronouns format",
      description = "The format for pronouns to appear in chat",
      default = PronounsFormat::Lowercase
   )]
   pronouns_format: PronounsFormat,
   #[setting(
      key = "showSelf",
      title = "Show your own",
      description = "Enable or disable showing pronouns for yourself",
      default = true
   )]
   show_self:       bool,
}

#[derive(Clone, Copy, PartialEq, Eq, ember_sdk::Tag)]
enum Hook {
   Names,
   Profiles,
}

#[derive(Default)]
struct State {
   pronouns:  HashMap<u64, String>,
   decorator: Option<Decorator>,
   _profiles: Option<Interceptor>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::new(State::default());
}

/// The user a `/users/{id}/profile` path is about.
fn profile_of(path: &str) -> Option<u64> {
   let rest = path.strip_prefix("/users/")?;
   let (id, after) = rest.split_once('/')?;
   after.split('?').next().filter(|end| *end == "profile")?;
   id.parse().ok()
}

fn shown(pronouns: &str, format: PronounsFormat) -> String {
   let flat = pronouns.trim().replace('\n', "");
   match format {
      PronounsFormat::Lowercase => flat.to_lowercase(),
      PronounsFormat::Capitalized => flat,
   }
}

struct UserMessagesPronouns;

#[ember_sdk::plugin(
   settings: Options,
   grants: [discord_read],
   tags: Hook,
   platform: ["desktop"],
   description: "Adds pronouns to chat user messages",
   version: "1.0.0",
   author: "Ember, based on Vencord's UserMessagesPronouns by Tyman, TheKodeToad, Ven and Elvyra",
)]
impl Plugin for UserMessagesPronouns {
   async fn init() -> Result<(), String> {
      let decorator = decorate(Hook::Names.into(), Decoration::AuthorName.name(), 0)
         .map_err(|err| err.name())?;
      let profiles = observe(Hook::Profiles.into(), &Route {
         method:   Some(Method::Get),
         endpoint: Api::Profile.into(),
      });
      STATE.with_borrow_mut(|state| {
         state.decorator = Some(decorator);
         state._profiles = Some(profiles);
      });
      Ok(())
   }

   async fn discord_response(_tag: Hook, request: Request, status: u16, body: &Body) {
      if !(200..300).contains(&status) {
         return;
      }
      let (Some(user), Some(profile)) = (profile_of(&request.path), body.json()) else {
         return;
      };
      let pronouns_in = |key: &str| {
         profile
            .get(key)
            .and_then(|part| part.get("pronouns"))
            .and_then(|pronouns| pronouns.text())
            .filter(|pronouns| !pronouns.trim().is_empty())
      };
      let pronouns = pronouns_in("guild_member_profile").or_else(|| pronouns_in("user_profile"));
      STATE.with_borrow_mut(|state| {
         let changed = match pronouns {
            Some(pronouns) => state.pronouns.insert(user, pronouns.clone()) != Some(pronouns),
            None => state.pronouns.remove(&user).is_some(),
         };
         if changed && let Some(decorator) = &state.decorator {
            decorator.invalidate(Some(user));
         }
      });
   }

   fn render(_tag: Hook, id: u64) -> Option<Rendered> {
      let options = Options::load();
      if !options.show_self && current_user() == Some(id) {
         return None;
      }
      let pronouns = STATE.with_borrow(|state| state.pronouns.get(&id).cloned())?;
      Some(Rendered {
         pieces: vec![Piece {
            text:  format!("• {}", shown(&pronouns, options.pronouns_format)),
            color: Some(MUTED),
            icons: Vec::new(),
         }],
         tint:   None,
      })
   }

   async fn setting_changed(_key: OptionsKey, _options: Options) {
      STATE.with_borrow(|state| {
         if let Some(decorator) = &state.decorator {
            decorator.invalidate(None);
         }
      });
   }
}

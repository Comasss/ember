//! Copies a link to someone's profile from the menu on them.
//!
//! A port of [Vencord's CopyUserURLs](https://github.com/Vendicated/Vencord/tree/main/src/plugins/copyUserURLs)
//! by castdrian. The link is in angle brackets, as Vencord copies it, so
//! pasting it sends no embed. Desktop only: phones have no menu on people.

use std::cell::RefCell;

use ember::plugin::{
   ui::{
      Action,
      Choice,
      MenuAction,
      MenuTarget,
      add_menu_action,
      copy,
      toast,
   },
};

thread_local! {
   static ROW: RefCell<Option<Action>> = const { RefCell::new(None) };
}

/// What the row copies for `user`.
fn url(user: u64) -> String {
   format!("<https://discord.com/users/{user}>")
}

struct CopyUserUrls;

#[ember_sdk::plugin(
   grants: [],
   platform: ["desktop"],
   description: "Adds Copy User URL to the menu on a person (Desktop)",
   version: "1.0.0",
   author: "Ember, based on Vencord's CopyUserURLs by castdrian",
)]
impl Plugin for CopyUserUrls {
   async fn init() -> Result<(), String> {
      let row = add_menu_action(0, MenuTarget::User, &MenuAction {
         row:         Choice {
            label:  "Copy User URL".to_owned(),
            icon:   None,
            danger: false,
         },
         priority:    0,
         conditional: false,
         children:    Vec::new(),
      })
      .map_err(|err| err.name())?;
      ROW.set(Some(row));
      Ok(())
   }

   async fn menu_action(_tag: u32, _child: Option<u32>, _target: MenuTarget, id: u64) {
      copy(&url(id));
      toast("Copied the user URL");
   }
}

use phoenix_runtime::Decoration;
use plugin_harness::{
   App,
   Read,
   scenario,
};
use serde_json::{
   Value,
   json,
};

fn after_name(app: &App, user: u64) -> String {
   app.decorations(Decoration::AuthorName, user)
      .iter()
      .map(|drawn| drawn.text())
      .collect()
}

fn load_profile(app: &App, user: u64, pronouns: &str, server: Option<&str>) {
   let mut profile = json!({
      "user": { "id": user.to_string(), "username": "someone" },
      "user_profile": { "pronouns": pronouns },
   });
   if let Some(server) = server {
      profile["guild_member_profile"] = json!({ "pronouns": server });
   }
   let _: Value = app.reads(Read::Profile { user }, &profile);
}

scenario!(shows_pronouns_from_a_loaded_profile, |app| {
   let user = app.user().id();
   assert_eq!(after_name(&app, user), "");

   load_profile(&app, user, "They/Them", None);

   assert_eq!(after_name(&app, user), "• they/them");
   assert!(app.requests().is_empty(), "it asks Discord for nothing");
});

scenario!(prefers_the_server_profile, |app| {
   let user = app.user().id();
   load_profile(&app, user, "she/her", Some("she/they"));

   assert_eq!(after_name(&app, user), "• she/they");
});

scenario!(keeps_the_case_when_capitalized, |app| {
   let user = app.user().id();
   load_profile(&app, user, "They/Them", None);

   app.setting("pronounsFormat").pick("CAPITALIZED");

   assert_eq!(after_name(&app, user), "• They/Them");
});

scenario!(hides_your_own_when_asked, |app| {
   load_profile(&app, app.me(), "he/him", None);
   assert_eq!(after_name(&app, app.me()), "• he/him");

   app.setting("showSelf").switch(false);

   assert_eq!(after_name(&app, app.me()), "");
});

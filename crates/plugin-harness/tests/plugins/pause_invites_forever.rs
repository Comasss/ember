use plugin_harness::{
   Api,
   App,
   Server,
   scenario,
};
use serde_json::json;

fn discord_has(app: &App, server: Server, owner: u64, features: &[&str]) {
   app.answer(Api::Server { server: server.id() }, 200, &json!({
      "id": server.id().to_string(),
      "name": "Cats",
      "owner_id": owner.to_string(),
      "features": features,
      "roles": [{ "id": server.id().to_string(), "permissions": "0" }],
   }));
}

fn paused(server: Server, features: &[&str]) -> Api {
   Api::ServerFeatures {
      server:   server.id(),
      features: features.iter().map(|feature| (*feature).to_owned()).collect(),
   }
}

scenario!(pauses_invites_keeping_the_other_features, |app| {
   let server = app.server();
   discord_has(&app, server, app.me(), &["COMMUNITY"]);
   app.reply(paused(server, &["COMMUNITY", "INVITES_DISABLED"]), 200);
   app.pick(0);

   let row = app.server_action();
   assert_eq!(row.label(), "Pause Invites Indefinitely");
   row.press(server.id());

   assert!(app.requests().contains(&paused(server, &["COMMUNITY", "INVITES_DISABLED"])));
   assert_eq!(app.toasts(), ["Invites are paused until you resume them"]);
   assert!(!app.server_action().shown_on(server.id()));
});

scenario!(changes_nothing_unless_confirmed, |app| {
   let server = app.server();
   discord_has(&app, server, app.me(), &[]);

   app.server_action().press(server.id());

   assert!(app.requests().iter().all(|request| !matches!(request, Api::ServerFeatures { .. })));
   assert!(app.toasts().is_empty());
});

scenario!(says_when_invites_are_already_paused, |app| {
   let server = app.server();
   discord_has(&app, server, app.me(), &["INVITES_DISABLED"]);

   app.server_action().press(server.id());

   assert_eq!(app.toasts(), ["Invites are already paused"]);
   assert!(!app.server_action().shown_on(server.id()));
});

scenario!(says_when_discord_refuses, |app| {
   let server = app.server();
   discord_has(&app, server, app.user().id(), &[]);
   app.reply(paused(server, &["INVITES_DISABLED"]), 403);
   app.pick(0);

   app.server_action().press(server.id());

   assert_eq!(app.toasts(), ["Pausing invites needs the Manage Server permission"]);
   assert!(app.server_action().shown_on(server.id()));
});

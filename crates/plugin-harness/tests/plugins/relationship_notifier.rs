use std::time::Duration;

use plugin_harness::{
   App,
   Change,
   scenario,
};

/// Past the plugin's wait for a request showing the removal was the account's own.
const GRACE: Duration = Duration::from_secs(2);

fn titles(app: &App) -> Vec<String> {
   app.banners().into_iter().map(|banner| banner.title).collect()
}

scenario!(tells_when_a_server_removes_you, |app| {
   let server = app.server();
   app.restart();

   app.change(Change::ServerGone { server: server.id() });
   app.elapse(GRACE);

   assert_eq!(titles(app), [format!("You were removed from the server {}", server.name())]);
});

scenario!(says_nothing_when_you_leave_a_server_yourself, |app| {
   let server = app.server();
   app.restart();

   app.client_sends("DELETE", &format!("/users/@me/guilds/{}", server.id()), 204);
   app.change(Change::ServerGone { server: server.id() });
   app.elapse(GRACE);

   assert!(titles(app).is_empty());
});

scenario!(tells_when_a_group_removes_you, |app| {
   let group = app.group("Weekend plans");
   app.restart();

   app.change(Change::GroupGone { channel: group.id() });
   app.elapse(GRACE);

   assert_eq!(titles(app), ["You were removed from the group Weekend plans"]);
});

scenario!(tells_when_a_friend_removes_you, |app| {
   let friend = app.user();
   friend.befriend();
   app.restart();

   app.change(Change::Unfriended { user: friend.id() });
   app.elapse(GRACE);

   assert_eq!(titles(app), [format!("user{} removed you as a friend", friend.id())]);
});

scenario!(says_nothing_when_you_unfriend_them, |app| {
   let friend = app.user();
   friend.befriend();
   app.restart();

   app.client_sends("DELETE", &format!("/users/@me/relationships/{}", friend.id()), 204);
   app.change(Change::Unfriended { user: friend.id() });
   app.elapse(GRACE);

   assert!(titles(app).is_empty());
});

scenario!(tells_when_a_friend_request_is_taken_back, |app| {
   let someone = app.user();

   app.change(Change::RequestWithdrawn { user: someone.id() });
   app.elapse(GRACE);

   assert_eq!(titles(app), [format!(
      "The friend request from user{} was taken back",
      someone.id()
   )]);
});

scenario!(tells_of_servers_lost_while_discord_was_closed, |app| {
   let (_kept, lost) = (app.server(), app.server());
   let name = lost.name();
   app.restart();

   lost.lose();
   app.restart();

   assert_eq!(titles(app), [format!("You are no longer in the server {name}")]);
});

scenario!(stays_quiet_about_servers_when_told_to, |app| {
   let server = app.server();
   app.restart();
   app.setting("servers").switch(false);

   app.change(Change::ServerGone { server: server.id() });
   app.elapse(GRACE);

   assert!(titles(app).is_empty());
});

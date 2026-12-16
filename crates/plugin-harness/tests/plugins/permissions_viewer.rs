use plugin_harness::{
   Api,
   App,
   scenario,
};

fn texts(app: &App) -> Vec<String> {
   app.page().texts().into_iter().map(str::to_owned).collect()
}

scenario!(lists_a_servers_roles_and_what_they_allow, |app| {
   let server = app.server();
   app.reply(Api::Roles { server: server.id() }, 200);
   let row = app.server_action();
   assert_eq!(row.label(), "View Permissions");
   row.press(server.id());

   let texts = texts(app);
   for expected in [
      "Moderators",
      "Kick Members, Manage Messages",
      "@everyone",
      "View Channels, Send Messages",
   ] {
      assert!(texts.iter().any(|text| text == expected), "no {expected:?} in {texts:?}");
   }
});

scenario!(credits_each_permission_to_a_members_role, |app| {
   let server = app.server();
   let _ = server.channel().open();
   let user = app.user();
   server.member(user).give(server.moderators());
   app.reply(Api::Roles { server: server.id() }, 200);

   let row = app.user_action();
   assert!(row.shown_on(user));
   row.press(user);

   let texts = texts(app);
   for expected in [
      "Kick Members: from Moderators",
      "Manage Messages: from Moderators",
      "View Channels: from @everyone",
   ] {
      assert!(texts.iter().any(|text| text == expected), "no {expected:?} in {texts:?}");
   }
});

scenario!(hides_the_person_row_outside_servers, |app| {
   let _ = app.dm().open();

   assert!(!app.user_action().shown_on(app.user()));
});

scenario!(shows_a_channels_overwrites, |app| {
   let channel = app.server().channel();
   app.reply(Api::ChannelRead { channel: channel.id() }, 200);
   app.channel_action().press(channel.id());

   let page = app.page();
   assert_eq!(page.title(), "#general · permissions");
   let texts = texts(app);
   for expected in ["You", "Allowed: View Channels", "Denied: Send Messages"] {
      assert!(texts.iter().any(|text| text == expected), "no {expected:?} in {texts:?}");
   }
});

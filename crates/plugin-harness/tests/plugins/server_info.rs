use plugin_harness::{
   Api,
   scenario,
};

scenario!(shows_what_discord_says_of_the_server, |app| {
   let server = app.server();
   app.reply(Api::Server { server: server.id() }, 200);
   let row = app.server_action();
   assert_eq!(row.label(), "Server Info");
   row.press(server.id());

   let page = app.page();
   assert_eq!(page.title(), server.name());
   let texts = page.texts();
   for expected in [
      "Server Owner",
      "You",
      "discord.gg/fake",
      "en-US",
      "Medium",
      "7 (Level 1)",
      "Friends (0)",
   ] {
      assert!(texts.contains(&expected), "no {expected:?} in {texts:?}");
   }
});

scenario!(lists_the_friends_in_it, |app| {
   let (server, friend, stranger) = (app.server(), app.user(), app.user());
   friend.befriend();
   let _ = server.member(friend);
   let _ = server.member(stranger);

   app.server_action().press(server.id());

   let texts = app.page().texts().into_iter().map(str::to_owned).collect::<Vec<_>>();
   assert!(texts.contains(&"Friends (1)".to_owned()), "{texts:?}");
   assert!(texts.contains(&format!("user{}", friend.id())), "{texts:?}");
   assert!(!texts.contains(&format!("user{}", stranger.id())), "{texts:?}");
});

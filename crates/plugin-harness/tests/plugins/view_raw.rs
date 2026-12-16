use plugin_harness::{
   Message,
   scenario,
};

scenario!(opens_a_page_with_the_raw_text, |app| {
   app.action().press(&Message::new(900).saying("**hi**"));

   let page = app.page();
   assert_eq!(page.title(), "View Raw · someone");
   assert!(page.texts().contains(&"**hi**"));
   assert_eq!(page.buttons(), [
      "Copy raw message",
      "Copy raw JSON",
      "Copy message ID"
   ]);
});

scenario!(copies_the_message_id, |app| {
   app.action().press(&Message::new(900).saying("**hi**"));

   app.page().press(2);

   assert_eq!(app.copied(), ["900"]);
   assert_eq!(app.toasts(), ["Copied message ID"]);
});

scenario!(offers_no_raw_text_for_a_message_without_any, |app| {
   app.action().press(&Message::new(900));

   assert_eq!(app.page().buttons(), ["Copy raw JSON", "Copy message ID"]);
});

scenario!(opens_a_channel_as_the_cache_holds_it, |app| {
   let channel = app.server().channel();
   let row = app.channel_action();
   assert_eq!(row.label(), "View Raw");
   row.press(channel.id());

   let page = app.page();
   assert_eq!(page.title(), "View Raw · channel");
   assert!(
      page
         .texts()
         .iter()
         .any(|text| text.contains(&format!("\"{}\"", channel.id())))
   );
   assert_eq!(page.buttons(), ["Copy raw JSON", "Copy channel ID"]);
   page.press(1);
   assert_eq!(app.copied(), [channel.id().to_string()]);
});

scenario!(opens_a_server_as_the_cache_holds_it, |app| {
   let server = app.server();
   app.server_action().press(server.id());

   let page = app.page();
   assert_eq!(page.title(), "View Raw · server");
   assert!(page.texts().iter().any(|text| text.contains("member_count")));
   assert_eq!(page.buttons(), ["Copy raw JSON", "Copy server ID"]);
});

scenario!(says_so_for_a_server_it_has_not_cached, |app| {
   app.server_action().press(4_242_424_242);

   assert_eq!(app.toasts(), ["This server is not cached, nothing to show"]);
});

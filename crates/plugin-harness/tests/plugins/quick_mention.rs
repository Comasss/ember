use plugin_harness::{
   Message,
   scenario,
};

scenario!(mentions_the_author_in_the_message_box, |app| {
   let action = app.action();
   assert_eq!(action.label(), "Quick Mention");
   action.press(&Message::new(900).by(42).saying("hi"));

   assert_eq!(app.composed(), ["<@42> "]);
});

scenario!(shows_on_messages_with_an_author, |app| {
   assert!(app.action().shown_on(&Message::new(900).by(42)));
});

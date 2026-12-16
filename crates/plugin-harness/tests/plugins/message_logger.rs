use phoenix_runtime::Decoration;
use plugin_harness::{
   App,
   Event,
   Message,
   scenario,
};

fn under(app: &App, message: u64) -> String {
   app.decorations(Decoration::MessageContent, message)
      .iter()
      .map(|drawn| drawn.text())
      .collect()
}

fn tinted(app: &App, message: u64) -> bool {
   app.decorations(Decoration::MessageText, message)
      .iter()
      .any(|drawn| drawn.tint.is_some())
}

fn said(id: u64, text: &str) -> Message {
   Message::new(id).by(42).saying(text)
}

scenario!(keeps_a_deleted_message_and_marks_it, |app| {
   let message = said(900, "hello");
   app.gateway(Event::MessageCreate, &message);

   assert!(app.receive(Event::MessageDelete, &message).is_none());

   assert_eq!(under(app, 900), "Deleted");
   assert!(tinted(app, 900));
});

scenario!(keeps_a_message_deleted_before_it_was_seen_arriving, |app| {
   let message = said(901, "from before");
   app.draw(&message);

   assert!(app.receive(Event::MessageDelete, &message).is_none());

   assert_eq!(under(app, 901), "Deleted");
});

scenario!(shows_what_an_edited_message_said, |app| {
   app.gateway(Event::MessageCreate, &said(902, "first"));

   let edited = app
      .receive(Event::MessageUpdate, &said(902, "second"))
      .expect("the edit reaches discord");
   assert_eq!(edited.content(), "second");

   assert_eq!(under(app, 902), "Before an edit: first\n");
});

scenario!(reads_the_text_before_an_edit_it_did_not_see_arrive, |app| {
   app.draw(&said(903, "drawn"));

   assert!(app.receive(Event::MessageUpdate, &said(903, "changed")).is_none());

   assert_eq!(under(app, 903), "Before an edit: drawn\n");
});

scenario!(leaves_ignored_users_alone, |app| {
   app.setting("ignoreUsers").text("42");
   let message = said(904, "hello");
   app.gateway(Event::MessageCreate, &message);

   assert!(app.receive(Event::MessageDelete, &message).is_some());
   assert!(under(app, 904).is_empty());
});

scenario!(clears_the_log, |app| {
   let message = said(905, "hello");
   app.gateway(Event::MessageCreate, &message);
   let _ = app.receive(Event::MessageDelete, &message);

   app.setting("clearLog").press();

   assert!(under(app, 905).is_empty());
   assert!(app.toasts().contains(&"Cleared the message log".to_owned()));
});

scenario!(keeps_only_as_many_messages_as_set, |app| {
   app.setting("maxMessages").number(1.0);
   for id in [906, 907] {
      let message = said(id, "hello");
      app.gateway(Event::MessageCreate, &message);
      let _ = app.receive(Event::MessageDelete, &message);
   }

   assert!(under(app, 906).is_empty());
   assert_eq!(under(app, 907), "Deleted");
});

scenario!(forgets_one_message_from_its_menu, |app| {
   let message = said(908, "hello");
   app.gateway(Event::MessageCreate, &message);
   let _ = app.receive(Event::MessageDelete, &message);

   let action = app.action();
   assert_eq!(action.label(), "Remove Message History");
   assert!(action.shown_on(&message));
   action.press(&message);

   assert!(under(app, 908).is_empty());
   assert!(!app.action().shown_on(&message));
});

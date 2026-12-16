use phoenix_runtime::Decoration;
use plugin_harness::{
   App,
   Event,
   Message,
   scenario,
};

fn pictured(id: u64) -> Message {
   Message::new(id).by(42).saying("look").file("cat.png").embed()
}

/// `message` as Discord shows it, on screen to right click.
fn on_screen(app: &App, message: &Message) {
   app.receive(Event::MessageCreate, message)
      .expect("Discord takes the message");
}

fn under(app: &App, message: u64) -> String {
   app.decorations(Decoration::MessageContent, message)
      .iter()
      .map(|drawn| drawn.text())
      .collect()
}

scenario!(offers_to_hide_only_messages_with_media, |app| {
   let hide = app.action_labelled("Hide Media");
   assert!(hide.shown_on(&pictured(900)));
   assert!(!hide.shown_on(&Message::new(901).saying("just text")));
   assert!(!app.action_labelled("Show Media").shown_on(&pictured(900)));
});

scenario!(hides_the_media_and_shows_them_again, |app| {
   let message = pictured(900);
   on_screen(&app, &message);

   app.action_labelled("Hide Media").press(&message);
   let hidden = app.edited().expect("the plugin updates the message");
   assert!(hidden.files().is_empty());
   assert!(hidden.titles().is_empty());
   assert_eq!(hidden.content(), "look");
   assert_eq!(under(&app, 900), "Media hidden");

   assert!(app.action_labelled("Show Media").shown_on(&message));
   app.action_labelled("Show Media").press(&message);
   let shown = app.edited().expect("the plugin updates the message");
   assert_eq!(shown.files(), ["cat.png"]);
   assert_eq!(under(&app, 900), "");
});

scenario!(keeps_media_hidden_through_an_edit, |app| {
   let message = pictured(900);
   on_screen(&app, &message);
   app.action_labelled("Hide Media").press(&message);
   drop(app.edited());

   let edited = app
      .receive(Event::MessageUpdate, &message)
      .expect("the edit reaches Discord");
   assert!(edited.files().is_empty());
});

scenario!(remembers_what_it_hid_after_a_restart, |app| {
   let message = pictured(900);
   on_screen(&app, &message);
   app.action_labelled("Hide Media").press(&message);
   drop(app.edited());

   app.restart();

   assert!(app.action_labelled("Show Media").shown_on(&message));
});

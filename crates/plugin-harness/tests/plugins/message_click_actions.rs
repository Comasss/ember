use phoenix_runtime::Gesture;
use plugin_harness::{
   Message,
   scenario,
};

scenario!(edits_your_own_message_on_a_double_click, |app| {
   let mine = Message::new(900).by(app.me()).saying("typo");

   assert_eq!(app.double_tap(&mine), Some(Gesture::Edit));
});

scenario!(replies_to_someone_elses_on_a_double_click, |app| {
   let theirs = Message::new(901).by(42).saying("hi");

   assert_eq!(app.double_tap(&theirs), Some(Gesture::Reply));
});

scenario!(leaves_replies_to_discord_when_turned_off, |app| {
   app.setting("enableDoubleClickToReply").switch(false);

   assert_eq!(app.double_tap(&Message::new(902).by(42)), None);
});

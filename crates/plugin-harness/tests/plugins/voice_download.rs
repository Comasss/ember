use plugin_harness::{
   Message,
   scenario,
};

scenario!(shows_only_on_voice_messages, |app| {
   let row = app.action();
   assert!(row.shown_on(&Message::new(900).voice()));
   assert!(!row.shown_on(&Message::new(901).file("song.ogg")));
   assert!(!row.shown_on(&Message::new(902).saying("hi")));
});

scenario!(opens_the_recording, |app| {
   app.action().press(&Message::new(900).voice());

   assert_eq!(app.opened(), [
      "https://cdn.discordapp.com/attachments/900/1/voice-message.ogg"
   ]);
});

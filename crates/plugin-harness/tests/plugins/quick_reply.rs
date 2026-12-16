use phoenix_runtime::{
   Gesture,
   MessageStart,
};
use plugin_harness::{
   Change,
   Event,
   Message,
   scenario,
};

const CHANNEL: u64 = 1;

const fn reply(message: u64) -> Option<MessageStart> {
   Some(MessageStart {
      gesture: Gesture::Reply,
      message,
   })
}

const fn edit(message: u64) -> Option<MessageStart> {
   Some(MessageStart {
      gesture: Gesture::Edit,
      message,
   })
}

scenario!(moves_a_reply_up_and_down_through_the_channel, |app| {
   for id in [900, 901, 902] {
      app.gateway(Event::MessageCreate, &Message::new(id).by(42).in_channel(CHANNEL));
   }

   assert_eq!(app.message_key(CHANNEL, true, false), reply(902));
   assert_eq!(app.message_key(CHANNEL, true, false), reply(901));
   assert_eq!(app.message_key(CHANNEL, true, false), reply(900));
   assert_eq!(app.message_key(CHANNEL, true, false), None);
   assert_eq!(app.message_key(CHANNEL, false, false), reply(902));
   assert_eq!(app.message_key(CHANNEL, false, false), None);
});

scenario!(edits_only_your_own_messages, |app| {
   app.gateway(Event::MessageCreate, &Message::new(900).by(app.me()).in_channel(CHANNEL));
   app.gateway(Event::MessageCreate, &Message::new(901).by(42).in_channel(CHANNEL));
   app.gateway(Event::MessageCreate, &Message::new(902).by(app.me()).in_channel(CHANNEL));

   assert_eq!(app.message_key(CHANNEL, true, true), edit(902));
   assert_eq!(app.message_key(CHANNEL, true, true), edit(900));
});

scenario!(skips_deleted_messages, |app| {
   for id in [900, 901] {
      app.gateway(Event::MessageCreate, &Message::new(id).by(42).in_channel(CHANNEL));
   }
   app.gateway(Event::MessageDelete, &Message::new(901).in_channel(CHANNEL));

   assert_eq!(app.message_key(CHANNEL, true, false), reply(900));
});

scenario!(skips_blocked_users_unless_switched_off, |app| {
   let user = app.user().id();
   app.gateway(Event::MessageCreate, &Message::new(900).by(42).in_channel(CHANNEL));
   app.gateway(Event::MessageCreate, &Message::new(901).by(user).in_channel(CHANNEL));
   app.change(Change::Blocked { user });

   assert_eq!(app.message_key(CHANNEL, true, false), reply(900));

   app.setting("ignoreBlockedAndIgnored").switch(false);
   assert_eq!(app.message_key(CHANNEL, false, false), reply(901));
});

scenario!(starts_from_the_newest_message_in_another_channel, |app| {
   app.gateway(Event::MessageCreate, &Message::new(900).by(42).in_channel(CHANNEL));
   app.gateway(Event::MessageCreate, &Message::new(901).by(42).in_channel(CHANNEL));
   app.gateway(Event::MessageCreate, &Message::new(950).by(42).in_channel(2));

   assert_eq!(app.message_key(CHANNEL, true, false), reply(901));
   assert_eq!(app.message_key(2, true, false), reply(950));
   assert_eq!(app.message_key(CHANNEL, true, false), reply(901));
});

scenario!(leaves_the_key_to_discord_where_nothing_was_said, |app| {
   assert_eq!(app.message_key(CHANNEL, true, false), None);
});

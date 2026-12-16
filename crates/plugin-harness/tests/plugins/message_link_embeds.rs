use phoenix_runtime::Decoration;
use plugin_harness::{
   Api,
   App,
   Message,
   scenario,
};

const CHANNEL: u64 = 100_000_000_000_000_005;
const LINKED: u64 = 100_000_000_000_000_777;

fn under(app: &App, message: u64) -> Vec<String> {
   app.decorations(Decoration::MessageContentMarkup, message)
      .iter()
      .map(|drawn| drawn.text())
      .collect()
}

fn link() -> String {
   format!("https://discord.com/channels/@me/{CHANNEL}/{LINKED}")
}

scenario!(quotes_the_linked_message, |app| {
   app.reply(
      Api::Around {
         channel: CHANNEL,
         message: LINKED,
      },
      200,
   );
   app.draw(&Message::new(900).saying(&format!("look at {} here", link())));

   assert_eq!(under(app, 900), [format!(
      "> **someone** in <#{CHANNEL}>\n> linked message {LINKED}"
   )]);
});

scenario!(skips_links_in_angle_brackets, |app| {
   app.draw(&Message::new(901).saying(&format!("look at <{}>", link())));

   assert!(under(app, 901).is_empty());
});

scenario!(leaves_messages_without_links_alone, |app| {
   app.draw(&Message::new(902).saying("https://example.com/channels/1/2/3"));

   assert!(under(app, 902).is_empty());
});

scenario!(skips_listed_channels, |app| {
   app.reply(
      Api::Around {
         channel: CHANNEL,
         message: LINKED,
      },
      200,
   );
   app.setting("idList").text(&CHANNEL.to_string());
   app.draw(&Message::new(903).saying(&link()));

   assert!(under(app, 903).is_empty());
});

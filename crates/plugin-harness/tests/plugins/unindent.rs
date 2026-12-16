use plugin_harness::{
   Event,
   Message,
   Read,
   scenario,
};
use serde_json::{
   Value,
   json,
};

const INDENTED: &str = "see:\n```rs\n    fn main() {\n        go();\n    }\n```";
const FLUSH: &str = "see:\n```rs\nfn main() {\n    go();\n}\n```";

scenario!(unindents_code_the_account_sends, |app| {
   assert_eq!(app.send(INDENTED).as_deref(), Some(FLUSH));
});

scenario!(leaves_text_without_indented_code_alone, |app| {
   assert_eq!(app.send("  just text").as_deref(), Some("  just text"));
   assert_eq!(app.send(FLUSH).as_deref(), Some(FLUSH));
   assert_eq!(app.send("```  one line```").as_deref(), Some("```  one line```"));
});

scenario!(counts_a_tab_as_four_spaces, |app| {
   assert_eq!(
      app.send("```\n\tif x {\n\t    y\n\t}\n```").as_deref(),
      Some("```\nif x {\n    y\n}\n```")
   );
});

scenario!(unindents_code_in_an_edit, |app| {
   assert_eq!(app.edit(900, INDENTED).as_deref(), Some(FLUSH));
});

scenario!(unindents_code_that_arrives, |app| {
   let got = app
      .receive(Event::MessageCreate, &Message::new(900).saying(INDENTED))
      .expect("the message reaches Discord");
   assert_eq!(got.content(), FLUSH);
});

scenario!(unindents_code_in_loaded_history, |app| {
   let page: Vec<Value> = app.reads(Read::History { channel: 1 }, &json!([
      { "id": "900", "channel_id": "1", "content": INDENTED },
      { "id": "901", "channel_id": "1", "content": "hi" },
   ]));
   assert_eq!(page[0]["content"], FLUSH);
   assert_eq!(page[1]["content"], "hi");
});

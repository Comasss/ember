use plugin_harness::{
   Message,
   scenario,
};

const NOTES: &str = "https://cdn.discordapp.com/attachments/900/1/notes.txt";

scenario!(shows_only_on_messages_with_a_text_file, |app| {
   let row = app.action();
   assert!(row.shown_on(&Message::new(900).file("notes.txt")));
   assert!(row.shown_on(&Message::new(901).file("main.rs")));
   assert!(!row.shown_on(&Message::new(902).file("cat.png")));
   assert!(!row.shown_on(&Message::new(903).saying("hi")));
});

scenario!(copies_the_file_text, |app| {
   app.web_text(NOTES, 200, "line one\nline two\n");

   app.action().press(&Message::new(900).file("notes.txt"));

   assert_eq!(app.copied(), ["line one\nline two\n"]);
   assert_eq!(app.toasts(), ["Copied the file's contents"]);
});

scenario!(asks_which_file_when_there_are_two, |app| {
   app.web_text("https://cdn.discordapp.com/attachments/900/2/b.md", 200, "# b");
   app.pick(1);

   app.action().press(&Message::new(900).file("a.txt").file("b.md"));

   assert_eq!(app.copied(), ["# b"]);
});

scenario!(says_so_when_the_file_does_not_download, |app| {
   app.web_text(NOTES, 404, "");

   app.action().press(&Message::new(900).file("notes.txt"));

   assert!(app.copied().is_empty());
   assert_eq!(app.toasts(), ["Couldn't download the file"]);
});

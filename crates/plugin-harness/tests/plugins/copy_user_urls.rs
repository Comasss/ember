use plugin_harness::scenario;

scenario!(copies_a_link_to_their_profile, |app| {
   let user = app.user();
   let row = app.user_action();
   assert_eq!(row.label(), "Copy User URL");
   row.press(user);

   assert_eq!(app.copied(), [format!("<https://discord.com/users/{}>", user.id())]);
   assert_eq!(app.toasts(), ["Copied the user URL"]);
});

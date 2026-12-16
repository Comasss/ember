use phoenix_runtime::Decoration;
use plugin_harness::{
   App,
   Change,
   scenario,
};

const DESKTOP: &str = "\u{1F5A5}";
const MOBILE: &str = "\u{1F4F1}";

fn beside(app: &App, spot: Decoration, user: u64) -> Vec<String> {
   app.decorations(spot, user)
      .iter()
      .map(|drawn| drawn.text())
      .collect()
}

scenario!(marks_each_device_someone_is_online_on, |app| {
   let user = app.user().id();

   app.change(Change::Online {
      user,
      status: "online",
      clients: &["desktop", "mobile"],
   });

   let both = format!("{DESKTOP}{MOBILE}");
   assert_eq!(beside(app, Decoration::MemberName, user), [both.clone()]);
   assert_eq!(beside(app, Decoration::AuthorName, user), [both]);
});

scenario!(drops_the_marks_when_they_go_offline, |app| {
   let user = app.user().id();
   app.change(Change::Online {
      user,
      status: "dnd",
      clients: &["mobile"],
   });
   assert_eq!(beside(app, Decoration::MemberName, user), [MOBILE]);

   app.change(Change::Online {
      user,
      status: "offline",
      clients: &[],
   });

   assert!(beside(app, Decoration::MemberName, user).is_empty());
});

scenario!(marks_friends_from_the_rest_of_the_session, |app| {
   let friend = app.user();
   friend.befriend();

   app.change(Change::Presences);

   assert_eq!(beside(app, Decoration::MemberName, friend.id()), [DESKTOP]);
});

scenario!(leaves_messages_alone_when_told_to, |app| {
   let user = app.user().id();
   app.setting("messages").switch(false);

   app.change(Change::Online {
      user,
      status: "idle",
      clients: &["web"],
   });

   assert!(beside(app, Decoration::AuthorName, user).is_empty());
   assert_eq!(beside(app, Decoration::MemberName, user), ["\u{1F310}"]);
});

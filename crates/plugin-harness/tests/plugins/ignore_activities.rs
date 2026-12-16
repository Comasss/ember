use plugin_harness::{
   App,
   scenario,
};
use serde_json::{
   Value,
   json,
};

fn activities() -> Value {
   json!([
      { "name": "Chess", "type": 0, "application_id": "111" },
      { "name": "Spotify", "type": 2 },
      { "name": "Custom Status", "type": 4, "state": "hi" },
   ])
}

fn names(app: &App) -> Vec<String> {
   app.presence(&activities())
      .expect("the update goes out")
      .as_array()
      .expect("activities are a list")
      .iter()
      .map(|activity| activity["name"].as_str().unwrap_or_default().to_owned())
      .collect()
}

scenario!(sends_every_activity_by_default, |app| {
   assert_eq!(names(&app), ["Chess", "Spotify", "Custom Status"]);
});

scenario!(drops_ignored_kinds, |app| {
   app.setting("ignoreListening").switch(true);

   assert_eq!(names(&app), ["Chess", "Custom Status"]);
});

scenario!(keeps_whitelisted_ones_of_an_ignored_kind, |app| {
   app.setting("ignorePlaying").switch(true);
   app.setting("idsList").text("111");

   assert_eq!(names(&app), ["Chess", "Spotify", "Custom Status"]);
});

scenario!(drops_blacklisted_ones_by_id_or_name, |app| {
   app.setting("listMode").pick("blacklist");
   app.setting("idsList").text("111, Spotify");

   assert_eq!(names(&app), ["Custom Status"]);
});

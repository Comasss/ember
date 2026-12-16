use plugin_harness::{
   Api,
   Method,
   scenario,
};
use serde_json::json;

fn invites(method: Method) -> Api {
   Api::Other {
      method,
      path: "/users/@me/invites".to_owned(),
   }
}

scenario!(creates_an_invite, |app| {
   app.answer(invites(Method::Post), 200, &json!({
      "code": "abc123",
      "expires_at": "2026-12-23T10:00:00+00:00",
      "max_uses": 5,
      "uses": 0,
   }));

   drop(app.command("friendinvites", "create"));

   assert_eq!(app.toasts(), [
      "discord.gg/abc123 · Expires: <t:1798020000:R> · Max uses: `5`"
   ]);
});

scenario!(lists_the_invites, |app| {
   app.answer(invites(Method::Get), 200, &json!([
      { "code": "abc123", "expires_at": "2026-12-23T10:00:00+00:00", "max_uses": 5, "uses": 2 },
      { "code": "def456", "expires_at": null, "max_uses": 0, "uses": 0 },
   ]));

   drop(app.command("friendinvites", "view"));

   assert_eq!(app.toasts(), [
      "_discord.gg/abc123_ · Expires: <t:1798020000:R> · Times used: `2/5`\n_discord.gg/def456_ · Expires: never · Times used: `0/0`"
   ]);
});

scenario!(says_when_there_are_none, |app| {
   app.answer(invites(Method::Get), 200, &json!([]));

   drop(app.command("friendinvites", "view"));

   assert_eq!(app.toasts(), ["You have no active friend invites!"]);
});

scenario!(revokes_them_all, |app| {
   app.answer(invites(Method::Delete), 200, &json!([]));

   drop(app.command("friendinvites", "revoke"));

   assert_eq!(app.toasts(), ["All friend invites have been revoked."]);
   assert_eq!(app.requests(), [invites(Method::Delete)]);
});

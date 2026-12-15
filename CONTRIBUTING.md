# Contributing

Read [AGENTS.md](AGENTS.md) before changing code. It maps the crates, the build and debug loops, and the privacy and style rules. For bug reports and questions, see [Help and contributing](README.md#help-and-contributing) in the README.

## Where changes land

Changes land on `main` through GitHub pull requests. Keep one change per commit, carrying everything it needs, and keep unrelated changes in separate pull requests.

## CI

GitHub Actions runs on every push and pull request:

- [`build.yml`](.github/workflows/build.yml) builds the loader for all six desktop targets (Windows, Linux and macOS, each on x86-64 and arm64) and the Windows launcher, runs the host tests, packs every plugin, runs `sigscan check` on both pinned Discord builds of every platform, starts every plugin in the harness on each of them and runs the plugins' scenarios, and evaluates the Nix flake.
- [`live.yml`](.github/workflows/live.yml) runs the pinned Linux Discord in a VM with the loader and every plugin, signed into the harness's fake Discord (`nix/live.nix`).
- [`policy.yml`](.github/workflows/policy.yml) runs `scripts/policy-check.sh`, which fails when code touching the early access screen or a tray icon comes back.

## Releases and prerelease

[`release.yml`](.github/workflows/release.yml) publishes each channel as a GitHub release whose assets are every file the launchers and the runtime download, with `SHA256SUMS`. Pushing a `v<major>.<minor>.<patch>` tag publishes stable, which `releases/latest` serves. A push to the `prerelease` branch replaces the rolling `prerelease` release, which is never marked latest, so changes can be tried there before they reach `main`.

To try prereleases, turn on the prerelease channel in Ember's Updater settings and restart Discord. If a prerelease won't start, switch back without the app: run the installer again with `--channel stable` (`curl -fsSL https://github.com/Comasss/ember/releases/latest/download/ember-linux.sh | sh -s -- --channel stable`, the same for `ember-macos.sh`), or on Windows run `%LOCALAPPDATA%\Ember\ember.exe --channel stable`.

## Plugin tests

Plugins in this repository are Rust compiled to WebAssembly (see the README's Rust plugins section); a JavaScript plugin is for your own use or for sharing as a file or link, not for a pull request here. A wasm plugin comes with tests in `crates/plugin-harness/tests/plugins/<name>.rs`, named after the plugin with `_` for `-`. They are plain Rust that never ends up in the plugin: the harness starts the plugin you built, with no Discord running, and the tests do what a user would and check what the plugin did.

```rust
use plugin_harness::{Api, Message, scenario};

const DELETE: Api = Api::DeleteMessage {
   channel: 500,
   message: 900,
};

scenario!(says_when_discord_refuses, |app| {
   app.reply(DELETE, 403);
   app.action()
      .press(&Message::new(900).in_channel(500).by(app.me()));
   assert_eq!(app.toasts(), ["Delete failed: Discord returned HTTP 403"]);
});
```

Each `scenario!` runs once as every client the plugin supports (Linux, macOS, Windows), on the Discord builds `web/discord.json` pins. Scenarios never reach a real account: the harness answers every Discord request itself. Cover each thing the plugin offers once: a menu row gets pressed, a command gets run, an event it listens for arrives. Edge cases are up to you. Write fixtures by hand, never from a real account's messages.

For a new plugin, add its module to `main.rs` in that folder. Run the tests with `nu scripts/test-plugins.nu --linux <path to discord-phoenix>` (`--help` lists the other clients), plus a module name like `quick_delete` to run one plugin's. `quick_delete.rs` and `message_latency.rs` there are the examples to copy, and `crates/plugin-harness/src/app.rs` is what a test can do. When a test needs something `App` lacks, add it there in the same change.

## Before opening a pull request

- Commit subjects read `area: lowercase imperative`, for example `runtime: add select settings`. A body is optional and explains why.
- Keep clippy clean on every target the change touches. AGENTS.md lists them.
- Test on a real Discord or the live test for anything that touches hooks or UI. A clean build does not exercise them.
- Never include tokens, message content or private account details in commits, logs or screenshots.
- A plugin ported from Vencord credits the original plugin and its authors by name and link, in its manifest and in [PORTING.md](PORTING.md).

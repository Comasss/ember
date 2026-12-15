# The live test

`live.yml` runs the flake's `live-linux-x86_64` check (`nix/live.nix`): the pinned Linux Discord
in a NixOS VM with no network, with Ember's loader and every plugin, signed into
plugin-harness's fake Discord. `plugin-harness live` then checks that the hooks landed, that
every supported plugin started, that the cache rows plugins read still parse, and that Discord
drew what plugins mounted. Nothing reaches Discord or a real account.

## Verdicts

The VM run writes `verdict`, `report.txt` and, when a check failed, `screen.png` (a `grim`
screenshot of the headless sway session). CI uploads them as the `live-linux-x86_64` artifact
and writes the verdict in the job summary.

- **passed**: every check held.
- **skipped**: only drawing checks failed, and the screenshot shows Discord's access screen
  (its "No Access" heading and the words "only available for select users", both read off
  the screenshot with `tesseract`). The fake account has
  no Phoenix access, and Ember never opens that screen, so none of the app is drawn behind it.
  CI shows a warning and lists the skipped checks. It never reports them as passed.
- **failed**: anything else, including drawing checks that fail while the screenshot shows
  something other than the access screen.

The drawing checks are the ones `plugin-harness` prints as `FAIL  drawing:`. They are the canary's
message decorations, the slots that `mount()` accepted, and the slots whose buttons Discord laid
out nowhere. When only these fail, `plugin-harness live` exits 3; any other failure exits 1.

## Drawing checks on a real client (manual, read-only)

To check drawing where it can actually happen, run the read-only probes against your own client
on an account that has Phoenix access legitimately. They only read, and the canary plugin's only
grant is the gateway, so nothing is sent that changes the account. Never run
`plugin-harness probe <shell> buttons` this way: its presses act as the account.

1. Get `plugin-harness` and `canary.wasm`. The harness is in the `host-tools` artifact of a
   `build` run (Linux x86-64), or build it with `cargo build --release -p plugin-harness`, which
   needs clang. `canary.wasm` is an asset of every release, or build and pack it with
   `cargo run --release -p plugin-pack -- plugins/canary --out plugins-wasm` (binaryen 133 or
   newer on `PATH`).
2. Start Discord through Ember with the debug shell on: set `EMBER_DEVTOOLS=1` before starting
   it, or press `Ctrl+Shift+X` (`Cmd+Shift+X` on macOS) once it is up. The shell listens on
   `127.0.0.1:4242` only.
3. Open a server text channel with at least one text message and its header on screen.
4. Read the token Ember wrote in its folder, beside `plugins` (Settings, Ember, Open plugins
   folder, then one level up), and run the probes:

   ```sh
   export EMBER_DEBUG_TOKEN="$(cat ~/.local/share/discord-phoenix/ember/debug-shell-token)"
   plugin-harness probe 127.0.0.1:4242
   plugin-harness probe 127.0.0.1:4242 canary path/to/canary.wasm
   ```

   That path is Linux's default; on Windows the token is `%LOCALAPPDATA%\Ember\debug-shell-token`.

The first probe checks the hooks, the plugins and the cache rows. The second installs the canary
for a moment, waits for Discord to draw its decorations and the slots, then removes it. Both exit
0 when everything held, 3 when only drawing checks failed, and 1 otherwise. Keep the token to
yourself: it is what lets a local program use the debug shell.

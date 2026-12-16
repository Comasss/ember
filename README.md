<div align="center">

# Ember

A client modification and plugin platform for Discord Phoenix on desktop.

[Releases](https://github.com/Comasss/ember/releases) · [Plugin API](crates/runtime/phoenix.d.ts) · [License](LICENSE) · [Notice](NOTICE.md)

</div>

Ember is a client modification for Discord Phoenix, Discord's native Rust client. If you know Vencord, it is the same idea for Phoenix: plugins, quality-of-life changes, custom UI, and themes, managed from settings inside the client. Bundled plugins are Rust compiled to WebAssembly, and you can also install JavaScript plugins, both sandboxed behind a typed plugin API. Ember is a fork of [Sunbird](https://github.com/sunbird-tools/sunbird) that keeps only its desktop plugin system.

Ember runs on Windows, Linux, and macOS. It never patches Discord's files: it loads into Discord when Ember starts it, so a Discord update does not undo it, and uninstalling Ember leaves Discord as it was.

Ember only works on accounts that already have legitimate access to Phoenix. It does nothing to Phoenix's access screen: if Phoenix shows it, Ember leaves it as it is. Early access bugs and missing Phoenix features are not Ember bugs, and they are not worth reporting to Discord.

Ember does not unlock paid features, and no bundled plugin sends your token anywhere. A plugin that talks to a service other than Discord says so in its description.

## Install

Every file comes from Ember's [GitHub releases](https://github.com/Comasss/ember/releases), each with a `SHA256SUMS` you can check it against.

### The installer

Install Discord Phoenix first. Then download the installer for your system from the [latest release](https://github.com/Comasss/ember/releases/latest) and open it:

| System | File |
| --- | --- |
| Windows x86-64 / Arm | `ember-installer-windows-x86_64.exe` / `ember-installer-windows-aarch64.exe` |
| Linux x86-64 / Arm | `ember-installer-linux-x86_64` / `ember-installer-linux-aarch64` |
| macOS Apple silicon / Intel | `ember-installer-macos-arm64` / `ember-installer-macos-x86_64` |

On Linux and macOS, make it runnable first (`chmod +x ember-installer-*`). macOS asks about a downloaded program the first time: open it from Finder with right-click, then Open.

Pick your Discord Phoenix and the channel, then **Install**. The installer needs no administrator rights and installs for your user only. It never changes Discord's own files: Ember starts Discord with its loader from a launcher of its own.

- **Windows:** `ember.exe` in `%LOCALAPPDATA%\Ember`, Ember shortcuts in the Start Menu and on the Desktop, and an entry in Settings → Apps → Installed apps that uninstalls it.
- **Linux:** a launcher that starts Discord through `LD_PRELOAD`, and an **Ember** entry in your app menu.
- **macOS:** `Ember.app` in `~/Applications`, which starts an ad hoc signed copy of Discord Phoenix with Ember loaded.

Before writing anything, the installer checks each download against the release's `SHA256SUMS`, over HTTPS with your system's certificate checks. It copies every file it is about to replace and lists what it wrote in `install.json` in Ember's folder. **Uninstall** puts each of those files back as it was. **Repair** installs again with the saved Discord and channel.

The same file works from a terminal, for scripts and machines without a desktop:

```
ember-installer --install [--discord <path>] [--channel stable|prerelease] [--yes]
ember-installer --repair [--yes]
ember-installer --uninstall [--keep-data] [--yes]
```

`--keep-data` keeps your plugins and settings for a later install. Without `--yes` it asks before changing anything. It exits with 0 when done, 1 on any other failure, 2 for a wrong command line, 3 when it finds no Discord Phoenix, 4 when a download fails or doesn't match its SHA-256, 5 when Ember isn't installed (for `--uninstall` and `--repair`), and 6 when cancelled or when there is no terminal to ask and no `--yes`. `ember-installer --help` lists them too.

[docs/installer-testing.md](docs/installer-testing.md) is how to test it on a real system, in a VM.

### Without the installer

- **Windows 10 or newer (x86-64 and arm64):** install Discord Phoenix first. Then download `ember-windows-x86_64.exe` (or `ember-windows-aarch64.exe` on Arm) from the [latest release](https://github.com/Comasss/ember/releases/latest) and run it once. It needs no administrator rights: it installs to `%LOCALAPPDATA%\Ember` and adds Ember shortcuts to the Start Menu and Desktop. The launcher starts Discord with Ember loaded, updates itself and the loader from the release on each start, and checks that what it downloads is really an Ember launcher or loader. Downloads use Windows' own HTTP stack, so the system proxy and certificate store apply. SmartScreen may ask about the launcher, where "More info" then "Run anyway" starts it.
- **Linux (x86-64 and arm64):** run the command below. It lists Discord Phoenix builds with the one Ember supports first, checks the download's SHA-256, installs Discord into `~/.local/opt/discord-phoenix`, and adds **Ember** to your app menu with a launcher that starts Discord through `LD_PRELOAD`. Unpacking needs `brotli` or `node`. Run it again to switch builds.
- **macOS (Apple silicon and Intel):** quit Discord Phoenix, then run the same command in Terminal with `brotli` or `node` installed. Pick the recommended build and leave "Install Ember for it" selected. Ember is a separate app in your user folder that starts an ad-hoc signed copy of Discord Phoenix with Ember loaded, keeps the copy and loader up to date, and leaves Discord's own app untouched. The copy may ask you to sign in once.

```sh
curl -fsSL https://github.com/Comasss/ember/releases/latest/download/install-discord.sh | sh
```

After installing, open Discord through Ember and go to Settings → Ember. There you can toggle plugins, change their settings, install plugins from a URL or a file, edit their code, and open the JavaScript console. `Ctrl+Shift+X` opens DevTools (`Cmd+Shift+X` on macOS). Ember has no tray icon: everything it offers is in Settings and its keyboard shortcuts.

Phoenix moves quickly while it is in alpha, and Ember hooks its internals. If a new Discord build misbehaves, turn plugins off. When a Discord update gets ahead of Ember, the next start lists the patches that failed and offers a newer Ember once one ships. Until then, start Discord directly from its install folder to use it without plugins.

To try changes before they reach a release, turn on the prerelease channel in Ember's Updater settings, or pass `--channel prerelease` to the launcher.

To remove Ember, use the installer's **Uninstall**, or Settings → Apps on Windows. Without the installer, run `%LOCALAPPDATA%\Ember\ember.exe --uninstall` on Windows. On Linux or macOS, end the install command with `sh -s -- --uninstall`. That removes Discord Phoenix's folder and keeps your login, then prints the command that removes Ember too:

```sh
curl -fsSL https://github.com/Comasss/ember/releases/latest/download/ember-linux.sh | sh -s -- --uninstall
curl -fsSL https://github.com/Comasss/ember/releases/latest/download/ember-macos.sh | sh -s -- --uninstall
```

## Plugins

Plugins are how Ember changes Discord. Bundled plugins are Rust compiled to WebAssembly against `ember-sdk`, and custom plugins can also be JavaScript bundles that Ember runs in QuickJS with a typed `phoenix` object. A plugin can watch or change events as Discord handles them, add UI inside Discord, keep its own settings and data, and, only with permission, talk to Discord or the web.

Manage plugins in Settings → Ember. You can turn a plugin on or off, open its page to change settings and see what it can reach, edit its code, apply updates, or uninstall it. The catalog installs the bundled plugins from Ember's latest release. You can also install a plugin from a local `.js` or `.wasm` file, or an HTTPS link to one, including a GitHub file or a gist (gists support JavaScript plugins only). TypeScript sources need to be bundled to JavaScript first.

The bundled plugins live in [`plugins/`](plugins/). Each release packs them into WebAssembly with `plugin-pack` ([`web/tools/bundle-plugins.ts`](web/tools/bundle-plugins.ts) drives the build) and publishes them with the release, so installed copies update in place.

<details>
<summary>Bundled plugins</summary>

| Plugin | What it does | Platforms |
|---|---|---|
| [`always-expand-roles`](plugins/always-expand-roles) | Always expands the role list in profile popouts (Desktop) | desktop |
| [`always-super`](plugins/always-super) | Sends every reaction you add as a super reaction. Requires Nitro | all |
| [`anonymise-file-names`](plugins/anonymise-file-names) | Anonymises filenames of uploaded attachments while keeping their extensions | all |
| [`bigger-stream-preview`](plugins/bigger-stream-preview) | Opens the preview of someone's stream full size from the menu on them (Desktop) | desktop |
| [`block-keywords`](plugins/block-keywords) | Hides messages containing words or patterns you choose | all |
| [`blur-nsfw`](plugins/blur-nsfw) | Blurs images, videos, and GIFs in NSFW channels until clicked | all |
| [`call-timer`](plugins/call-timer) | Shows how long you have been in a voice call (Desktop, after a restart) | desktop |
| [`clear-urls`](plugins/clear-urls) | Removes tracking parameters from links you send and receive | all |
| [`collapse-channels`](plugins/collapse-channels) | Collapses the channel list to the server rail and brings it back, from a header button or a shortcut | desktop |
| [`copy-file-contents`](plugins/copy-file-contents) | Copy the text of a file attached to a message. From Vencord's [CopyFileContents](https://github.com/Vendicated/Vencord/tree/main/src/plugins/copyFileContents) | all |
| [`copy-user-urls`](plugins/copy-user-urls) | Adds Copy User URL to the menu on a person (Desktop). From Vencord's [CopyUserURLs](https://github.com/Vendicated/Vencord/tree/main/src/plugins/copyUserURLs) | desktop |
| [`ctrl-enter-send`](plugins/ctrl-enter-send) | Enter starts a new line and Ctrl+Enter sends (Desktop) | desktop |
| [`dearrow`](plugins/dearrow) | Replaces YouTube titles and thumbnails in embeds using DeArrow. Warning: Sends the YouTube videos you see to DeArrow (sponsor.ajay.app). | all |
| [`desktop-themes`](plugins/desktop-themes) | Live .theme.css themes on Desktop Phoenix | desktop |
| [`disable-call-idle`](plugins/disable-call-idle) | Stops Discord from leaving a DM call after 3 minutes alone and from moving or disconnecting idle members for server AFK (Desktop) | desktop |
| [`double-click-voice-channel`](plugins/double-click-voice-channel) | Requires double-clicking a voice channel to join it instead of a single click | desktop |
| [`emoji-spam`](plugins/emoji-spam) | Reacts to a message with a series of emojis, or spells a word in letter emojis | all |
| [`favorite-anything`](plugins/favorite-anything) | Adds the GIF favorite star to images, image links and videos (Windows, x86-64 Linux, Android and iOS media viewer) | android, ios, windows-x86_64, linux-x86_64 |
| [`fix-embeds`](plugins/fix-embeds) | Rewrites X/Twitter, Instagram, TikTok, and custom links for working embeds | all |
| [`font-changer`](plugins/font-changer) | Change Discord's fonts on desktop or import a font on Android | android, desktop |
| [`friend-invites`](plugins/friend-invites) | Create, view and revoke friend invite links with /friendinvites. From Vencord's [FriendInvites](https://github.com/Vendicated/Vencord/tree/main/src/plugins/friendInvites) | all |
| [`game-activity-toggle`](plugins/game-activity-toggle) | Adds a game activity button next to Mute button (Desktop) | desktop |
| [`gif-names`](plugins/gif-names) | Names your GIFs so :name: in a message sends them, with a library of every name | all |
| [`gif-paste`](plugins/gif-paste) | Puts a GIF chosen in the picker into the message box instead of sending it (Desktop) | desktop |
| [`gif-shuffle`](plugins/gif-shuffle) | Adds a button to the GIF picker that sends a random favorite GIF | all |
| [`global-badges`](plugins/global-badges) | Shows user badges from other Discord client mods on profiles. Warning: Fetches badges from Equibadges (badges.equicord.org). | all |
| [`hide-attachments`](plugins/hide-attachments) | Hide the attachments and embeds of single messages from their menu. From Vencord's [HideMedia](https://github.com/Vendicated/Vencord/tree/main/src/plugins/hideAttachments) | all |
| [`hide-composer-buttons`](plugins/hide-composer-buttons) | Hides extra buttons in the message bar (Gift, Voice Message, etc.) | all |
| [`ignore-activities`](plugins/ignore-activities) | Keeps chosen activities off the status others see. From Vencord's [IgnoreActivities](https://github.com/Vendicated/Vencord/tree/main/src/plugins/ignoreActivities) | desktop |
| [`ignore-calls`](plugins/ignore-calls) | Silences incoming calls from people or DMs you pick, or every call | all |
| [`member-count`](plugins/member-count) | Shows how many members a server has, and how many are online, in its tooltip in the server list | desktop |
| [`message-click-actions`](plugins/message-click-actions) | Double click a message to reply to it, or your own to edit it. From Vencord's [MessageClickActions](https://github.com/Vendicated/Vencord/tree/main/src/plugins/messageClickActions) | all |
| [`message-latency`](plugins/message-latency) | Marks messages that took long to send with a clock in their header | all |
| [`message-link-embeds`](plugins/message-link-embeds) | Quotes the messages that Discord message links point to, under the link. From Vencord's [MessageLinkEmbeds](https://github.com/Vendicated/Vencord/tree/main/src/plugins/messageLinkEmbeds) | all |
| [`message-logger`](plugins/message-logger) | Keeps deleted messages on screen in red and shows what edited messages said before. The log stays on this device, with a size limit and a button to clear it. From Vencord's [MessageLogger](https://github.com/Vendicated/Vencord/tree/main/src/plugins/messageLogger) | all |
| [`message-tags`](plugins/message-tags) | Saves text as tags that /name sends or a shortcut types, managed with /tags | all |
| [`more-quick-reactions`](plugins/more-quick-reactions) | Shows more quick reactions in the message hover bar | desktop |
| [`native-titlebar`](plugins/native-titlebar) | Uses your system's titlebar and window frame in place of Discord's window buttons (Linux, applies after a restart) | linux |
| [`new-guild-settings`](plugins/new-guild-settings) | Automatically applies mute and notification settings when joining new servers | all |
| [`no-accidental-calls`](plugins/no-accidental-calls) | Hides the call buttons at the top of a DM, so a stray tap can't ring someone | all |
| [`no-ads`](plugins/no-ads) | Hides Nitro, Shop and Quests in the DM list and the Gift button in the message box | all |
| [`no-animations`](plugins/no-animations) | Turns off various Discord animations (Desktop) | windows-x86_64, linux-x86_64, macos-x86_64 |
| [`no-blocked-messages`](plugins/no-blocked-messages) | Hides messages from blocked (and optionally ignored) users completely | all |
| [`no-f1`](plugins/no-f1) | Stops F1 from opening Discord's help page (Desktop) | desktop |
| [`no-pending-count`](plugins/no-pending-count) | Hides the badge counts of incoming friend requests and message requests (Desktop) | desktop |
| [`no-profile-themes`](plugins/no-profile-themes) | Strips profile themes, effects, avatar decorations, and name styles | all |
| [`no-reply-mention`](plugins/no-reply-mention) | Stops your replies from pinging the person you reply to | all |
| [`no-telemetry`](plugins/no-telemetry) | Blocks Discord's analytics events and client metrics | all |
| [`notification-volume`](plugins/notification-volume) | Plays notification, call and other app sounds quieter | desktop |
| [`pause-invites-forever`](plugins/pause-invites-forever) | Pause a server's invites with no end date, from its menu. From Vencord's [PauseInvitesForever](https://github.com/Vendicated/Vencord/tree/main/src/plugins/pauseInvitesForever) | desktop |
| [`permissions-viewer`](plugins/permissions-viewer) | Adds View Permissions to the menus on people, channels and servers (Desktop). From Vencord's [PermissionsViewer](https://github.com/Vendicated/Vencord/tree/main/src/plugins/permissionsViewer) | desktop |
| [`platform-indicators`](plugins/platform-indicators) | Marks people's names with the devices they're online on. From Vencord's [PlatformIndicators](https://github.com/Vendicated/Vencord/tree/main/src/plugins/platformIndicators) | all |
| [`questify`](plugins/questify) | Notifies you of new and finished quests, and hides the ones you don't want | all |
| [`quick-delete`](plugins/quick-delete) | Adds a message action that deletes your message without asking to confirm | all |
| [`quick-mention`](plugins/quick-mention) | Adds a message action that mentions the message's author in the message box. From Vencord's [QuickMention](https://github.com/Vendicated/Vencord/tree/main/src/plugins/quickMention) | all |
| [`quick-reply`](plugins/quick-reply) | Ctrl+Up and Ctrl+Down reply to the messages above, Ctrl+Shift+Up and Ctrl+Shift+Down edit your own. From Vencord's [QuickReply](https://github.com/Vendicated/Vencord/tree/main/src/plugins/quickReply) | desktop |
| [`read-all`](plugins/read-all) | Adds a button under Home in the server list that marks every server as read (Desktop) | desktop |
| [`relationship-notifier`](plugins/relationship-notifier) | Tells you when a friend, a group DM or a server removes you, also of removals while Discord was closed. From Vencord's [RelationshipNotifier](https://github.com/Vendicated/Vencord/tree/main/src/plugins/relationshipNotifier) | all |
| [`reverse-image-search`](plugins/reverse-image-search) | Searches the web for an image in a message, from the message menu. Warning: Opens the image's link on the search engine you pick. | all |
| [`scroll-speed-fix`](plugins/scroll-speed-fix) | Fixes slow mouse wheel scrolling in messages and DMs when Discord is zoomed in (Linux desktop) | linux |
| [`send-and-forget`](plugins/send-and-forget) | Stays in the current channel after forwarding a message to one channel or DM (Desktop) | desktop |
| [`send-timestamps`](plugins/send-timestamps) | Turns a time in backticks, like `13:37` or `1:37pm`, into a Discord timestamp when you send it | all |
| [`server-info`](plugins/server-info) | Adds Server Info to the menu on a server, with its owner, dates, boosts and the friends you have in it (Desktop). From Vencord's [ServerInfo](https://github.com/Vendicated/Vencord/tree/main/src/plugins/serverInfo) | desktop |
| [`server-list-indicators`](plugins/server-list-indicators) | Shows online friend and server counts under Home in the desktop server list | desktop |
| [`session-notifier`](plugins/session-notifier) | Notifies you when your account signs in on a new device | all |
| [`show-me-your-name`](plugins/show-me-your-name) | Shows people's usernames next to their nicknames and display names | all |
| [`show-timeout-duration`](plugins/show-timeout-duration) | Shows remaining timeout duration beside usernames | all |
| [`silent-message-toggle`](plugins/silent-message-toggle) | Sends messages without notifying anyone, always or when they start with a prefix | all |
| [`silent-typing`](plugins/silent-typing) | Prevents Discord from sending typing indicators | all |
| [`spoiler-mode`](plugins/spoiler-mode) | Adds a toggle to automatically spoiler everything you send | all |
| [`spotify-tweaks`](plugins/spotify-tweaks) | Keeps Spotify playing while you talk in voice and keeps its activity while you are idle | desktop |
| [`stream-codec-selector`](plugins/stream-codec-selector) | Choose preferred video and audio codecs and a fallback video codec for streams | desktop |
| [`text-replace`](plugins/text-replace) | Rewrites your outgoing messages by find and replace rules | all |
| [`translate`](plugins/translate) | Translates messages from the message menu, or every message in selected channels, using Kagi or Google. Warning: Sends the text it translates to Kagi or Google. | all |
| [`typing-indicator`](plugins/typing-indicator) | Shows a typing icon at the end of a channel's row in the channel list while someone types in it (Desktop Phoenix on Windows) | windows |
| [`unindent`](plugins/unindent) | Trims the indentation shared by every line of a code block. From Vencord's [Unindent](https://github.com/Vendicated/Vencord/tree/main/src/plugins/unindent) | all |
| [`unsuppress-embeds`](plugins/unsuppress-embeds) | Suppresses or unsuppresses embeds on messages from the message menu | all |
| [`user-messages-pronouns`](plugins/user-messages-pronouns) | Shows pronouns from profiles Discord already loaded after authors' names in chat. From Vencord's [UserMessagesPronouns](https://github.com/Vendicated/Vencord/tree/main/src/plugins/userMessagesPronouns) | desktop |
| [`valid-user`](plugins/valid-user) | Fixes mentions of people Phoenix hasn't loaded showing up as @unknown-user | all |
| [`view-icons`](plugins/view-icons) | Lets you copy and save avatars opened in the media viewer (Desktop) | desktop |
| [`view-raw`](plugins/view-raw) | Opens the raw text and JSON of a message, and on Desktop of a channel or a server, in a viewer. Its channel and server menus are from Vencord's [ViewRaw](https://github.com/Vendicated/Vencord/tree/main/src/plugins/viewRaw) | all |
| [`voice-download`](plugins/voice-download) | Download voice messages from their menu. From Vencord's [VoiceDownload](https://github.com/Vendicated/Vencord/tree/main/src/plugins/voiceDownload) | desktop |
| [`voice-indicator`](plugins/voice-indicator) | Shows a speaker icon next to the name of anyone in a voice channel you can see | all |

</details>

## Writing a plugin

A plugin is either one JavaScript file or a Rust crate compiled to WebAssembly.

- **JavaScript** needs no toolchain: write a `.js` file, install it from Ember Settings, and change it in place. Ember runs it in QuickJS with a typed `phoenix` object. Start here for a plugin you keep for yourself or share as a file or link.
- **Rust** is how the bundled plugins in this repository are written. It builds against `ember-sdk`, and its grants are checked when it compiles. Plugins submitted to this repository must be Rust; see [Rust plugins](#rust-plugins) below.

### Your first JavaScript plugin

**1. Write it.** The plugin below adds a word count under long messages. It has two settings, and it changes the message only in this client; nothing extra is sent to Discord. Save it as `word-count.js`.

```ts
// @description Adds a word count below long messages
// @version 1.0.0
// @author you
// @permissions gateway

const settings = phoenix.settings.define({
  minWords: {
    type: "number",
    title: "Minimum words",
    description: "Only mark messages with at least this many words",
    default: 80,
  },
  includeBots: {
    type: "switch",
    title: "Include bots",
    default: false,
  },
});

phoenix.hook(phoenix.gateway.messageCreate, {
  before(message) {
    if (!settings.includeBots && message.author.bot) return;

    const words = message.content.trim().split(/\s+/).filter(Boolean).length;
    const minimum = Math.max(1, Math.round(settings.minWords));
    if (words < minimum) return;

    message.content += `\n-# ${words} words`;
  },
});
```

The settings appear on the plugin's page in Ember Settings. Read them where you use them, as above, because each property returns the user's current choice. Use `phoenix.on(...)` when a plugin only needs to observe an event after Phoenix handles it; use `phoenix.hook(...)` when it needs to change the payload in `before`, drop it by returning `false`, or run in `after` with the result Phoenix saw.

**2. Install it.** Open Settings → Ember → Plugins and press **+ File** to pick `word-count.js`, or **+ URL** for an HTTPS link to one (a GitHub file or a gist works too). The plugin starts right away, and its page lists its settings and what it can reach.

**3. Change it.** The plugin's page has **Edit Code**, which opens its source in an editor; **Save & Reload** runs the new version at once. Press Ctrl+Shift+X (Cmd+Shift+X on macOS) for Ember DevTools: its Console shows what `phoenix.log` writes and your plugin's errors, and the prompt at the bottom runs JavaScript in the same runtime, so a call like `Object.keys(phoenix)` or `phoenix.commands.list()` can be tried before it goes in a plugin. The prompt runs with your Discord session, like the plugin does.

**4. Get types.** Download [`crates/runtime/phoenix.d.ts`](crates/runtime/phoenix.d.ts) next to your file and add two lines under the header, so an editor such as VS Code checks every `phoenix` call as you type:

```js
// @description Adds a word count below long messages
// @permissions gateway
// @ts-check
/// <reference path="./phoenix.d.ts" />
```

Ember reads the header up to the first line that is not a comment, so the two extra lines change nothing at run time. A plugin written in TypeScript has to be bundled into one `.js` file first, with the `// @` lines kept at the top, for example `esbuild word-count.ts --bundle --format=iife --banner:js="// @description ..." --outfile=word-count.js`.

### A slash command and a shortcut

Commands and shortcuts need no permission. This plugin adds `/flip`, which sends Heads or Tails, and Alt+C, which only shows the result to you:

```js
// @description Flips a coin with /flip or Alt+C
// @version 1.0.0
// @author you

const flip = () => (Math.random() < 0.5 ? "Heads" : "Tails");

phoenix.commands.register({
  name: "flip",
  description: "Flips a coin and sends the result",
  execute() {
    return flip();
  },
});

// Shortcuts are optional in the API, so check that the client has it.
phoenix.ui.addShortcut?.({
  key: "c",
  alt: true,
  run() {
    phoenix.ui.toast(flip());
  },
});
```

`execute` sends what it returns in place of the command, or nothing when it returns nothing; `ctx.reply(text)` answers only the user. Both registrations go away when the plugin is turned off, so nothing has to be undone by hand.

### Plugin files

An installed plugin is one `.js` or `.wasm` file. Ember takes its name from the file name, or from the folder for entry files such as `index.js`. A JavaScript plugin's `// @` lines at the top give its description, version, author, and permissions; a WebAssembly plugin carries the same metadata inside. The example above has no TypeScript-only syntax, so it can be saved as `word-count.js` and installed from a file as written. Other header lines can start a plugin turned off (`// @enabled false`) or name the oldest Ember it needs (`// @min-ember ...`).

An optional `platform` limits which clients can enable a plugin. Ember itself runs only on desktop, but the API keeps the mobile values Sunbird defined so plugins written for both keep working. Use `mobile` (Android and iOS), `desktop` (Windows, Linux and macOS), or an OS name such as `android`, `ios`, `windows`, `linux` or `macos`. An OS can include a CPU family (`linux-x86` or `linux-arm`) or a specific architecture (`linux-x86_64`, `linux-arm64`, `android-armv7` or `android-i686`). `aarch64` is an alias for `arm64`. The architecture is the one the client process runs on.

Both TypeScript manifests and Rust plugin attributes accept a single target (`platform: "mobile"`) or alternatives (`platform: ["android", "linux-x86_64"]`). For a JavaScript bundle, write `// @platform android,linux-x86_64`. Omitting the field keeps the plugin available on every platform. Clients outside the declared targets show **Unsupported**.

### The API at a glance

[`crates/runtime/phoenix.d.ts`](crates/runtime/phoenix.d.ts) is the full reference. Most plugins only need a small part of it:

| API | Use it for |
|---|---|
| `phoenix.gateway`, `phoenix.on`, `phoenix.hook` | Watching or changing gateway events as Phoenix handles them. |
| `phoenix.ui` | Buttons, message accessories and actions, decorations, server tooltips, profile content, dialogs, pages, notifications, clipboard, and toasts. |
| `phoenix.commands` | Slash commands in the message box. |
| `phoenix.messages` | Local-only messages and interceptors for text you send. |
| `phoenix.settings`, `phoenix.storage`, `phoenix.log` | Settings controls, per-plugin JSON storage, and log lines. |
| `phoenix.stores` | Read-only SQL over Phoenix's local cache. |
| `phoenix.discord` | Discord API calls in your session, plus request and response interceptors. |
| `phoenix.fetch` | HTTP requests to other hosts. |
| `phoenix.bridge` | Android host modules by number. Kept in the API, but absent on Ember's desktop clients. |
| `phoenix.themes` | `.theme.css` and `.theme.json` themes on Desktop Phoenix, when the current build supports them. |

### Permissions

Declare only what a plugin uses. Settings, storage, logging, commands, and high-level UI need no permission. Everything else is left out of the plugin's `phoenix` object or refused until it is declared in `// @permissions` (or `permissions` in `manifest.ts`):

- `gateway`: gateway events, and the message cache through `stores`
- `discord`: Discord API requests made as you, and request and response interceptors
- `http`: `fetch` to any host, and images and links from any host
- `messages`: reading and rewriting message and composer text through `messages`
- `gateway-send`: changing or dropping the gateway frames the client sends, like presence and voice state, through `gateway.onSend`
- `hooks`: host modules through `bridge` and the raw view tree. It includes everything above.

Each plugin page in Settings lists what the plugin can reach. An update that asks for more than the copy you have is refused until you remove the plugin and install it again.

A few notes from the type file are worth knowing before you start:

- Some members are optional or only exist on one kind of client. They are marked with `?` in `phoenix.d.ts`, so check for them before calling them.
- Use a setting with `type: "secret"` for API keys and tokens. It is shown masked and kept out of the plugin's log lines.
- A replacement gateway payload is turned back into JSON, so numbers above 2^53 lose precision. Discord IDs in the typed payloads are strings.
- Hooks and settings are removed when a plugin is turned off, reloaded, or uninstalled. If a plugin starts anything else, undo it in `phoenix.onUnload(...)` or with the remover a registration returned.
- QuickJS is not a browser. Do not assume DOM or web globals such as `URLSearchParams` exist.

### Rust plugins

The plugins in this repository are Rust crates in the [`plugins/`](plugins/) workspace, each compiled to a WebAssembly component against [`ember-sdk`](crates/sdk). The SDK is a plugin's one dependency: it re-exports the `wit-bindgen` bindings for the `ember:plugin` interface in [`wit/`](wit/), so a plugin's component imports exactly the grants it declares. A plugin is one `impl Plugin` behind `#[ember_sdk::plugin(..)]`. The attribute carries the manifest (`description`, `version`, `author`, and the optional `platform`, `enabled`, `warning`, `unlisted`, `restart` and `min_ember`) plus `grants`, `tags` (the enum its handlers receive) and `settings` (a `#[derive(Settings)]` struct that becomes the plugin's settings page). Only the handlers the `impl` defines are exported.

```rust
use std::cell::RefCell;

use ember::plugin::{
   entities::Message,
   types::Icon,
   ui::{Action, Choice, MessageAction, add_message_action, insert_composer},
};

thread_local! {
   static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
}

struct CopyId;

#[ember_sdk::plugin(
   description: "Adds a message action that quotes the message's id",
   version: "0.1.0",
   author: "you",
)]
impl Plugin for CopyId {
   async fn init() -> Result<(), String> {
      let action = add_message_action(0, &MessageAction {
         row: Choice {
            label: "Copy id to chat".to_owned(),
            icon: Some(Icon::Mana("Id".to_owned())),
            danger: false,
         },
         priority: 0,
         conditional: false,
         children: Vec::new(),
      })
      .map_err(|err| err.name())?;
      ACTION.set(Some(action));
      Ok(())
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      if let Some(id) = message.id() {
         let _ = insert_composer(&format!("message {id}"));
      }
   }
}
```

Start from [`plugins/example`](plugins/example/src/lib.rs) for a tour of the API (settings, UI, gateway rewrites and slash commands), or read a small one like [`quick-delete`](plugins/quick-delete/src/lib.rs). Good ones to read next are [`silent-typing`](plugins/silent-typing/src/lib.rs) for a request interceptor, [`message-latency`](plugins/message-latency/src/lib.rs) for settings with a gateway hook, [`hide-composer-buttons`](plugins/hide-composer-buttons/src/lib.rs) for settings that add and remove UI as they change, and [`view-raw`](plugins/view-raw/src/lib.rs) for a message action that opens a page. Settings are a struct deriving `ember_sdk::Settings`, with `#[setting(key = "..", title = "..", description = "..", default = ..)]` on each field; `bool` fields are switches, `String` fields text, `f64` fields numbers, and a `#[derive(Choice)]` enum a select. `storage::get` and `storage::set` keep per-plugin JSON, and `log::write` writes to the Console in Ember Settings.

A new plugin is a `plugins/<name>/` crate with a `Cargo.toml` and `src/lib.rs`, added to the members of [`plugins/Cargo.toml`](plugins/Cargo.toml). Run `node web/tools/bundle-plugins.ts --out <dir> my-plugin` to build one plugin for testing; it needs the nightly toolchain that `plugins/rust-toolchain.toml` pins and `wasm-opt` from Binaryen 133 or newer (install it separately or set `WASM_OPT` to its path). On Windows, with the local debug shell enabled for the target client, `.\scripts\dev.ps1 -HotReload my-plugin` bundles it and reloads it through that shell. Leave that shell off outside development, because it can run code with your Discord session. For tests, `nu scripts/test-plugins.nu --linux <discord-phoenix> my_plugin` runs a plugin's `crates/plugin-harness` scenarios against a Discord build; see [CONTRIBUTING.md](CONTRIBUTING.md).

Rust plugins declare `grants` instead of `// @permissions`: `gateway` for gateway events and the message cache, `rewrite` to change or drop them, `discord_read` and `discord_write` for Discord API calls as you, `http` for `fetch`-style requests to other hosts, `messages` for outgoing message text, `native` for loading native libraries (which asks the user first), and `gateway_send` for the frames the client sends. Each grant adds the matching `with-*` world from [`wit/worlds.wit`](wit/worlds.wit), and a handler that needs a grant the plugin did not declare fails to compile.

The repository's bundler also builds a JavaScript plugin from TypeScript: `plugins/<name>/src/index.ts` with a `manifest.ts` exporting a `Phoenix.Manifest`, which it turns into the same `// @` header lines.

## How it works

- **Loader:** [`crates/loader`](crates/loader) builds the native library that starts Ember inside Discord: `phoenix.dll` loaded into the suspended Discord process by the Windows launcher, `libphoenix.so` through `LD_PRELOAD` on Linux, and `libphoenix.dylib` through `DYLD_INSERT_LIBRARIES` in the ad-hoc signed macOS copy.
- **Runtime:** [`crates/runtime`](crates/runtime) runs the WebAssembly plugins in wasmtime and the JavaScript ones in QuickJS, gives each plugin its permission-scoped API, and loads the bundled and installed plugin files. [`crates/runtime-desktop`](crates/runtime-desktop) provides the settings pages, UI, and transport pieces behind that API.
- **Hooks:** gateway events are hooked by walking Phoenix's event registry by name and swapping handler pointers. Ember also hooks GPUI builders, `libdiscord/crates/http` vtables, and native settings directly, with [sunhook](https://github.com/sunbird-tools/sunhook) inline hooks.
- **Pre-release builds:** Phoenix changes often. Ember finds its targets from strings and code shape rather than fixed offsets (`crates/sigs`, checked by `sigscan check`), and a build whose locators miss starts without the patches that missed.
- **Updates:** each release carries the loaders, launchers, plugins, `version.json` with their CRC-32s, and `SHA256SUMS`. The launchers fetch the current loader before each start, and Settings applies plugin updates in place.

## Building from source

<details>
<summary>Repository layout</summary>

| Path | What |
|---|---|
| `crates/loader` | The library Discord loads (`phoenix.dll`, `libphoenix.so`, `libphoenix.dylib`). |
| `crates/runtime` | The shared plugin runtime and the `phoenix` API. |
| `crates/runtime-desktop` | GPUI hooks, HTTP transport hooks, and Ember pages in User Settings. |
| `crates/inject` | The Windows launcher (`ember-windows-x86_64.exe` and `ember-windows-aarch64.exe`). |
| `crates/hook`, `crates/sigs`, `crates/sigscan` | Native hooking, build-independent binary locators, and the `sigscan` CLI. |
| `crates/ui-desktop` | Desktop host primitives: clipboard, URLs, notifications, keyboard shortcuts, and GPUI surface hooks. |
| `crates/stand-in*` | A fake gateway library for testing hooks without Discord. |
| `crates/plugin-harness` | Runs every plugin against the stand-in, and a fake Discord server for the live test. |
| `plugins/` | Bundled Rust plugins, compiled to WebAssembly. |
| `crates/sdk`, `crates/plugin-pack` | `ember-sdk`, the one dependency a wasm plugin needs, and `plugin-pack`, which builds the plugins into components. |
| `wit/` | The `ember:plugin` WIT interface; each grant is an import a plugin opts into. |
| `scripts/` | Desktop installers, release layout, and dev helpers. |
| `web/` | `discord.json` (the Discord build each platform is pinned to) and the plugin bundler. |

</details>

<details>
<summary>Build commands</summary>

- **Windows:** `cargo build --release -p phoenix-loader -p phoenix-inject` for `phoenix.dll` and the launcher. It needs `clang-cl` from LLVM on `PATH` for ShadowHook. `.\scripts\dev.ps1 -Desktop` is the dev loop.
- **Linux:** `cargo build --release -p phoenix-loader` (`target/release/libphoenix.so`).
- **macOS:** `cargo build --release -p phoenix-loader` (`target/release/libphoenix.dylib`).
- **Plugins:** `node web/tools/bundle-plugins.ts --out <dir>` with the nightly toolchain in `plugins/rust-toolchain.toml` and Binaryen 133 or newer.

GitHub Actions builds every target on each push ([`build.yml`](.github/workflows/build.yml)), and [`release.yml`](.github/workflows/release.yml) publishes a release: a `v<major>.<minor>.<patch>` tag publishes stable, and a push to the `prerelease` branch replaces the rolling prerelease.

</details>

## Help and contributing

Questions and bug reports go to [GitHub Issues](https://github.com/Comasss/ember/issues). For a bug report, include your platform, the Ember version shown in Settings, the plugin involved if there is one, and what you did before it happened. Logs help, but remove tokens, message content, and anything private first.

If you are changing code, read [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md), the detailed map of the crates, build and debug workflows, privacy rules, and code style.

<sub>Licensed under [GPL-3.0-or-later](LICENSE). Forked from Sunbird (EUPL-1.2); see [NOTICE](NOTICE.md) for its copyright and the credits. Not affiliated with Discord.</sub>

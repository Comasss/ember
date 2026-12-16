# Porting Vencord's plugins

Every plugin in [Vencord](https://github.com/Vendicated/Vencord)'s `src/plugins` at commit
`a27255465f7c22389c6347a666dce4d70153e520`, without `_api` and `_core`: 168 rows. Ports reimplement a plugin's behavior as a Rust
plugin compiled to WASM, like `quick-delete` and `message-latency`. Vencord's webpack patches
have no counterpart in Phoenix, so no port translates them.

Vencord is GPL-3.0-or-later, like Ember. Each row names the plugin's authors and links its
source; a ported plugin credits them in its manifest and in the README, and keeps this file's
note on what it could not do.

## Decisions

- **Not ported:** `fakeNitro` and `spotifyCrack`, and anything else that unlocks a paid Discord or Spotify feature.
- **Kept from Sunbird:** `spotify-tweaks` keeps Spotify playing while you talk in voice and keeps its activity while you are idle. It unlocks nothing paid.
- **Kept in the host, unused:** the host APIs that could unlock Nitro features stay, since removing plugin-facing API is not allowed, but no bundled plugin may use them to unlock anything.
- **Account risk:** `showHiddenChannels` and `experiments` come last, marked as an account risk, like Ember's own Staff Unlock setting.
- **Third-party services:** a port that talks to anything other than Discord warns about it in its `warning` and never receives the token. `messageLogger` keeps what it logs on this machine only, with a size limit.

## Categories

- **A**: Ember has it already. The note says what differs from Vencord's options and behavior.
- **B**: does not apply. It depends on the web, Electron, DevTools, React or webpack. The note
  says why, or which native part of Ember stands in for it.
- **C**: left out by policy (paid features).
- **C?**: looks like a paid feature to me. Your call: left out, or ported.
- **D**: portable with today's host API. The note names the parts it uses.
- **E**: needs a new host API, named in brackets. Each new API gets its WIT, `phoenix.d.ts`,
  the SDK, a locator in `crates/sigs` checked by `sigscan check` on every pinned build, a
  documented contract, a harness test and a case in the `canary` plugin.

Counts: A: 41, B: 21, C: 2, C?: 3, D: 22, E: 79.

## New host APIs

What category E asks for, by how many plugins need it:

- `tweak`: 28
- `menus`: 8
- `composer`: 7
- `rendering`: 7
- `lists`: 5
- `audio`: 5
- `upload`: 4
- `os`: 4
- `media`: 4
- `presence`: 3
- `navigation`: 3
- `profile`: 3
- `reactions`: 1

- `tweak`: a switch on Discord's own behavior through `tweaks`, one locator each. Small, but
  each is its own patch on Phoenix.
- `profile`: sections in desktop profiles. Desktop has no profile tabs (`add-profile-tab` is
  phones only).
- `composer`: the message box's text as it is typed, replies and edits started on a message by
  id, stickers and pastes.
- `rendering`: drawing inside Discord's own elements: name colors, mentions, code blocks, reply
  previews, the typing line.
- `lists`: the server list's folders, the DM list, the Friends tab, hidden channels.
- `menus`: context menus on roles, emojis, stickers, selected text, the account panel and
  search results. Users, channels and servers have them already.
- `audio`, `media`, `upload`, `presence`, `navigation`, `os`: as named in each note.

## Third-party services

`dearrow` and `translate` (already in Ember), and `reviewDB`, `gifProviderSwitcher`,
`musicRichPresence`, `decor` and `usrbg` connect to services outside Discord. Their
`warning` says so, and none gets the Discord token: `reviewDB` signs in through Discord's
OAuth2 screen (`discord.authorize`). Vencord's `userMessagesPronouns` no longer uses PronounDB,
so it needs no warning.

## Priority

The spec's order, with each plugin's category:

1. `messageLogger` D, `permissionsViewer` D, `platformIndicators` D, `messageLinkEmbeds` D,
   `whoReacted` E, `userVoiceShow` A, `typingTweaks` E, `roleColorEverywhere` E,
   `relationshipNotifier` D, `quickReply` E
2. `messageClickActions` A, `replyTimestamp` E, `mutualGroupDMs` E, `serverInfo` D,
   `favEmojiFirst` E, `pinDms` E, `betterFolders` E, `imageZoom` E, `showHiddenThings` E,
   `fixImagesQuality` E
3. `volumeBooster` E, `voiceMessages` E, `voiceDownload` D, `spotifyControls` D, `customRPC` E,
   `vcNarrator` E, `shikiCodeblocks` E, `petpet` E, `copyFileContents` D, `betterGifPicker` E
4. The rest, by category. `showHiddenChannels` and `experiments` go last, marked as an account
   risk in their descriptions.

Since ports without a new API come first, the first batch proposed is the D plugins of lists 1
and 2 and the A gaps in them: `messageLogger`, `permissionsViewer`, `platformIndicators`,
`messageLinkEmbeds`, `relationshipNotifier`, `serverInfo`, the double-click half of
`messageClickActions`, plus `quickMention`, `copyUserURLs` and `viewRaw`'s channel and server
menus. The E plugins of list 1 (`whoReacted`, `typingTweaks`, `roleColorEverywhere`,
`quickReply`) follow in a batch that adds the `reactions`, `rendering` and `composer` APIs.

## Ported

Batch 1, on the D plugins and the A gaps of the first two priority lists. It needed no new host
API, only harness support to test it.

| Vencord plugin | Ember plugin | Scenarios |
|---|---|---|
| `messageLogger` | `message-logger` | 8 |
| `permissionsViewer` | `permissions-viewer` | 4 |
| `platformIndicators` | `platform-indicators` | 4 |
| `messageLinkEmbeds` | `message-link-embeds` | 4 |
| `relationshipNotifier` | `relationship-notifier` | 8 |
| `serverInfo` | `server-info` | 2 |
| `messageClickActions`, double click | `message-click-actions` | 3 |
| `quickMention` | `quick-mention` | 2 |
| `copyUserURLs` | `copy-user-urls` | 1 |
| `viewRaw`, channels and servers | `view-raw` | 3 more |

Batch 2, the E plugins of the first priority list. One new host API, message keys
(`ui.add-message-keys`, `message-key-handler`, `onEvent("messageKey")`), which needed no new
locator: it reuses the key-down dispatch and the chat pane's Reply and Edit.

| Vencord plugin | Ember plugin | Scenarios |
|---|---|---|
| `quickReply` | `quick-reply` | 6 |

`whoReacted`, `typingTweaks` and `roleColorEverywhere` are blocked: each needs a hook that draws
inside Discord's own elements, and no client that can run one is reachable from CI.

Batch 3, D plugins from the second and third priority lists. No new host API. The harness
learned to answer with text and JSON bodies, send edits, load history, read server feature
changes and send presence updates.

| Vencord plugin | Ember plugin | Scenarios |
|---|---|---|
| `voiceDownload` | `voice-download` | 2 |
| `copyFileContents` | `copy-file-contents` | 4 |
| `hideAttachments` | `hide-attachments` | 4 |
| `unindent` | `unindent` | 6 |
| `friendInvites` | `friend-invites` | 4 |
| `pauseInvitesForever` | `pause-invites-forever` | 4 |
| `userMessagesPronouns` | `user-messages-pronouns` | 4 |
| `ignoreActivities` | `ignore-activities` | 4 |

Each one's limits are in its row below.

## Plugins

Batch is the spec's priority list. Authors are as Vencord credits them.

| Plugin | What it does | Cat | Status | Ember plugin | Batch | Parity notes | Authors |
| --- | --- | --- | --- | --- | --- | --- | --- |
| [accountPanelServerProfile](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/accountPanelServerProfile) | Right click your account panel in the bottom left to view your profile in the current server | E | to port |  |  | [menus] a menu on the account panel, and opening a server profile | Nuckyz, Relitrix |
| [addAttachments](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/addAttachments) | Allows you to add new attachments while editing messages | E | to port |  |  | [upload] attachments on a message being edited | Lumap |
| [alwaysAnimate](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/alwaysAnimate) | Animates anything that can be animated | E | to port |  |  | [tweak] animate avatars, banners and emojis without hover | Fiery |
| [alwaysExpandRoles](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/alwaysExpandRoles) | Always expands the role list in profile popouts | A | exists | `always-expand-roles` |  | Same behavior. Desktop only | Chloe |
| [alwaysTrust](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/alwaysTrust) | Removes the annoying untrusted domain and suspicious file popup | E | to port |  |  | [tweak] skip the untrusted link and suspicious file dialogs | zt, trey |
| [anonymiseFileNames](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/anonymiseFileNames) | Anonymise uploaded file names | A | exists | `anonymise-file-names` |  | Has the naming method. Missing: Vencord's per-upload toggle and `anonymiseByDefault` | fawn |
| [arRPC.web](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/arRPC.web) | Client plugin for arRPC to enable RPC on Discord Web (experimental) | B | won't port |  |  | Discord Web only: Phoenix serves RPC itself | Ducko |
| [autoDndWhilePlaying.discordDesktop](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/autoDndWhilePlaying.discordDesktop) | Automatically updates your online status (online, idle, dnd) when launching games | E | to port |  |  | [presence] running games, and setting the status | thororen |
| [betterFolders](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/betterFolders) | Shows server folders on dedicated sidebar and adds folder related improvements | E | to port |  | 2 | [lists] a folder sidebar in the server list | Juby210, AutumnVN, Nuckyz |
| [betterGifAltText](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/betterGifAltText) | Change GIF alt text from simply being 'GIF' to containing the gif tags / filename | E | to port |  |  | [tweak] GIF alt text; check first whether Phoenix exposes alt text at all | V |
| [betterGifPicker](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/betterGifPicker) | Makes the gif picker open the favourite category by default | E | to port |  | 3 | [tweak] open the GIF picker on Favorites. The `gif-picker` slot exists, but no default tab | Samwich |
| [betterRoleContext](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/betterRoleContext) | Adds options to copy role color / edit role / view role icon when right clicking roles in the... | E | to port |  |  | [menus] a context menu on roles | V, goodbee, NightmareSan |
| [betterRoleDot](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/betterRoleDot) | Copy role colour on RoleDot (accessibility setting) click | E | to port |  |  | [tweak] role dot click copies the color, and dot plus colored names | V, AutumnVN |
| [betterSearch](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/betterSearch) | Allows you to use channel message search options that aren't normally available | E | to port |  |  | [tweak] extra search filters | theo |
| [betterSessions](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/betterSessions) | Enhances the sessions (devices) menu | A | exists, partial | `session-notifier` |  | Partial: has the new-session notification. Missing: custom session names and exact times in Settings, Devices [settings page] | amia |
| [betterSettings](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/betterSettings) | Enhances your settings-menu-opening experience | B | won't port |  |  | Settings menu animations and React menus; Phoenix's settings are native | Kyuuhachi |
| [betterUploadButton](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/betterUploadButton) | Upload with a single click, open menu with right click | E | to port |  |  | [tweak] one click uploads, right click opens the menu | fawn, V |
| [betterYoutubeEmbeds.desktop](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/betterYoutubeEmbeds.desktop) | Block ads & bypass UMG blocks | B | won't port |  |  | Edits YouTube's iframe in Electron. Confirm how Phoenix plays YouTube embeds | coolelectronics, lillith <3, V |
| [biggerStreamPreview](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/biggerStreamPreview) | This plugin allows you to enlarge stream previews | A | exists | `bigger-stream-preview` |  | Same entry point (the menu on a person) | phil |
| [blurNsfw](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/blurNsfw) | Blur attachments in NSFW channels until hovered | A | exists | `blur-nsfw` |  | Conceals until revealed. Missing: `blurAmount`, `blurAllChannels` | V |
| [callTimer](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/callTimer) | Adds a timer to vcs | A | exists | `call-timer` |  | Compare Vencord's `format` (stopwatch or human) | V |
| [characterCounter](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/characterCounter) | Adds a character counter to the chat input | E | to port |  |  | [composer] the composer's text as it is typed | thororen, creations |
| [clearURLs](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/clearURLs) | Automatically removes tracking elements from URLs you send | A | exists | `clear-urls` |  | Also cleans received links. Compare the rule list Vencord fetches | adryd, thororen |
| [clientTheme](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/clientTheme) | Recreation of the old client theme experiment | B | won't port | `desktop-themes` |  | Native substitute: Ember's theme system | Nuckyz |
| [colorSighted](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/colorSighted) | Removes the colorblind-friendly icons from statuses, just like 2015-2017 Discord | E | to port |  |  | [tweak] status icons without the colorblind shapes | lewisakura |
| [consoleJanitor](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/consoleJanitor) | Disables annoying console messages/errors | B | won't port |  |  | DevTools console | Nuckyz, sadan |
| [consoleShortcuts](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/consoleShortcuts) | Adds shorter Aliases for many things on the window | B | won't port |  |  | DevTools console | V |
| [copyEmojiMarkdown](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/copyEmojiMarkdown) | Allows you to copy emojis as formatted string (<:blobcatcozy:1026533070955872337>) | E | to port |  |  | [menus] a context menu on emojis | Happy enderman, Vishnya |
| [copyFileContents](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/copyFileContents) | Adds a button to text file attachments to copy their contents | D | ported | `copy-file-contents` | 3 | A "Copy File Contents" row in the message menu, on messages with a text attachment, where Vencord puts the button on the file. It asks which file when there are several, fetches it over `http` and copies it. Files over 1 MiB, or not UTF-8, are refused | Obsidian, Nuckyz |
| [copyUserURLs](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/copyUserURLs) | Adds a 'Copy User URL' option to the user context menu | D | ported | `copy-user-urls` | 1 | Desktop only: phones have no menu on people. | castdrian |
| [crashHandler](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/crashHandler) | Utility plugin for handling and possibly recovering from crashes without a restart | B | won't port |  |  | Native substitute: `crates/runtime-desktop/src/recovery.rs` | Nuckyz |
| [customCommands](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/customCommands) | Allows you to create custom slash commands / tags | A | exists, partial | `message-tags` |  | Partial: tags. Compare Vencord's command options | V, Luny |
| [customIdle](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/customIdle) | Allows you to set the time before Discord goes idle (or disable auto-idle) | D | to port |  |  | Auto-idle off through `gateway-send` (replace or drop idle presence frames). A custom delay needs [tweak] | newwares |
| [customRPC](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/customRPC) | Add a fully customisable Rich Presence (Game status) to your Discord profile | E | to port |  | 3 | [presence] sending an activity when settings change. `gateway-send` can only amend frames Discord sends | Captain, AutumnVN, nin0dev, c0nnorgg |
| [dearrow](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/dearrow) | Makes YouTube embed titles and thumbnails less sensationalist, powered by Dearrow | A | exists | `dearrow` |  | Third-party service (dearrow.ajay.app): the description warns | V |
| [decor](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/decor) | Create and use your own custom avatar decorations, or pick your favorite from the presets | C? | decide |  |  | Custom avatar decorations, otherwise bought in the Shop, through a third-party service. Your call: policy, or [profile] [rendering] | Fiery |
| [devCompanion.dev](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/devCompanion.dev) | Dev Companion Plugin | B | won't port |  |  | Vencord development tool | V |
| [directFileDownload.desktop](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/directFileDownload.desktop) | Directly download files from Discord instead of opening them in the browser | E | to port |  |  | [os] save a file to disk instead of opening the browser | I'm not playing in real life |
| [disableCallIdle](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/disableCallIdle) | Disables automatically getting kicked from a DM voice call after 3 minutes and being moved to an... | A | exists | `disable-call-idle` |  | Same behavior | Nuckyz |
| [dontRoundMyTimestamps](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/dontRoundMyTimestamps) | Always rounds relative timestamps down, so 7.6y becomes 7y instead of 8y | E | to port |  |  | [tweak] relative timestamps round down | Lexi |
| [editUsers](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/editUsers) | Customize how users appear in your Discord client | E | to port |  |  | [rendering] local name and avatar overrides everywhere, and [menus] | V |
| [experiments](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/experiments) | Enable Access to Experiments & other dev-only features in Discord! | E | to port, last |  | last | ACCOUNT RISK. [tweak] dev-only features. Last, with the risk in its description | Megumin, V, Nickyux, BanTheNons, Nuckyz |
| [expressionManager](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/expressionManager) | Clone Emotes & Stickers | E | to port |  |  | [menus] menus on emojis and stickers, and [upload] to clone them | V, Nuckyz, Amelia, sadan |
| [f8break](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/f8break) | Pause the client when you press F8 with DevTools (+ breakpoints) open | B | won't port |  |  | DevTools debugger | lewisakura |
| [fakeNitro](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/fakeNitro) | Allows you to send fake emojis/stickers, use nitro themes, and stream in nitro quality | C | won't port |  |  | Policy: unlocks paid features | ArjixWasTaken, D3SOX, V, fawn, Captain, Nuckyz, AutumnVN, sadan |
| [fakeProfileThemes](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/fakeProfileThemes) | Allows profile theming by hiding the colors in your bio thanks to invisible 3y3 encoding | C? | decide |  |  | Profile themes without Nitro (3y3 text in the bio). Your call: policy, or [profile] | Alyxia Sother, Remty |
| [favEmojiFirst](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/favEmojiFirst) | Puts your favorite emoji first in the emoji autocomplete | E | to port |  | 2 | [composer] order of the `:` autocomplete. `add-completions` adds rows but cannot reorder | Syncxv, V |
| [fixCodeblockGap](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/fixCodeblockGap) | Removes the gap between codeblocks and text below it | E | to port |  |  | [tweak] check first whether Phoenix has the gap | Grzesiek11 |
| [fixImagesQuality](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/fixImagesQuality) | Improves quality of images by loading them at their original resolution | E | to port |  | 2 | [media] image request sizes | Nuckyz, V |
| [fixSpotifyEmbeds.desktop](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/fixSpotifyEmbeds.desktop) | Fixes spotify embeds being incredibly loud by letting you customise the volume | B | won't port |  |  | Spotify iframe volume in Electron. Confirm whether Phoenix embeds Spotify | V |
| [forceOwnerCrown](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/forceOwnerCrown) | Force the owner crown next to usernames even if the server is large | E | to port |  |  | [tweak] owner crown in large servers | D3SOX, Nickyux |
| [friendInvites](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/friendInvites) | Create and manage friend invite links via slash commands (/create friend invite, /view friend... | D | ported | `friend-invites` | 3 | `/friendinvites create`, `view` and `revoke`, as a command name takes no spaces. Answers are shown only to you, as Vencord's bot messages are | afn, Dziurwa |
| [fullSearchContext](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/fullSearchContext) | Makes the message context menu in message search results have all options you'd expect | E | to port |  |  | [menus] the message menu in search results | V, Syncxv |
| [gameActivityToggle](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/gameActivityToggle) | Adds a button next to the mic and deafen button to toggle game activity | A | exists | `game-activity-toggle` |  | Missing: right click toggles Spotify activity | Nuckyz, RuukuLada |
| [gifPaste](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/gifPaste) | Makes picking a gif in the gif picker insert a link into the chatbox instead of instantly sending it | A | exists | `gif-paste` |  | Same behavior | V |
| [gifProviderSwitcher](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/gifProviderSwitcher) | Allows you to use Tenor or Giphy GIF search instead of Klipy | E | to port |  |  | [tweak] GIF search provider. Third-party service (Tenor, Giphy): warn | Lunascape, V |
| [greetStickerPicker](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/greetStickerPicker) | Allows you to use any greet sticker instead of only the random one by right-clicking the 'Wave... | E | to port |  |  | [menus] pick the greet sticker | V |
| [hideAttachments](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/hideAttachments) | Hide attachments and embeds for individual messages via hover button | D | ported | `hide-attachments` | 3 | "Hide Media" and "Show Media" rows in the message menu, where Vencord has a hover button. A hidden message is updated without its attachments, embeds, stickers and components, keeps them hidden through edits and reloaded history, and shows "Media hidden" under its text. Up to 500 hidden messages are kept on the device. It holds `http` only because putting link previews back points Discord at their links | V, c0nnorgg |
| [ignoreActivities](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/ignoreActivities) | Ignore activities from showing up on your status ONLY | D | ported | `ignore-activities` | 3 | Same filter, on the presence updates the client sends (`gateway-send`, opcode 3), so your own client still shows the activities. Vencord's per-game toggles in Registered Games need [menus]: `idsList` takes application ids, and also names for detected games without one. Desktop only | Nuckyz, Cookie |
| [iLoveSpam](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/iLoveSpam) | Do not hide messages from 'likely spammers' | D | to port |  |  | `rewrite` clears the likely-spammer flag. Check first where Phoenix reads it | botato, nyako |
| [imageFilename](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/imageFilename) | Display the file name of images & GIFs as a tooltip when hovering over them | E | to port |  |  | [media] a tooltip on images | V |
| [imageLink](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/imageLink) | Never hide image links in messages, even if it's the only content | E | to port |  |  | [tweak] keep an image link's text | Kyuuhachi, Sqaaakoi |
| [imageZoom](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/imageZoom) | Lets you zoom in to images and gifs | E | to port |  | 2 | [media] a zoom lens in the media viewer | Syncxv |
| [implicitRelationships](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/implicitRelationships) | Shows your implicit relationships in the Friends tab | E | to port |  |  | [lists] the Friends tab. Could be a page instead (`open-page`) | Dolfies |
| [ircColors](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/ircColors) | Makes username colors in chat unique, like in IRC clients | E | to port |  |  | [rendering] name colors | Grzesiek11, jamesbt365 |
| [jumpToTop](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/jumpToTop) | Adds a button to jump to the first message in a channel | E | to port |  |  | [navigation] jump to a channel's first message | Kaerion |
| [keepCurrentChannel](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/keepCurrentChannel) | Attempt to navigate to the channel you were in before switching accounts or loading Discord | E | to port |  |  | [navigation] open a channel at start | Nuckyz |
| [loadingQuotes](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/loadingQuotes) | Replace Discords loading quotes | E | to port |  |  | [tweak] loading screen text | V, KraXen72, UlyssesZhan |
| [memberCount](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/memberCount) | Shows the number of online members, total members, and users in voice channels on the server | A | exists, partial | `member-count` |  | Partial: in the server tooltip. Missing: the member list header and the voice count (`toMemberList`, `toChatList`, `voiceActivity`) | V, Commandtechno, Apexo |
| [mentionAvatars](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/mentionAvatars) | Shows user avatars and role icons inside mentions | E | to port |  |  | [rendering] avatars in mentions | V, SerStars |
| [messageClickActions](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/messageClickActions) | Hold Backspace and click to delete, double click to edit/reply | A | ported | `quick-delete`, `message-click-actions` | 1 | Double click to edit or reply is ported. Clicking while holding Backspace isn't: `quick-delete` deletes from the menu. The required modifier is Shift only. | V |
| [messageLatency](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/messageLatency) | Displays an indicator for messages that took ≥n seconds to send | A | exists | `message-latency` |  | Same behavior. Compare `latency`, `detectDiscordKotlin`, `showMillis` | arHSM |
| [messageLinkEmbeds](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/messageLinkEmbeds) | Adds a preview to messages that link another message | D | ported | `message-link-embeds` | 1 | A quote in Discord markup rather than a rich or AutoMod embed, so `automodEmbeds` and `messageBackgroundColor` aren't ported. At most three links per message, each linked message read once and kept. | sunnie, V, RyanCaoDev |
| [messageLogger](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/messageLogger) | Temporarily logs deleted and edited messages | D | ported | `message-logger` | 1 | Older versions show on a line under the message, with no overlay style and no inline edits. The log stays on this device: 500 messages by default, 1000 characters per text, and a button to clear it. An edit or delete of a message not seen arriving is held until its earlier text is read, then passed on. | rushii, V, AutumnVN, Nickyux, Kyuuhachi, sadan, f3tch |
| [moreQuickReactions](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/moreQuickReactions) | Increases the number of reactions available in the Quick React hover menu | A | exists | `more-quick-reactions` |  | Same behavior | i am me |
| [musicRichPresence](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/musicRichPresence) | Rich Presence for Last.FM/Listenbrainz | E | to port |  |  | [presence] like customRPC. Third-party service (Last.fm, ListenBrainz): warn | rini, V, angelcube, RuiNtD, blahaj.zip, archer_uwu |
| [mutedServersActivityBadge](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/mutedServersActivityBadge) | Keeps the servers activity badge visible even when server is muted | E | to port |  |  | [tweak] activity badge on muted servers | NiNoX |
| [mutualGroupDMs](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/mutualGroupDMs) | Shows mutual group dms in profiles | E | to port |  | 2 | [profile] desktop has no profile tabs (`add-profile-tab` is phones only). Data is in `stores.sql` | amia |
| [newGuildSettings](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/newGuildSettings) | Automatically mute new servers and change various other settings upon joining | A | exists | `new-guild-settings` |  | Compare Vencord's options (guild, everyone, role, events, channels) | Glitchy, Nuckyz, carince, Mopi, GabiRP |
| [noBlockedMessages](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noBlockedMessages) | Hides all blocked/ignored messages from chat completely | A | exists | `no-blocked-messages` |  | Same behavior, Ignored users included | rushii, Samu, jamesbt365 |
| [noDeepLinks.web](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noDeepLinks.web) | Disables Discord's stupid deep linking feature which tries to force you to use their Desktop App | B | won't port |  |  | Discord Web only | V |
| [noDevtoolsWarning](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noDevtoolsWarning) | Disables the 'HOLD UP' banner in the console | B | won't port |  |  | DevTools console | V |
| [noF1](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noF1) | Disables F1 help bind | A | exists | `no-f1` |  | Same behavior | Cynosphere |
| [noMaskedUrlPaste](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noMaskedUrlPaste) | Pasting a link while having text selected will not paste as masked URL | E | to port |  |  | [composer] paste over selected text | CatNoir |
| [noMiddleClickPaste](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noMiddleClickPaste) | Disable Linux middle-click paste - Linux only | E | to port |  |  | [tweak] Linux primary paste. Check first whether Phoenix pastes on middle click | Darxoon |
| [noMosaic](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noMosaic) | Removes Discord image mosaic | E | to port |  |  | [tweak] image grid layout | AutumnVN |
| [noOnboardingDelay](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noOnboardingDelay) | Skips the slow and annoying onboarding delay | E | to port |  |  | [tweak] server onboarding delay | nekohaxx |
| [noPendingCount](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noPendingCount) | Removes the ping count of incoming friend requests, message requests, and nitro offers | A | exists | `no-pending-count` |  | Compare Vencord's three counts (friends, message requests, offers) | amia |
| [noProfileThemes](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noProfileThemes) | Completely removes Nitro profile themes from everyone but yourself | A | exists | `no-profile-themes` |  | Same behavior | TheKodeToad |
| [noReplyMention](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noReplyMention) | Disables reply pings by default | A | exists | `no-reply-mention` |  | Missing: `userList`, `shouldPingListed`, `inverseShiftReply` | DustyAngel47, rae, pylix, outfoxxed |
| [noServerEmojis](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noServerEmojis) | Do not show server emojis in the autocomplete menu | E | to port |  |  | [composer] filter the `:` autocomplete | UlyssesZhan |
| [noSystemBadge.discordDesktop](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noSystemBadge.discordDesktop) | Disables the taskbar and system tray unread count badge | E | to port |  |  | [tweak] the taskbar badge. `unread_badge.rs` already patches it: probably small | rushii |
| [notificationVolume](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/notificationVolume) | Save your ears and set a separate volume for notifications and in-app sounds | A | exists | `notification-volume` |  | Same behavior | philipbry |
| [noTypingAnimation](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noTypingAnimation) | Disables the CPU-intensive typing dots animation | E | to port |  |  | [tweak] typing dots | AutumnVN |
| [noUnblockToJump](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/noUnblockToJump) | Allows you to jump to messages of blocked or ignored users and likely spammers without... | E | to port |  |  | [navigation] jump to blocked messages | rini |
| [oneko](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/oneko) | cat follow mouse (real) | E | to port |  |  | [os] a sprite over the window that follows the cursor | V, adryd |
| [onePingPerDM](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/onePingPerDM) | If unread messages are sent by a user in DMs multiple times, you'll only receive one audio ping | E | to port |  |  | [audio] which messages play a sound | ProffDea |
| [openInApp](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/openInApp) | Open links in their respective apps instead of your browser | E | to port |  |  | [os] open links in their apps | V, Chloe |
| [overrideForumDefaults](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/overrideForumDefaults) | Allows you to override default forum layout/sort order | D | to port |  |  | `rewrite` the channel's default layout and sort order in gateway events | Inbestigator |
| [pauseInvitesForever](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/pauseInvitesForever) | Brings back the option to pause invites indefinitely that stupit Discord removed | D | ported | `pause-invites-forever` | 3 | "Pause Invites Indefinitely" in a server's menu, where Vencord adds a link to Discord's pause dialog, and it asks first. The server is read again and the change sent only with all of its features, so nothing else is turned off. Permission is checked from the cache (owner, Administrator or Manage Server; Vencord checks Manage Roles) and otherwise left to Discord. Desktop only | Dolfies, amia |
| [permissionFreeWill](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/permissionFreeWill) | Disables the client-side restrictions for channel permission management | E | to port |  |  | [tweak] client checks on permission edits | lewisakura |
| [permissionsViewer](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/permissionsViewer) | View the permissions a user or channel has, and the roles of a server | D | ported | `permissions-viewer` | 1 | The menu on a person uses the server open on screen, as Ember's menus don't say where the person was right clicked. No button in the profile popout. Roles and overwrites are read with `discord.get`. Desktop only. | Nuckyz, V |
| [petpet](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/petpet) | Adds a /petpet slash command to create headpet gifs from any image | E | to port |  | 3 | [upload] the GIF. Image work runs in the plugin | V, u32 |
| [pictureInPicture](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/pictureInPicture) | Adds picture in picture to videos (next to the Download button) | E | to port |  |  | [media] video picture in picture | Lumap |
| [pinDms](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/pinDms) | Allows you to pin private channels to the top of your DM list | E | to port |  | 2 | [lists] the DM list | V, Syncxv |
| [plainFolderIcon](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/plainFolderIcon) | Dont show the small guild icons in folders | E | to port |  |  | [tweak] folder icon. `set-folder-icon` sets an image, not a plain icon | botato |
| [platformIndicators](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/platformIndicators) | Adds platform indicators (Desktop, Mobile, Web...) to users | D | ported | `platform-indicators` | 1 | No badges in profiles, and your own devices aren't marked. Each mark takes its status color, so `colorMobileIndicator` isn't needed. | kemo, sunnie, Nuckyz, V |
| [previewMessage](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/previewMessage) | Lets you preview your message before sending it | E | to port |  |  | [composer] the composer's text | Syncxv |
| [quickMention](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/quickMention) | Adds a quick mention button to the message actions bar | D | ported | `quick-mention` | 1 | A row in the message's menu rather than a button in the hover bar. It doesn't check that you may send messages in the channel. | kemo |
| [quickReply](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/quickReply) | Reply to (ctrl + up/down) and edit (ctrl + shift + up/down) messages via keybinds | E | ported | `quick-reply` | 2 | New API `ui.add-message-keys` (and `onEvent("messageKey")` for JS): Discord's own Reply and Edit run inside GPUI's key-down dispatch, with no new locator. Off by default until a client with Phoenix access has run it. Down past the newest message leaves the reply open (Escape closes it), the reply's ping follows Discord's default, and a message out of sight is not scrolled to. | fawn, V, pylix |
| [reactErrorDecoder](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/reactErrorDecoder) | Decodes React's minified error messages | B | won't port |  |  | Decodes React's minified errors. Phoenix has no React | Cynosphere, maisy |
| [readAllNotificationsButton](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/readAllNotificationsButton) | Read all server notifications with a single button click! | A | exists | `read-all` |  | Same behavior | kemo |
| [relationshipNotifier](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/relationshipNotifier) | Notifies you when a friend, group chat, or server removes you | D | ported | `relationship-notifier` | 1 | Your own leaves, unfriends and closed groups are told apart by watching the requests Discord sends for them, waiting 1.5 s for one. A notification can't open the profile, and Notices keeps it on screen instead of a bar at the top. Removals while away are checked once the cache has loaded. | nick |
| [replaceGoogleSearch](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/replaceGoogleSearch) | Replaces the Google search with different Engine(s) | E | to port |  |  | [menus] the menu on selected text | Moxxie, Ethan |
| [replyTimestamp](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/replyTimestamp) | Shows a timestamp on replied-message previews | E | to port |  | 2 | [rendering] reply previews | Kyuuhachi |
| [revealAllSpoilers](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/revealAllSpoilers) | Reveal all spoilers in a message by Ctrl-clicking a spoiler, or in the chat with Ctrl+Shift-click | E | to port |  |  | [tweak] reveal every spoiler | whqwert |
| [reverseImageSearch](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/reverseImageSearch) | Adds ImageSearch to image context menus | A | exists | `reverse-image-search` |  | From the message menu; Vencord uses the image's menu | V, Nuckyz |
| [reviewDB](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/reviewDB) | Review other users (Adds a new settings to profiles) | E | to port |  |  | [profile]. Third-party service: warn, and sign in with `discord.authorize` (OAuth2), never the token | mantikafasi, V |
| [roleColorEverywhere](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/roleColorEverywhere) | Adds the top role color anywhere possible | E | blocked |  | 2 | [rendering] name colors in mentions, voice, reactions and the typing line. Blocked: needs a hook that draws inside Discord's own elements, which only a client with Phoenix access can run, and CI stops at the access screen. Doable once the read-only probes in `docs/live-test.md` can be run on such a client. | King Fish, lewisakura, AutumnVN, Kyuuhachi, jamesbt365 |
| [secretRingTone](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/secretRingTone) | Always play the secret version of the discord ringtone (except during special ringtone events) | E | to port |  |  | [audio] the ringtone | Andrew-DLO, Fiery, RamziAH |
| [sendTimestamps](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/sendTimestamps) | Send timestamps easily via chat box button & text shortcuts | A | exists | `send-timestamps` |  | Missing: the chat bar picker button; the text shortcut is there | V, \\\\GGTyler\\\\, Grzesiek11 |
| [serverInfo](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/serverInfo) | Allows you to view info about a server | D | ported | `server-info` | 1 | One page, no tabs. The friends and blocked lists hold only members Discord has loaded, ignored users aren't listed, and the icon and banner don't open in a viewer. Desktop only. | V, Nuckyz |
| [serverListIndicators](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/serverListIndicators) | Add online friend count or server count in the server list | A | exists | `server-list-indicators` |  | Same behavior | rini |
| [shikiCodeblocks.desktop](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/shikiCodeblocks.desktop) | Brings vscode-style codeblocks into Discord, powered by Shiki | E | to port |  | 3 | [rendering] code blocks in messages | Vap0r1ze |
| [showAllMessageButtons](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/showAllMessageButtons) | Always show all message buttons no matter if you are holding the shift key or not | E | to port |  |  | [tweak] the full hover bar without Shift | Nuckyz |
| [showConnections](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/showConnections) | Show connected accounts in user popouts and the DM sidebar | E | to port |  |  | [profile]. Data from `discord.get` on the profile | TheKodeToad |
| [showHiddenChannels](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/showHiddenChannels) | Shows hidden channels | E | to port, last |  | last | ACCOUNT RISK. [lists] channels the account cannot read. Last, with the risk in its description | BigDuck, Average React Enjoyer, D3SOX, V, Nuckyz, Nickyux, rini |
| [showHiddenThings](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/showHiddenThings) | Displays various hidden & moderator-only things regardless of permissions | E | to port |  | 2 | [tweak] moderator-only details | Dolfies |
| [showMeYourName](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/showMeYourName) | Display usernames next to nicks, or no nicks at all | A | exists | `show-me-your-name` |  | Compare `mode`, `friendNicknames`, `displayNames` | rini, TheKodeToad, rae |
| [showTimeoutDuration](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/showTimeoutDuration) | Shows how much longer a user's timeout will last, either in the timeout icon tooltip or next to it | A | exists | `show-timeout-duration` |  | Same behavior. Compare `displayStyle` | V, Sqaaakoi |
| [silentMessageToggle](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/silentMessageToggle) | Adds a button to the chat bar to toggle sending a silent message | A | exists | `silent-message-toggle` |  | Compare `persistState`, `autoDisable` | Nuckyz, CatNoir |
| [silentTyping](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/silentTyping) | Hide that you are typing | A | exists | `silent-typing` |  | Missing: the chat bar button and the per-channel menu | V, rini, Im_Banana |
| [sortFriendRequests](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/sortFriendRequests) | Sorts friend requests by date of receipt | E | to port |  |  | [lists] the Friends tab order | Megumin |
| [spotifyControls](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/spotifyControls) | Adds a Spotify player above the account panel | D | to port |  | 3 | `add-user-panel` (buttons, progress) and the Spotify Web API through `http` with the token of Discord's Spotify connection | V, afn, KraXen72, Av32000, nin0dev |
| [spotifyCrack](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/spotifyCrack) | Free listen along, no auto-pausing in voice chat, and allows activity to continue playing when... | C | won't port |  |  | Policy: free Listen Along. Ember's `spotify-tweaks` keeps only the free parts, as decided | Cynosphere, Nuckyz |
| [spotifyShareCommands](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/spotifyShareCommands) | Share your current Spotify track, album or artist via slash command (/track, /album, /artist) | D | to port |  |  | Slash commands; the track from the account's Spotify activity | katlyn |
| [startupTimings](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/startupTimings) | Adds Startup Timings to the Settings menu | B | won't port |  |  | Electron startup timings | Megumin |
| [stickerPaste](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/stickerPaste) | Makes picking a sticker in the sticker picker insert it into the chatbox instead of instantly... | E | to port |  |  | [composer] put a sticker in the message box. `hook-sticker-picks` exists | Im_Banana |
| [streamerModeOnStream](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/streamerModeOnStream) | Automatically enables streamer mode when you start streaming in Discord | E | to port |  |  | [tweak] turn streamer mode on | icedmarina |
| [superReactionTweaks](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/superReactionTweaks) | Customize the limit of Super Reactions playing at once, and super react by default | A | exists, partial | `always-super` |  | Partial: super react by default. Missing: the limit of super reactions played at once [tweak] | Fiery, ant0n |
| [textReplace](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/textReplace) | Replace text in your messages | A | exists | `text-replace` |  | Same behavior | AutumnVN, TheKodeToad |
| [themeAttributes](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/themeAttributes) | Adds data attributes to various elements for theming purposes | B | won't port |  |  | DOM attributes for CSS. Ember themes target Phoenix's own elements | V, BoardTM |
| [translate](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/translate) | Translate messages with Google Translate, DeepL or Kagi | A | exists | `translate` |  | Third-party service (Google, DeepL, Kagi): the description warns. Compare the chat bar button | V, AshtonMemer, koish1 |
| [typingIndicator](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/typingIndicator) | Adds an indicator if someone is typing on a channel | A | exists, partial | `typing-indicator` |  | Partial: channel list on Windows. Missing: DMs, `includeMutedChannels`, `includeBlockedUsers`, `indicatorMode` | Nuckyz, fawn, Sqaaakoi |
| [typingTweaks](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/typingTweaks) | Show avatars and role colours in the typing indicator | E | blocked |  | 2 | [rendering] the typing line, built from `ONE_USER_TYPING` to `SEVERAL_USERS_TYPING` in the `typing-row` element. Blocked: needs a hook that draws inside Discord's own elements, which only a client with Phoenix access can run, and CI stops at the access screen. Doable once the read-only probes in `docs/live-test.md` can be run on such a client. | zt, sadan |
| [unindent](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/unindent) | Trims leading indentation from codeblocks | D | ported | `unindent` | 3 | Same behavior, on sends, edits, arriving messages and loaded history. Tabs count as four spaces | V |
| [unlockedAvatarZoom](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/unlockedAvatarZoom) | Allows you to zoom in further in the image crop tool when changing your avatar | E | to port |  |  | [tweak] avatar crop zoom | nakoyasha |
| [unsuppressEmbeds](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/unsuppressEmbeds) | Allows you to unsuppress embeds in messages | A | exists | `unsuppress-embeds` |  | Same behavior | rad, HypedDomi |
| [userMessagesPronouns](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/userMessagesPronouns) | Adds pronouns to chat user messages | D | ported | `user-messages-pronouns` | 3 | Shows pronouns only from profiles Discord already loaded, as Vencord does, and asks Discord for none. A server profile's pronouns win, from the last one loaded, since the decoration is drawn by user only. Desktop only | Tyman, TheKodeToad, V, Elvyra |
| [userVoiceShow](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/userVoiceShow) | Shows an indicator when a user is in a Voice Channel | A | exists, partial | `voice-indicator` | 1 | Partial: next to names and in the DM list. Missing: in profiles [profile] | Nuckyz, LordElias |
| [usrbg](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/usrbg) | Displays user banners from USRBG, allowing anyone to get a banner without Nitro | C? | decide |  |  | Profile banners without Nitro through a third-party service. Your call: policy, or [profile] | AutumnVN, katlyn, pylix, TheKodeToad |
| [validReply](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/validReply) | Fixes replies to messages that did not load | D | to port |  |  | Fetches replied messages that did not load, with `discord.get`. Check first whether Phoenix shows the bug | newwares |
| [validUser](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/validUser) | Fix mentions for unknown users showing up as '@unknown-user' (hover over a mention to fix it) | A | exists | `valid-user` |  | Same behavior | V, Dolfies |
| [vcDoubleClick](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/vcDoubleClick) | Join voice chats via double click instead of single click | A | exists | `double-click-voice-channel` |  | Same behavior | V, D3SOX |
| [vcNarrator](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/vcNarrator) | Announces when users join, leave, or move voice channels via narrator | E | to port |  | 3 | [audio] speech | V |
| [vencordToolbox](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/vencordToolbox) | Adds a button to the titlebar that houses Vencord quick actions | B | won't port |  |  | Native substitute: Ember's settings section | V, AutumnVN |
| [viewIcons](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/viewIcons) | Makes avatars and banners in user profiles clickable, adds View Icon/Banner/Avatar Decoration... | A | exists, partial | `view-icons` |  | Partial: copy and save in the media viewer. Missing: clickable avatars and banners, menu entries [menus] | V, TheKodeToad, Nuckyz, verticalsync. |
| [viewRaw](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/viewRaw) | Copy and view the raw content/data of any message, channel or guild | A | ported | `view-raw` | 1 | Channels and servers show the JSON the cache holds, and say so when it holds none. Those two menus are Desktop only. | King Fish, V, rad, lillith <3 |
| [voiceDownload](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/voiceDownload) | Adds a download to voice messages | D | ported | `voice-download` | 3 | A "Download Voice Message" row in the message menu, where Vencord puts a button on the player. It opens the file in the browser as Vencord does on desktop | puv |
| [voiceMessages](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/voiceMessages) | Allows you to send voice messages like on mobile | E | to port |  | 3 | [audio] microphone recording and [upload] voice messages | V, Vap0r1ze, Nickyux |
| [volumeBooster](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/volumeBooster) | Allows you to set the user and stream volume above the default maximum | E | to port |  | 3 | [audio] volume above 200% | Nuckyz, sadan |
| [webContextMenus.web](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/webContextMenus.web) | Re-adds context menus missing in the web version of Discord: Links & Images (Copy/Open... | B | won't port |  |  | Discord Web only | V |
| [webKeybinds.web](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/webKeybinds.web) | Re-adds keybinds missing in the web version of Discord | B | won't port |  |  | Discord Web only | V, Davri |
| [webPWA.browser](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/webPWA.browser) | Makes Discord installable as an App (PWA) | B | won't port |  |  | Discord Web only | ThaUnknown_ |
| [webScreenShare.browser](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/webScreenShare.browser) | Adds a screenshare options menu | B | won't port |  |  | Discord Web only. Ember has `stream-codec-selector` for the desktop | ThaUnknown_ |
| [webScreenShareFixes.web](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/webScreenShareFixes.web) | Removes 2500kbps bitrate cap on chromium and vesktop clients, enables stereo stream audio with a... | B | won't port |  |  | Discord Web only | kaitlyn, ThaUnknown_ |
| [whoReacted](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/whoReacted) | Renders the avatars of users who reacted to a message | E | blocked |  | 2 | [reactions] avatars on reactions. Blocked: needs a hook that draws inside Discord's own elements, which only a client with Phoenix access can run, and CI stops at the access screen. Doable once the read-only probes in `docs/live-test.md` can be run on such a client. | V, Kanna, newwares, paige, BioTomateDE |
| [xsOverlay](https://github.com/Vendicated/Vencord/tree/a27255465f7c/src/plugins/xsOverlay) | Forwards discord notifications to XSOverlay, for easy viewing in VR | E | to port |  |  | [os] a local socket to XSOverlay | nyako |

Ember also has plugins with no Vencord counterpart, which stay as they are: `always-super`,
`block-keywords`, `collapse-channels`, `ctrl-enter-send`, `emoji-spam`, `favorite-anything`,
`fix-embeds`, `font-changer`, `gif-names`, `gif-shuffle`, `global-badges`,
`hide-composer-buttons`, `ignore-calls`, `native-titlebar`, `no-accidental-calls`, `no-ads`,
`no-animations`, `no-telemetry`, `questify`, `scroll-speed-fix`, `send-and-forget`,
`spoiler-mode`, `spotify-tweaks` and `stream-codec-selector`.

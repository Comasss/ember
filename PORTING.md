# Porting Vencord plugins

Ember ports plugins from [Vencord](https://github.com/Vendicated/Vencord) (GPL-3.0-or-later) to Rust compiled to WebAssembly. Each port credits the original plugin and its authors by name and link, here and in its manifest, and has a harness test, a catalog entry and notes on what differs from the original.

The inventory of Vencord's plugins, sorted by how they port, comes with the first batch of ports.

## Decisions

- **Not ported:** `fakeNitro` and `spotifyCrack`, and anything else that unlocks a paid Discord or Spotify feature.
- **Kept from Sunbird:** `spotify-tweaks` keeps Spotify playing while you talk in voice and keeps its activity while you are idle. It unlocks nothing paid.
- **Kept in the host, unused:** the host APIs that could unlock Nitro features stay, since removing plugin-facing API is not allowed, but no bundled plugin may use them to unlock anything.
- **Account risk:** `showHiddenChannels` and `experiments` come last, marked as an account risk, like Ember's own Staff Unlock setting.
- **Third-party services:** a port that talks to anything other than Discord warns about it in its `warning` and never receives the token. `messageLogger` keeps what it logs on this machine only, with a size limit.

## Ported

None yet.

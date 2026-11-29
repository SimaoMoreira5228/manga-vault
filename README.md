# Manga Vault

A reader for manga and web novels. One library, any source, and your progress can follow you from your phone to your desktop if you want it to.

Nothing is bundled. You pick the sources, so the app is only as good as the plugins you add.

## Download

Grab the latest build from [Releases](https://github.com/SimaoMoreira5228/manga-vault/releases): an Android APK (arm64) and a Linux bundle, plus a Windows zip on some releases. No macOS or iOS build yet.

None of them are signed. Android will ask you to allow installs from your browser, Windows may throw a SmartScreen warning at you, and updating Android over an older install sometimes means uninstalling first.

## First run

1. Open the app and pick local mode (everything stays on your device) or sign in to your own server.
2. Go to Settings → Sources and add a plugin repository. The main one is `https://raw.githubusercontent.com/Dewn5228/manga-vault-plugins/refs/heads/main/dist/repo.json`.
3. Install a source, search for something, start reading.

## What it does

- A paged manga reader with right-to-left support, and a novel reader with font and spacing controls. Every work remembers its own settings.
- Downloads for offline reading.
- A library with categories, reading history and a feed of new chapters.
- Tracking on AniList, MyAnimeList and Kitsu.
- Novel translation through Ollama or your own API key.
- Backup import from Mihon, Tachiyomi and Suwayomi.
- Moving a work to another source when its scraper dies, with your read chapters carried over.
- CBZ files and image folders from your own disk.
- An OPDS feed, so other reader apps can browse your library.

## Want sync?

Run your own server. It keeps one library for all your devices and refreshes sources in the background. There's a web UI too. It's a Docker compose file and a few settings, and the steps are in [docs/self-hosting.md](docs/self-hosting.md).

## More

- [Self-hosting](docs/self-hosting.md) and [server configuration](docs/configuration.md)
- [Sessions and cookies](docs/sessions.md)
- [Writing plugins](docs/plugins.md)
- [Moving over from the old Manga Vault](docs/migrating.md)
- [Development and releases](docs/development.md)

Licensed under [GPL-3.0](LICENSE.md).

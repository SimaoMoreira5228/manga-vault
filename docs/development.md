# Development

## Run it locally

Two processes: the API server, and the web client talking to it through a Vite proxy.

```bash
# terminal 1 — the api server, with sources loaded from the plugins repo
PLUGINS_DIR=../manga-vault-plugins/sources \
SECRET_KEY=$(openssl rand -hex 32) \
DATA_DIR=/tmp/manga-vault-dev \
cargo run -p manga-vault-server -- api
```

```bash
# terminal 1b — the background worker (refresh jobs, session cleanup)
PLUGINS_DIR=../manga-vault-plugins/sources \
SECRET_KEY=$(openssl rand -hex 32) \
DATA_DIR=/tmp/manga-vault-dev \
cargo run -p manga-vault-server -- worker
```

```bash
# terminal 2 — the web client on http://localhost:5173
cd clients/web && pnpm install && pnpm dev
```

The server loads sources from `PLUGINS_DIR`, which defaults to `./plugins` and starts out empty, so without it every list is empty. The Lua and WASM sources live in their own repo, [manga-vault-plugins](https://github.com/Dewn5228/manga-vault-plugins). Clone it next to this one (the commands above assume `../manga-vault-plugins`).

`SECRET_KEY` encrypts tracker and translation credentials. Without it the server warns and those features return an error. The default database is SQLite, and `DATA_DIR` just keeps its files out of your checkout.

Set `MV_API_URL` if the server is not on `127.0.0.1:8080`; the Vite dev proxy defaults to that address.


## Build from source

```bash
# Server
cargo build --release

# Web UI
cd clients/web && pnpm install && pnpm build:static

# Apps (Android needs the NDK and the Rust Android targets)
cd clients/flutter && flutter build linux   # or windows, apk
```

## Checks

```bash
cargo +nightly fmt --all --check
cargo clippy --workspace --all-features --all-targets -- -D warnings
cargo nextest run --workspace --all-features
cd clients/web && pnpm check && pnpm lint
cd clients/flutter && flutter analyze --no-fatal-infos && flutter test
```

CI runs the same things on every push to `master`. `mold` is the linker on Linux, so install it locally too.

## Releases

Releases use CalVer (`2026.11.0`: year, month, then a counter that resets each month). Run the **release** workflow from the Actions tab. It runs the checks, builds the Android APK and the Linux bundle, then publishes a GitHub release. Tick **windows** to add the Windows zip too. A cold Windows build takes a long time, so let the first one finish: that run saves the Rust cache and later ones are much faster. Nothing is signed. Add `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASSWORD` as secrets if you want Android signed with a real key.

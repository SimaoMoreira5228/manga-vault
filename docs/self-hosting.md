# Hosting your own server

The apps work fine on their own. Run a server when you want your library and progress on more than one device.

## Docker (recommended)

```bash
cd deploy
cp .env.example .env      # fill in SECRET_KEY, POSTGRES_PASSWORD
docker compose up -d
```

You need Docker and PostgreSQL. The web UI is a separate static site (Cloudflare Pages or any static host), see below.

## Single binary

```bash
cargo build --release
./target/release/manga-vault api          # SQLite by default
DATABASE_URL=postgres://... ./target/release/manga-vault api
./target/release/manga-vault worker       # background refresh jobs
```


## Web UI

The web frontend is a separate static site, pointed at the server via `PUBLIC_API_URL`:

```bash
cd clients/web
pnpm install && pnpm build:cloudflare   # Cloudflare Pages (recommended)
# or
pnpm install && pnpm build:static       # any static host (nginx, Caddy, etc.)
```


Settings, sessions and cookies are covered in [configuration.md](configuration.md) and [sessions.md](sessions.md).

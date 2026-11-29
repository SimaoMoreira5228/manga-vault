# Server configuration


| Variable | Default | Purpose |
|----------|---------|---------|
| `DATABASE_URL` | `sqlite://./data/manga-vault.db` | SQLite or Postgres connection. Checked at boot: the server refuses to start on an empty value, a missing `://`, or a driver it was not built with, and each failure names the accepted forms |
| `BIND_ADDR` | `127.0.0.1:8080` | API listen address |
| `DATA_DIR` | `./data` | Local data directory (downloads, repos) |
| `SECRET_KEY` | — | Encrypts tracker/translation credentials at rest. Optional; when unset the server warns at boot that those features are disabled and they return an error. Must be 64 hex chars — the server refuses to start otherwise, and refuses a key that repeats a short pattern because that encrypts nothing. Changing it makes existing credentials undecryptable |
| `SESSION_TTL_DAYS` | `7` | Idle days before a session is rejected, and the cookie's `Max-Age` in seconds. See [Sessions and cookies](#sessions-and-cookies) |
| `SECURE_COOKIES` | `true` unless `BIND_ADDR` is loopback | Marks the session cookie `__Host-`-prefixed and `Secure`, so it cannot be set over plain HTTP or scoped to a parent domain. Set it to `false` only for plain-HTTP local development |
| `ADMIN_USERNAME` | — | Grants operator access (plugin + registration management, and resetting another account's password) |
| `REGISTRATION_MODE` | `open` | `open`, `closed`, or `invite` |
| `OLLAMA_ENDPOINT` | — | Instance-wide translation via Ollama |
| `OLLAMA_MODEL` | `qwen2.5:7b` | Model used for Ollama translation |
| `TRANSLATION_ENABLED` | `true` | Kill switch for translation |
| `PLUGINS_DIR` | `./plugins` | Where installed plugins live. Empty in a fresh clone |
| `IMAGE_CACHE_MB` | `128` | Memory tier for the proxied-image cache |
| `IMAGE_CACHE_BACKEND` | `hybrid` | `memory`, `disk`, or `hybrid` (memory L1 plus disk L2) |
| `IMAGE_DISK_CACHE_MB` | `5120` | Disk tier budget for the proxied-image cache |
| `IMAGE_CACHE_DIR` | `<DATA_DIR>/image-cache` | Disk tier location |
| `IMAGE_DISK_CACHE_TTL_SECS` | `86400` | Disk entries older than this are refetched |
| `DB_MAX_CONNECTIONS` | `5` sqlite / `25` postgres | Database pool ceiling |
| `DB_MIN_CONNECTIONS` | `1` sqlite / `2` postgres | Database pool floor |
| `DB_CONNECT_TIMEOUT_SECS` | `8` | Time to wait for a pooled connection |
| `DB_IDLE_TIMEOUT_SECS` | `600` | Idle connection lifetime in the pool |
| `DB_MAX_LIFETIME_SECS` | `3600` | Maximum connection lifetime in the pool |
| `SCHEDULER_WORKERS` | `4` | Worker concurrency (worker process) |
| `SCHEDULER_BATCH_SIZE` | `16` | Jobs claimed per poll (worker process) |
| `SCHEDULER_POLL_SECS` | `30` | Poll interval (worker process) |
| `SCHEDULER_STALE_AFTER_SECS` | `3600` | Works older than this get a refresh job |
| `SCHEDULER_STALE_BATCH_LIMIT` | `500` | Stale works scanned per poll |
| `WASM_PREWARM` | `2` | Pre-instantiated component instances kept warm per WASM source |
| `PROXY_REQUESTS_PER_MINUTE` | `240` | Per-user image proxy request budget, refilled continuously. Exhausting it returns `429` with `Retry-After` |
| `FLARESOLVERR_URL` | — | FlareSolverr for Cloudflare sources |
| `CORS_ORIGINS` | — | Comma-separated allowed origins. Setting this marks the session cookie `SameSite=None` (and forces it `Secure`) for cross-site deployments such as Cloudflare Pages. Same-origin deployments keep `SameSite=Lax` |
| `PUBLIC_API_URL` | `` | API URL for the web UI, baked in at build time (empty = same origin) |
| `REDIS_URL` | — | Job dispatch and SSE fan-out via Redis (e.g. `redis://127.0.0.1/`). Unset keeps the single-node database queue and in-process events |

Every error response carries a stable machine-readable `code` alongside the human-readable `error` string, so clients branch on the code instead of matching prose:

```json
{ "error": "username `dup` is already taken", "code": "username_taken" }
```

Codes: `not_found`, `bad_credentials`, `too_many_attempts`, `registration_closed`, `invite_required`, `invalid_invite`, `username_taken`, `conflict`, `source_unavailable`, `plugin_not_found`, `bad_plugin_artifact`, `upstream_failed`, `internal`, `bad_request`, `forbidden`, `too_many_requests`.

`GET /api/library` is cursor-paged with `?limit=` and an opaque `?after=` cursor, and each response carries `total`, `limit`, and `next_cursor` (`null` on the last page) alongside its items, so a filtered view pages independently of the full library and repeat reads never overlap or skip rows. `GET /api/me/history` and `GET /api/me/sessions` stay offset-paged with `?offset=&limit=`.
`limit` defaults to 50 and is clamped to 200. `/api/me/sessions` wraps its items in `items`.

Writes authenticated by cookie are checked against the request's `Origin`: a cross-origin `POST`/`PUT`/`DELETE`/`PATCH` is rejected with `403` unless the origin is same-host or listed in `CORS_ORIGINS`. Bearer clients (Flutter, scripts) and non-browser clients that send no `Origin` are unaffected.

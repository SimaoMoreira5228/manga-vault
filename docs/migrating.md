# Migrating from the old Manga Vault


If you have data in the old manga-vault, there's a one-shot migration binary in `tools/migrate`. It reads from your legacy MySQL **or** SQLite database and writes into a new SQLite or Postgres target. The legacy schema is identical across those backends, so only the `--from` URL changes.

```bash
# Build the tool
cargo build -p manga-vault-migrate --release

# Run the migration (legacy MySQL)
./target/release/manga-vault-migrate \
  --from mysql://user:password@localhost:3306/old_vault \
  --to 'sqlite://./manga-vault.db?mode=rwc'

# ...or a legacy SQLite vault, which is also accepted
./target/release/manga-vault-migrate \
  --from sqlite:///srv/old-vault/database.db \
  --to postgres://manga_vault@localhost/manga_vault
```

What it migrates:

- **Works** — manga and novels into a unified table, deduplicated by remote URL
- **Chapters** — image and novel chapters sorted by original date, duplicate URLs collapsed
- **Library entries** — favorites with category assignments carried over
- **Reading progress** — which chapters each user has read, duplicates collapsed
- **Users and categories** — carried over with new UUIDs

After migration, the tool prints a verification table comparing row counts between the legacy and new databases. If counts don't match, the legacy database should be kept as a cold backup and investigated before retiring it.

The SQLite and MySQL paths both have integration tests. The MySQL one needs a live server, so it only runs when you point it at one — it creates and drops its own `migrate_probe` database:

```bash
docker run -d --name legacy-mysql -p 127.0.0.1:3307:3306 \
  -e MYSQL_ROOT_PASSWORD=probe mysql:8

MV_MYSQL_URL=mysql://root:probe@127.0.0.1:3307/ cargo test -p manga-vault-migrate
```

Example output:

```text
entity                 legacy        new
works                       432         432  ok
chapters                  12847       12847  ok
library_entries             312         312  ok
reading_progress           8102        8102  ok
users                         3           3  ok
```


The legacy source must be MySQL or SQLite. The target can be either SQLite or Postgres, use Postgres if you plan to run the new server in hosted mode.

A SQLite target URL needs `?mode=rwc` so the file is created if it does not exist yet — without it the tool aborts with `unable to open database file`. All schema migrations for the target run automatically before any row is copied.

Every legacy `scraper` value is slugified and seeded as a `sources` row before the works reference it, which is how the legacy scraper-name string becomes a `sources.id`.

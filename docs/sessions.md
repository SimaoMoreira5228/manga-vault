# Sessions and cookies


Sessions are opaque server-side rows in the `sessions` table: a random UUID token, the owning user, an optional device label, `created_at`, and `last_seen_at`. Nothing is encoded or signed into the token — the client echoes it back and the server looks it up. That is the whole revocation story: delete the row and the session is dead on the next request, with no token expiry to wait out.

### The two windows

There is one server-side window and one browser-side window, and they are not the same thing.

| Window | Value | Behaviour |
|--------|-------|-----------|
| Idle | `SESSION_TTL_DAYS` (default `7` days) | Sliding. Every authenticated request calls `touch_session`, so an active session never expires. An idle one past the window is rejected with `401 bad_credentials` **and its row is deleted on contact**. |
| Cookie `Max-Age` | the same `SESSION_TTL_DAYS`, in seconds (default `604800`) | Fixed at the moment of login or registration. It is **not** re-issued on ordinary requests. |

The consequence is the part worth knowing: `Max-Age` is a hard ceiling measured from login, while the idle window slides. A user who stays active for longer than `SESSION_TTL_DAYS` in a single browser session is signed out by the browser dropping the cookie, even though the server would still have accepted the token. Re-authenticating issues a fresh cookie. To make long-lived logins practical, raise `SESSION_TTL_DAYS` rather than relying on activity to extend the cookie.

`sessions.created_at` is stored but never used for expiry — there is no absolute maximum session lifetime independent of idle time.

### Cookie attributes

The name and attributes are derived from two settings, and one of them overrides the other:

| Setting | Cookie name | `SameSite` | `Secure` |
|---------|-------------|------------|----------|
| `SECURE_COOKIES=false`, no `CORS_ORIGINS` | `session_token` | `Lax` | no |
| `SECURE_COOKIES=true`, no `CORS_ORIGINS` | `__Host-session_token` | `Lax` | yes |
| `CORS_ORIGINS` set (any `SECURE_COOKIES`) | `__Host-session_token` | `None` | yes |

Every cookie in every row above carries `Path=/` and `HttpOnly`, and never a `Domain` attribute.

- **`SECURE_COOKIES`** decides the `__Host-` prefix. It defaults to `true` unless `BIND_ADDR` starts with `127.`, so a loopback dev server gets plain-HTTP cookies and anything network-reachable gets the prefix. Browsers reject `__Host-` cookies that arrive over plain HTTP or that carry a `Domain`, which is why the prefix is dropped rather than sent-and-ignored during local development. It also adds `Secure`, because browsers reject a `__Host-` cookie that arrives without it — set it to `false` only for plain-HTTP local work.
- **`CORS_ORIGINS`** decides `SameSite`, because a cross-site web deployment (Cloudflare Pages against a separate API host) needs `None` or the browser drops the cookie on every request. Setting it *forces* `Secure` and the `__Host-` prefix regardless of `SECURE_COOKIES`, since browsers reject `SameSite=None` without `Secure`. Same-origin deployments keep `Lax`, which is why `SECURE_COOKIES=true` alone still yields `SameSite=Lax`.

Clearing a cookie (logout, logout-everywhere) re-sends it with the same name and attributes and `Max-Age=0`.

### What else touches the session

- `GET /api/me/sessions` only lists sessions inside the idle window, and flags the caller's own token with `"current": true`.
- Logging in or registering purges that user's already-expired rows first.
- A background task enqueues a daily `CleanupExpiredData` job, which purges every expired session row regardless of owner.
- `DELETE /api/me/sessions` revokes every session including the caller's own, and clears the cookie — so a stolen token is evicted rather than left alive until its window closes.
- `POST /api/me/password` revokes every session except the caller's.

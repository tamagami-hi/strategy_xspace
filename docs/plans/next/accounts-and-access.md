# Accounts and access: a plan

**Status: decided 2026-10-29 (PRJ-4, ACC-1 to ACC-4, the market data library's FEED-2); the mechanisms below are the planning agent's build choices. Open: row 21 (sharing) and row 22 (Python code from outsiders), each built with its conservative reading. Nothing is built.** The names follow [architecture.md](architecture.md); the tables are in [data-model.md](data-model.md) §2, the routes in [http-api.md](http-api.md), the pages in [dashboard.md](dashboard.md).

## 1. Two layers, and why

| Layer | Who it lets in | What it proves | Where it is checked |
| --- | --- | --- | --- |
| **Cloudflare Access** (Google) | only the team's Google emails, by the Access application's policy | that a person controls one of those Google accounts | at Cloudflare's edge, then again in `ssp-app` (the JWT) |
| **The app's own login** (username + password) | only accounts the admin created (ACC-2) | that the person also knows the account's password, and *which* account they are | in `ssp-app` |

Access alone would admit any allowed email to any account; the app's login alone would expose the login page to the internet. Together a leaked password is useless without the bound Google account, and a borrowed Google session is useless without the password (ACC-1). The second layer is also what survives when the product opens to a wider audience (PRJ-4): Access can then be relaxed per application without rewriting the accounts.

**The feed** is a third, separate door for applications rather than people: Access with a service token, verified by `ssp-feed` (§6).

## 2. The sign-in flow

1. **The browser asks for `https://strategyspace.beonedge.in/`.** Cloudflare Access has no session for it and redirects to Google; after sign-in Access sets its `CF_Authorization` cookie for the host (its session length is the Access application's setting, 24 h as for the broker login) and forwards the request through the tunnel with the header `Cf-Access-Jwt-Assertion`.
2. **The host nginx** (`edge/nginx-strategy-space.conf`) admits only connections whose real peer is `127.0.0.1` or `::1` (cloudflared on the same box), exactly as env_home's site does, so no LAN client or port forward can forge the header. It proxies `/api/feed/` to `127.0.0.1:47451` and everything else to `127.0.0.1:47450`.
3. **`ssp-app` verifies the Access JWT on every request**, before routing, in its `auth` module:
   - the signing keys come from `https://<team>.cloudflareaccess.com/cdn-cgi/access/certs` (`SSP_ACCESS_TEAM_DOMAIN`), cached and refetched when a token names an unknown `kid`, at most once a minute;
   - the signature is RS256 against the key named by `kid`; `aud` must contain `SSP_ACCESS_AUD`; `iss` must equal `SSP_ACCESS_TEAM_DOMAIN`; `exp` must be in the future and `nbf`/`iat` not, with 60 s of leeway;
   - the `email` claim is lower-cased and kept for the request as the **Access email**.

   A missing or invalid JWT is answered `401 access_required` with no body detail, and nothing else runs. `SSP_REQUIRE_ACCESS` (already in the `.env.example`) may be `false` only for local development; the image refuses to start with it `false` unless `SSP_HTTP_ADDR` is a loopback address.
4. **No app session yet:** the dashboard shows the login page (`/login`). The user types a username and a password; `POST /api/v1/auth/login` checks, in this order, without revealing which failed:
   - the rate limits (§5) are not exceeded;
   - an account with that username exists and is active;
   - the password matches its Argon2id hash;
   - the account's bound email equals the request's Access email.

   Any failure answers `401 invalid_credentials`, the same body and the same timing (the hash is verified against a dummy hash when the username is unknown). Success creates a server-side session (§5) and sets the `ssp_session` cookie.
5. **Every later request** carries both the Access JWT and the `ssp_session` cookie. `ssp-app` loads the session, checks it has not expired and was not revoked, loads the account, checks it is still active, and **checks again that the account's bound email equals this request's Access email.** A mismatch revokes the session and answers `401 identity_mismatch`; the dashboard sends the user to `/login` with a message naming the Google account they are signed in as.
6. **Sign-out** (`POST /api/v1/auth/logout`) revokes the session. It does not sign out of Access; the page says so and links to `https://<team>.cloudflareaccess.com/cdn-cgi/access/logout`.

**When one layer expires before the other:**

| Case | What happens |
| --- | --- |
| Access session expires, app session still valid | Cloudflare redirects to Google before the request reaches the app. After Google, the app session is still valid and the user lands where they were, without the app login, provided the same email signs in. |
| App session expires (7 days, `SSP_SESSION_DAYS`) while Access is valid | `401 session_expired`; the dashboard shows the login page. |
| The person signs in to Google as another allowed email | The bound-email check fails (step 5): the session is revoked, the login page names the other email. |
| The admin disables an account | Its sessions are revoked at once; the next request answers `401 account_disabled`. |
| The admin changes an account's bound email | Its sessions are revoked. |

Server-sent event streams (replays, job progress) are checked the same way when they open, and closed by the server when the session is revoked or expires.

## 3. Roles and per-user isolation

**Two roles:** `admin` and `user`. The admin is an account like any other plus the admin routes and pages (§4); there is exactly one admin, the seeded one (ACC-3), and the admin pages cannot create another.

**Every user-owned row carries `owner_id`** (strategies, strategy versions, runs, jobs, sweeps, trials, analyses, replay sessions), and so does every file path (`/app/data/users/<user_id>/…`, [data-model.md](data-model.md) §3). Isolation is enforced in one place: the `db` module's repository functions take the session's user id as a required argument and always filter by it; no handler builds its own query. A row that exists but belongs to someone else answers `404 not_found`, never `403`, so ids cannot be probed. File reads resolve the path from the database row, never from a request parameter.

**Row 21's conservative reading is built:** nothing a user makes can be seen by another user, and nothing can be shared. **The admin sees usage, not content:** each user's storage, run and job counts, running jobs (with their names) and sign-ins, but not their strategies' contents, results or Python sources. The admin can cancel any job (to protect the box) without reading it.

**Market data is shared:** the archive, the store, the registry and the candles are read by everyone; nothing about them is per-user.

**Python code** runs only for accounts the admin created (row 22's conservative reading); the subscription product does not open until row 22 is answered.

## 4. The admin

**Seeding (ACC-3).** At start, `ssp-app` looks for an account with role `admin`:

- **None exists:** it requires `SSP_ADMIN_USERNAME`, `SSP_ADMIN_PASSWORD` and `SSP_ADMIN_EMAIL`, refuses to start if any is missing or the password is shorter than the minimum (§5), and creates the admin with the Argon2id hash of the password and the bound email. It logs `admin account seeded` (never the values).
- **One exists:** the three variables are ignored, and a changed `SSP_ADMIN_PASSWORD` changes nothing. The log says `admin exists; SSP_ADMIN_* ignored` once, so the operator may remove the password from the `.env` after the first start (RULES.md rule 3: the `.env` stays the operator's).
- **Resetting** is deliberate, on the VPS: `docker exec -it ssp-app ssp-app admin reset-password` prompts for a new password twice on the terminal (never an argument, never the environment), revokes every admin session and writes an audit event. `ssp-app admin set-email <email>` rebinds the admin's email the same way. These are subcommands of the same binary, documented in `APP_GUIDE.md`.

**The admin pages** ([dashboard.md](dashboard.md) §11):

| Page | Does | Writes an audit event |
| --- | --- | --- |
| **Users** | create (username, bound email, a first password shown once), disable and enable, reset a password (a new one shown once; the user must change it at next login), rebind the email, see sign-ins | every action |
| **Storage** | the replay store's size and budget (CACHE-3, changeable; eviction runs when lowered), days stored, the next nightly transcode, per-user storage, `/app/data` and `/srv/backup` free space | budget changes |
| **Lot sizes and charges** | the date-effective tables of SIM-4, each row with its source and a **verified** flag; seeded rows arrive unverified from [the researched values](../reference/indian-market-costs-and-contracts.md); a run that used an unverified row says so in its results | every edit and every verification |
| **Jobs** | every user's queued and running jobs (name, owner, kind, progress, started), cancel | cancellations |
| **Market data** | the registry's size and last rebuild check, the archive's days per source, the store's days and their state, candle availability (row 18) | rebuild requests |

## 5. Passwords and sessions

| Item | Choice |
| --- | --- |
| Hash | Argon2id (the `argon2` crate), m = 19 MiB, t = 2, p = 1 (OWASP's minimum profile), a 16-byte random salt, PHC string stored; parameters upgraded on the next successful login if raised |
| Password rule | at least 12 characters, at most 256; no composition rules; refused if equal to the username or the email's local part |
| First password | set by the admin and shown once; the account is flagged `must_change_password`, and every route but `auth/change-password` and `auth/logout` answers `403 password_change_required` until it is changed |
| Sessions | a `sessions` row: id (256 random bits, only its SHA-256 stored), user, created, last seen, expires (created + `SSP_SESSION_DAYS`, 7), the Access email at creation, user agent, address; revoked on logout, disable, email change, password change (all of the user's other sessions) |
| Cookie | `ssp_session`, `HttpOnly; Secure; SameSite=Strict; Path=/`, no `Domain`, `Max-Age` = the session's remaining life |
| CSRF | every state-changing request (`POST`, `PUT`, `PATCH`, `DELETE`) must carry `X-SSP-CSRF` equal to the session's CSRF token (returned by `auth/me`, rotated with the session); `SameSite=Strict` is the first line, the header the second |
| Login limits | per username: 5 failures in 15 min lock it for 15 min; per address (`CF-Connecting-IP` from nginx): 20 failures in 15 min block for 15 min; both answer the same `401 invalid_credentials` (a locked account is not revealed) and are counted in Postgres, so a restart does not reset them |
| Audit | `audit_events`: sign-in success and failure (username tried, Access email, address), logout, password change, every admin action, every admin CLI subcommand; kept 1 year (`SSP_AUDIT_DAYS`); never a password, a hash, a token or a cookie in any row or log (RULES.md rule 3's spirit) |

## 6. The feed's service tokens (ACC-4, FEED-2)

- **Its own Access application** on `strategyspace.beonedge.in/api/feed` with a **Service Auth** policy. Access matches the most specific path first, so the dashboard's Google policy does not apply to `/api/feed`, and the feed's policy does not admit people.
- **One service token per consuming application,** created in Zero Trust → Access controls → Service credentials when that application is connected, named after it (e.g. `feed-chart-console`), added to the policy by name (not "any service token"), revoked when the application is retired. Cloudflare shows the secret once; it goes into the consumer's own configuration, never into this repository or this stack's `.env`.
- **The consumer sends** `CF-Access-Client-Id` and `CF-Access-Client-Secret`; Cloudflare checks them and forwards the request with a `Cf-Access-Jwt-Assertion` whose `aud` is the feed application's and whose `common_name` is the token's client id.
- **`ssp-feed` verifies that JWT** exactly as §2 step 3 (same team keys), with `SSP_FEED_ACCESS_AUD` as the audience, and requires a non-empty `common_name`. It logs the `common_name` per request (not the secret, which it never sees) so each consumer's use is visible. It has no sessions and no cookies.
- **`ssp-app` refuses feed tokens:** a JWT whose `aud` is the feed's is rejected by the app's audience check, so a service token cannot reach the dashboard's API.

## 7. What the operator does by hand in Cloudflare

These steps belong in [the deployment manual](../../manual/containers-and-deployment.md), which the build updates; they need the operator's Cloudflare account and no sudo:

1. **The dashboard's Access application** (`strategyspace.beonedge.in`, whole host): its policy admits the operator's email and the teammate's Google email (extending the reusable **only me** policy, or a new **strategy-space team** policy), Google only, instant authentication on. Copy its *Application Audience (AUD) Tag* to `SSP_ACCESS_AUD`.
2. **The feed's Access application** (`strategyspace.beonedge.in/api/feed`): a **Service Auth** policy naming each consumer's token. Copy its AUD tag to `SSP_FEED_ACCESS_AUD`.
3. **`SSP_ACCESS_TEAM_DOMAIN`** is `https://<team>.cloudflareaccess.com`, the same team as the broker login's.
4. **Checked from outside before the first deploy:** `/` redirects to Google; `/api/feed/v1/days` without a token gets 403 from Cloudflare; with a valid token it reaches nginx (502 until deployed).

## 8. Tests that must exist

In `tests/app/auth/` and `tests/feed/auth/` (RULES.md rule 12), each guard watched failing with its fix undone:

- **JWT:** a valid token passes; each of a wrong signature, an unknown `kid`, a wrong `aud`, a wrong `iss`, an expired `exp`, a future `nbf` and a missing `email` is refused; the feed's token is refused by the app and the app's by the feed; keys are refetched on an unknown `kid` and not more than once a minute.
- **Login:** the four failure causes give byte-identical responses; the dummy-hash path runs for unknown usernames; the per-username and per-address locks trigger at 5 and 20 failures and lift after 15 minutes (the clock injected).
- **Bound email:** a session used with another Access email is revoked and answers `identity_mismatch`; an email change and a disable revoke every session.
- **Sessions:** only the hash is stored; expiry at 7 days; `must_change_password` blocks every other route.
- **CSRF:** a state-changing request without the header, or with another session's token, answers `403 csrf`.
- **Isolation:** for every user-owned resource kind, user B reading, listing, changing or deleting user A's row gets `404` (one table-driven test over every route of [http-api.md](http-api.md)); the admin's usage routes return counts and sizes but no strategy content.
- **Seeding:** first start seeds; a second start with a changed password changes nothing; a missing variable on first start refuses to start; `admin reset-password` revokes admin sessions and writes an audit event.
- **Audit:** no row and no log line contains a password, a hash, a session token or a JWT (a test scans them after a scripted session).

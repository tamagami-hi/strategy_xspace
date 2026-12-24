# Accounts and access: a plan

**Status: built, and moved here from `plans/next/` at Stage B's close on 2026-11-05: A6 (`12310c2` to `a965216`), B9 (`6faee56` to `13261c1`, with its review's `fa6ff2c` and `231055a`), the feed's service tokens in B10 (`e13e550`, `2a7541b`) and the admin's pages in B8 (`750d072`, `e3224bc`, `174b91f`). §7's Cloudflare steps are the operator's and wait for the first deploy and the first consuming application; the market page's candle availability reads no until C1. Decided 2026-10-29 (PRJ-4, ACC-1 to ACC-5, the market data library's FEED-2, the engine's ENG-2 and ENG-8); the mechanisms below are the planning agent's build choices. No question row is open for this plan. Built in A6 (2026-10-31, the `product` track, [the build log](../../plans/build-log.md) A6): §2's sign-in flow (`ssp-core::access` and the development sign-in), §3's roles and isolation with results shared read-only, §4's admin (seeded from the `.env`, accounts created with a one-time password, `admin reset-password` and `admin set-email`) and §5's passwords and sessions. **ACC-1 as replaced on 2026-11-22 is built in D1 (`d14a2a5`):** everyone comes through the company's one Access account, accounts are told apart by user id and password alone, no account holds an email, and `admin set-email` is gone. The feed's service tokens (§6) are built in B10 (to 2026-11-04, the `data` track, [the market data build log](../../records/buildlog.json) B10). B9 (2026-11-04, the `product` track, [the build log](../../plans/build-log.md) B9) built the admin in full (§4's routes; their pages are B8's), strategy copies, the rate limits and quotas, the audit log, and §8's isolation and CSRF tests over every route. ACC-7 is built in D57 (2026-12-02, the `sharepage` track, `b0331e9` and the dashboard after it): §3's directory of users, notifications and the admin's view and stop of every share.** The names follow [architecture.md](../../plans/next/architecture.md); the tables are in [data-model.md](../../plans/next/data-model.md) §2, the routes in [http-api.md](../../plans/next/http-api.md), the pages in [dashboard.md](../../plans/next/dashboard.md).

## 1. Two layers, and why

| Layer | Who it lets in | What it proves | Where it is checked |
| --- | --- | --- | --- |
| **Cloudflare Access** (Google) | only the company's one Google account, by the Access application's policy (ACC-1) | that the request came through that account | at Cloudflare's edge, then again in `ssp-app` (the JWT) |
| **The app's own login** (username + password) | only accounts the admin created (ACC-2) | that the person also knows the account's password, and *which* account they are | in `ssp-app` |

Access alone would admit anyone at the company account to every account; the app's login alone would expose the login page to the internet. Together a leaked password is useless without the company's Google session, and that session is useless without an account's password (ACC-1). Everyone comes through the same Access account, so the app tells people apart by their user id and password alone: no account holds an email, and the Access email is never compared with an account. The second layer is also what survives when the product opens to a wider audience (PRJ-4): Access can then be relaxed per application without rewriting the accounts.

**The feed** is a third, separate door for applications rather than people: Access with a service token, verified by `ssp-feed` (§6).

## 2. The sign-in flow

1. **The browser asks for `https://strategyspace.beonedge.in/`.** Cloudflare Access has no session for it and redirects to Google; after sign-in Access sets its `CF_Authorization` cookie for the host (its session length is the Access application's setting, 24 h as for the broker login) and forwards the request through the tunnel with the header `Cf-Access-Jwt-Assertion`.
2. **The host nginx** (`edge/nginx-strategy-space.conf`) admits only connections whose real peer is `127.0.0.1` or `::1` (cloudflared on the same box), exactly as env_home's site does, so no LAN client or port forward can forge the header. It proxies `/api/feed/` to `127.0.0.1:47451` and everything else to `127.0.0.1:47450`.
3. **`ssp-app` verifies the Access JWT on every request**, before routing, in its `auth` module:
   - the signing keys come from `https://<team>.cloudflareaccess.com/cdn-cgi/access/certs` (`SSP_ACCESS_TEAM_DOMAIN`), cached and refetched when a token names an unknown `kid`, at most once a minute;
   - the signature is RS256 against the key named by `kid`; `aud` must contain `SSP_ACCESS_AUD`; `iss` must equal `SSP_ACCESS_TEAM_DOMAIN`; `exp` must be in the future and `nbf`/`iat` not, with 60 s of leeway;
   - the `email` claim is lower-cased and kept for the request as the **Access email**.

   A missing or invalid JWT is answered `401 access_required` with no body detail, and nothing else runs. `SSP_REQUIRE_ACCESS` (already in the `.env.example`) may be `false` only for local development and tests; the image refuses to start with it `false` unless `SSP_HTTP_ADDR` is a loopback address.

   **Signing in without Cloudflare (local development and tests only).** With `SSP_REQUIRE_ACCESS=false` and a loopback `SSP_HTTP_ADDR`, `ssp-app` takes the Access email from `SSP_DEV_ACCESS_EMAIL` for every request instead of a JWT, and the rest of the flow (the login, sessions, CSRF) runs unchanged; it logs `development sign-in as <email>` at start. With Access required, or on any other address, the variable is ignored and its presence logged once as ignored. The Playwright journeys and the integration tests sign in this way; the JWT checks have their own tests with a test key pair (§8).
4. **No app session yet:** the dashboard shows the login page (`/login`). The user types a username and a password; `POST /api/v1/auth/login` checks, in this order, without revealing which failed:
   - the rate limits (§5) are not exceeded;
   - an account with that username exists and is active;
   - the password matches its Argon2id hash.

   Any failure answers `401 invalid_credentials`, the same body and the same timing (the hash is verified against a dummy hash when the username is unknown). Success creates a server-side session (§5) and sets the `ssp_session` cookie.
5. **Every later request** carries both the Access JWT and the `ssp_session` cookie. `ssp-app` loads the session, checks it has not expired and was not revoked, loads the account, and checks it is still active. The request's Access email is kept for the audit log (§5) and compared with nothing.
6. **Sign-out** (`POST /api/v1/auth/logout`) revokes the session. It does not sign out of Access; the page says so and links to `https://<team>.cloudflareaccess.com/cdn-cgi/access/logout`.

**When one layer expires before the other:**

| Case | What happens |
| --- | --- |
| Access session expires, app session still valid | Cloudflare redirects to Google before the request reaches the app. After Google, the app session is still valid and the user lands where they were, without the app login. |
| App session expires (7 days, `SSP_SESSION_DAYS`) while Access is valid | `401 session_expired`; the dashboard shows the login page. |
| The admin disables an account | Its sessions are revoked at once; the next request answers `401 account_disabled`. |

Server-sent event streams (replays, job progress) are checked the same way when they open, and closed by the server when the session is revoked or expires.

## 3. Roles and per-user isolation

**Two roles:** `admin` and `user`. The admin is an account like any other plus the admin routes and pages (§4); there is exactly one admin, the seeded one (ACC-3), and the admin pages cannot create another.

**Every user-owned row carries `owner_id`** (strategies, strategy versions, runs and trial runs, adjustments, jobs other than the system jobs, sweeps, hold-outs, the trial ledger, analyses, shares, replay sessions), and so does every file path (`/app/data/users/<user_id>/…`, [data-model.md](../../plans/next/data-model.md) §3). Isolation is enforced in one place: the `db` module's repository functions take the caller as a required argument and filter by it; no handler builds its own query. A row the caller may not read answers `404 not_found`, never `403`, so ids cannot be probed. File reads resolve the path from the database row, never from a request parameter.

**Sharing (ACC-5) is the only way across, and it is read-only:**

| Who | May read | May change |
| --- | --- | --- |
| **the owner** | everything they own | everything they own |
| **a grantee** of a shared run | that run whole: its results, its adjustments and their analyses, the strategy's name; not the strategy's document (a copy is the way to give that) | nothing of it; they may apply no adjustment and see no other run |
| **the receiver of a copy** | the new strategy, which is theirs | it, as its owner; the source is untouched and they gain no access to it |
| **the admin** | every user's strategies, versions, runs, adjustments, analyses, sweeps and hold-outs, read-only, besides usage; every share and copy given between users (ACC-7) | nothing of another user's (every write route answers `404` to the admin for another's row); the admin may still cancel any job, to protect the box, and stop any run's share (ACC-7) |

The repository functions encode the table: a read takes the caller and passes if the caller owns the row, holds a share of it (runs and what hangs off them only) or is the admin; a write passes only for the owner. **The admin's reading is audited:** opening another user's strategy, run or analysis writes an audit event naming whose. **Sharing is explicit and revocable (ACC-5, ACC-7):** the owner picks the users from the directory of active accounts (`GET /users/directory`, never the owner, so no username is typed), one or several at once, from the Share page or the run's own Share; sees every share and every copy they gave (`GET /shares/given`) and withdraws a run's share at any time; deleting a run removes its shares. **Each receiver is told in the app** (ACC-7): a share, a copy and a stopped share each write, in their own transaction, a notification to the owner and the receiver but the one who acted, read through the bell (`GET /notifications`, marked read by its reader alone); in-app only, as no account holds an email (ACC-1). **The admin** sees every share and copy between all users, by user, and may stop any run's share, which tells its owner and its receiver; a copy given stays its receiver's, and the admin neither shares nor copies another user's work. Every share, copy and stop, the admin's included, is an audit event naming owner and receiver. Before the subscription product opens, its terms must tell users that the admin can read their strategies and results (ACC-5).

**Market data is shared:** the archive, the store, the registry and the candles are read by everyone; nothing about them is per-user.

**No user runs code** (the engine's ENG-2, PY-1): strategies are builder documents, and the worker runs only the project's own analyses on stored results. Opening the product to a wider audience needs no code sandbox.

## 4. The admin

**Seeding (ACC-3).** At start, `ssp-app` looks for an account with role `admin`:

- **None exists:** it requires `SSP_ADMIN_USERNAME` and `SSP_ADMIN_PASSWORD`, refuses to start if either is missing or the password breaks the rule (§5), and creates the admin with the Argon2id hash of the password. An `SSP_ADMIN_EMAIL` left in the `.env` is not read. It logs `admin account seeded` (never the values).
- **One exists:** both variables are ignored, and a changed `SSP_ADMIN_PASSWORD` changes nothing. The log says `admin exists; SSP_ADMIN_* ignored` once, so the operator may remove the password from the `.env` after the first start (RULES.md rule 3: the `.env` stays the operator's).
- **Resetting** is deliberate, on the VPS: `docker exec -it ssp-app ssp-app admin reset-password` prompts for a new password twice on the terminal (never an argument, never the environment), revokes every admin session and writes an audit event. It is the only `admin` subcommand of the same binary, of the same binary, documented in `APP_GUIDE.md`.

**The admin pages** ([dashboard.md](../../plans/next/dashboard.md) §11):

| Page | Does | Writes an audit event |
| --- | --- | --- |
| **Users** | create (a username and a first password shown once), disable and enable, reset a password (a new one shown once; the user must change it at next login), set a storage quota, see sign-ins | every action |
| **Storage** | the replay store's size and budget (CACHE-3, changeable; eviction runs when lowered), days stored, the next nightly transcode, per-user storage, `/app/data` and `/srv/backup` free space | budget changes |
| **Lot sizes, charges and brokerage** | the date-effective tables of SIM-4 and the brokerage plans, each row with its source and a **verified** flag; seeded rows arrive unverified from [the researched values](../../plans/reference/indian-market-costs-and-contracts.md) ([data-model](../../plans/next/data-model.md) §2, seeds); stock lots imported from NSE's `fo_mktlots.csv`; a run that used an unverified row says so in its results | every edit, import and verification |
| **Jobs** | every user's queued and running jobs (name, owner, kind, progress, started), cancel | cancellations |
| **Market data** | the registry's size and last rebuild check, the archive's days per source, the store's days and their state, candle availability (BAR-4) | rebuild requests |
| **Risk-free rate** | the RBI repo rate in percent from a date (ENG-8), its history and who entered each; a reminder on every admin page when the newest entry is more than 7 days old; nothing fetches it | every entry and correction |
| **Exchange holidays** | the dates the market-hours hold (PRJ-6), when the admin has it on, treats as non-trading; empty then means every weekday is held | every entry and removal |
| **Market events** | the event calendar (budgets, policy days, elections, results) the analytics break results down by | every entry and removal |
| **A user's work** | the user's strategies and runs, opened read-only (ACC-5) | every opening |

## 5. Passwords and sessions

| Item | Choice |
| --- | --- |
| Hash | Argon2id (the `argon2` crate), m = 19 MiB, t = 2, p = 1 (OWASP's minimum profile), a 16-byte random salt, PHC string stored; parameters upgraded on the next successful login if raised |
| Password rule | at least 12 characters, at most 256; no composition rules; refused if equal to the username |
| First password | set by the admin and shown once; the account is flagged `must_change_password`, and every route but `auth/change-password` and `auth/logout` answers `403 password_change_required` until it is changed |
| Sessions | a `sessions` row: id (256 random bits, only its SHA-256 stored), its CSRF token (256 random bits, stored as is, since `auth/me` returns it; alone it opens nothing), user, created, last seen, expires (created + `SSP_SESSION_DAYS`, 7), the Access email at creation, user agent, address; revoked on logout, disable, password change (all of the user's other sessions) |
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

## 6b. Claude's service tokens (E28)

Claude reaches `ssp-app`'s MCP server at `POST /api/mcp` through a door of its own, read-only ([http-api](../../plans/next/http-api.md) §1; the users' manual is [claude.md](../../manual/claude.md)).

- **Its own Access application** on `strategyspace.beonedge.in/api/mcp`, one policy with the action **Service Auth** naming each connection's token. Its AUD tag is `SSP_MCP_ACCESS_AUD`; the app refuses to start when it equals `SSP_ACCESS_AUD`, and with it empty `/api/mcp` refuses everyone.
- **One service token per connection,** made by the operator in Cloudflare (Service credentials) and registered by the admin on the Claude connections page by its Client ID, for one user (`mcp_clients`, [data-model](../../plans/next/data-model.md) §2). The secret goes straight to where Claude reads it; the app never stores it, and refuses a value pasted as a Client ID that looks like one.
- **`ssp-app` verifies the JWT** in `Cf-Access-Jwt-Assertion` as §2 step 3, with the MCP audience, and takes the Client ID from its `common_name`. With Access off (loopback only, §2), it takes the Client ID from the `CF-Access-Client-Id` header unchecked, so on the test stack a registered Client ID alone opens the door to anyone with a login on the box.
- **Then, in order:** the admin's switch `mcp_enabled` (`403 mcp_off`), a live row with that Client ID (`403 mcp_unknown_client`), its user active (`401 account_disabled`) and past the first password (`403 password_change_required`).
- **It acts as the row's user with the role `user`,** whatever the account's role: a connection of the admin's account reads that account's own work and what was shared with it, never another user's, and writes no `admin_opened` event. Its session is in no table, so no job can start through it. `access_email` reads `mcp:<name>`, so the audit log says which connection acted; every tool call but one refused as `busy` is an `mcp_called` event, a refused connection an `mcp_refused` event at most once an hour for each reason (PRJ-26), and adding and revoking a connection are `mcp_client_added` and `mcp_client_revoked`.
- **Nothing secret is logged or passed on:** the middleware removes `Authorization`, `CF-Access-Client-Id` and `CF-Access-Client-Secret` from the request once it has read them; the JWT is never logged.
- **The doors refuse each other:** a person's JWT has the dashboard's audience and no `common_name`; a feed token has the feed's audience; Claude's token has its own.

## 7. What the operator does by hand in Cloudflare

These steps belong in [the deployment manual](../../manual/containers-and-deployment.md), which the build updates; they need the operator's Cloudflare account and no sudo:

1. **The dashboard's Access application** (`strategyspace.beonedge.in`, whole host): its own reusable policy **strategy-space team** (Allow, Emails), never the **only me** policy, which also guards the broker login and the console (DEP-3); Google only, instant authentication on, 24 h. Copy its *Application Audience (AUD) Tag* to `SSP_ACCESS_AUD`. **Done 2026-10-29:** the application `strategy-space` with the policy admitting `beonedgellp@gmail.com`, the company's one account (ACC-1); a teammate gets an app account from the admin, not a place in the policy. The team domain is `https://summer-wave-bff1.cloudflareaccess.com`.
2. **The feed's Access application** (`strategyspace.beonedge.in/api/feed`): a **Service Auth** policy naming each consumer's token. Copy its AUD tag to `SSP_FEED_ACCESS_AUD`. **Deferred until the first consuming application connects** (its policy needs a token to name); until then `/api/feed` is covered by the team policy, so no application reaches it and nothing is exposed.
3. **`SSP_ACCESS_TEAM_DOMAIN`** is `https://<team>.cloudflareaccess.com`, the same team as the broker login's.
4. **Checked from outside before the first deploy:** `/` redirects to Google; `/api/feed/v1/days` without a token gets 403 from Cloudflare; with a valid token it reaches nginx (502 until deployed).

## 8. Tests that must exist

In `tests/unit/core/access.rs`, `tests/integration/app/` and `tests/integration/feed/` (RULES.md rule 12), each guard watched failing with its fix undone:

- **JWT:** a valid token passes; each of a wrong signature, an unknown `kid`, a wrong `aud`, a wrong `iss`, an expired `exp`, a future `nbf` and a missing `email` is refused; the feed's token is refused by the app and the app's by the feed; keys are refetched on an unknown `kid` and not more than once a minute.
- **Login:** the three failure causes give byte-identical responses; the dummy-hash path runs for unknown usernames; the per-username and per-address locks trigger at 5 and 20 failures and lift after 15 minutes (the clock injected).
- **One Access account (ACC-1):** two accounts the admin made sign in one after the other through the same Access email; a session goes on through another Access email; no route refuses a request for its Access email; a disable revokes every session; an account made without an email reads as the previous release reads it.
- **Sessions:** only the session id's hash is stored; expiry at 7 days; `must_change_password` blocks every other route.
- **Development sign-in:** `SSP_DEV_ACCESS_EMAIL` is honoured only with Access off on a loopback address, is ignored (and logged) otherwise, and still goes through the login.
- **CSRF:** a state-changing request without the header, or with another session's token, answers `403 csrf`.
- **Isolation:** for every user-owned resource kind, user B reading, listing, changing or deleting user A's row gets `404` (one table-driven test over every route of [http-api.md](../../plans/next/http-api.md)); with A's run shared to B, B reads that run, its adjustments and analyses and nothing else of A's, and every write of B's to it is `404`; after the share is withdrawn, B's reads are `404` again; a copy gives B a strategy B owns and no access to A's; the directory names every active account but the caller's, notifications are read and marked by their reader alone, and the admin's shares routes answer `403 forbidden` to anyone else (`tests/integration/app/sharing/`); the admin reads every user's rows, every admin write to another user's row is `404`, and each admin read of another's content writes an audit event.
- **Seeding:** first start seeds; a second start with a changed password changes nothing; a missing variable on first start refuses to start; `admin reset-password` revokes admin sessions and writes an audit event.
- **Audit:** no row and no log line contains a password, a hash, a session token or a JWT (a test scans them after a scripted session), and an MCP call with a service token's secret leaves it in no row and no log line.
- **Claude's door (E28, `tests/integration/app/mcp_access.rs`, `mcp_clients.rs`, `mcp_runs.rs`, `mcp_research.rs`):** a registered token passes; a missing JWT, a wrong signature, a wrong audience, an expired one, one without `common_name`, the dashboard's and the feed's are `401`; switched off, unknown, revoked and a disabled user each give their code; the MCP token is `401` on every route of the API; with Access off the header alone names the client, and with Access on it is ignored; a dashboard session cookie alone is `401` at `/api/mcp`; user B's connection gets `not_found` for every id of user A's and none of them in a list, reads a run A shared and nothing else of A's; the admin's connection gets `not_found` for another user's run and writes no `admin_opened`; the admin's routes for connections are `403 forbidden` to a user.

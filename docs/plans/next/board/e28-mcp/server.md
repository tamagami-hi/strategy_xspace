# E28, part 1: the server

T1 to T4 of [the plan](README.md). Read its "How it works" first.

## T1: the API's routes as one inner router

**Today.** `http.rs` is at 400 lines, the most rule 14 allows. `router` (`http.rs:102`) builds every route, the catch-all `404` (`:380`), the dashboard's files, the body limit (`:382`), the per-session limit (`:383-386`) and `require_access` (`:387-390`) in one expression.

**Build.**

- `http/routes.rs`: `pub(crate) fn routes() -> Router<AppState>`, every `/api/v1/…` route, moved as it stands and in the same order.
- `http.rs` keeps `AppState` and `router`: `routes()`, then the catch-all, the fallback, `DefaultBodyLimit`, `route_layer(limits::requests)` and `require_access` in today's order. `route_layer` covers only the routes added before it, so the catch-all stays before it.

**Why.** T4 sends a tool's request to `routes()` without those layers, with the caller already in the request.

**Tests first.** `tests/unit/app/http.rs`, `the_inner_routes_answer_a_caller_already_signed_in`: `routes().with_state(state)` answers `GET /api/v1/strategies/schema` with `200` when the request carries `Authentication(Ok(signed))` and with `401` when it carries nothing. It fails to compile first; prove it by dropping the extension by hand.

**Guards:** `route_table.rs`, `access.rs`, `isolation_routes.rs`, `limits/` and `compression.rs` under `tests/integration/app/`, unchanged.

**Done when** no answer of the app has changed and both files are under 400 lines.

## T2: the table and the settings

**Migration `migrations/0025_mcp_clients.sql`:**

```sql
create table mcp_clients (
    id uuid primary key,
    name text not null check (char_length(name) between 1 and 60),
    user_id uuid not null references users (id),
    client_id text not null check (char_length(client_id) between 1 and 200),
    created_by uuid not null references users (id),
    created_at timestamptz not null,
    last_used_at timestamptz null,
    last_address inet null,
    revoked_at timestamptz null,
    revoked_by uuid null references users (id)
);
create unique index mcp_clients_client_id on mcp_clients (client_id) where revoked_at is null;
create unique index mcp_clients_name on mcp_clients (lower(name)) where revoked_at is null;
create index audit_events_mcp on audit_events (target_id, at) where action = 'mcp_called';
```

`client_id` is the service token's Client ID, which Cloudflare puts in the JWT's `common_name`. It identifies the token and is not a secret. A revoked row stays, so the audit log keeps its name; the same Client ID may be registered again as a new row.

**`db/mcp_clients.rs`:** `McpClientRow` and `live_by_client_id`, `list` (with each one's user name and its calls in the last 24 hours, counted from `audit_events`), `active_count`, `insert`, `revoke`, `used` (sets `last_used_at` and `last_address`).

**Settings** (`db/settings.rs:34`, `KEYS` from 11 to 13):

| Key | Value | When unset |
| --- | --- | --- |
| `mcp_enabled` | true or false | off |
| `mcp_max_clients` | a whole number from 1, or null | no limit |

`admin/settings.rs::checked` takes a boolean for the first, as it does for `market_hours_hold` (`:35`), and null or a positive whole number for the second. Both are read at every call, so neither needs a restart.

**Tests first.** `tests/integration/app/mcp_clients_table.rs`: a second live row with the same `client_id`, or the same name in another case, is refused by the database; both are accepted once the first is revoked. `tests/unit/app/admin/settings.rs`: each key's accepted and refused values. `tests/integration/app/admin_settings.rs:68` and `:96` count 11 settings today and count 13 after; say so in the commit body.

**Rule 9:** the release before never reads the table, and its settings list names its own keys only.

## T3: the sign-in

**Configuration.** One new key, `SSP_MCP_ACCESS_AUD`, the audience tag of the MCP Access application. In `config.rs`, `AppConfig` gains `mcp_access: Option<AccessSettings>`, the team domain with this audience, when Access is required and both are set.

- Unset, `ssp-app` starts as today and logs `MCP: SSP_MCP_ACCESS_AUD is unset, so /api/mcp refuses everyone`. It does not make `/health` read `unconfigured`.
- Equal to `SSP_ACCESS_AUD`, it refuses to start: `ConfigError::SameAudience`. A person's sign-in would otherwise open the MCP door.
- The key goes, empty and with two lines of explanation, into `config/env.example`, `release_manager/stacks/strategy_space/.env.example` and the `app` service's `environment` in `compose.strategy_space.yml` (after `SSP_ACCESS_AUD:`, `:110`), all in this commit. The export compares the two examples' keys and refuses one no service names (`release_manager/lib/ops_export.sh:281`, `:297`).

**The JWT.** `auth/gate.rs`: `JwtGate`'s `email` (`:67`) holds the key cache and the fetch. Give it one method that both sides use, `checked<T>(&self, token, now, verify)`, where `verify` is `verify` or `verify_service` from `ssp-core/src/access/token.rs`. The dashboard's behaviour stays as it is. (`ssp-feed` keeps its own copy; it is another crate and not this task.)

**`auth/mcp.rs`:**

```rust
pub enum McpGate { Jwt(Box<JwtGate>), Development, Closed }

pub struct McpCaller { pub client: McpClientRow, pub signed: SignedIn }

pub async fn require_mcp_client(State(state): State<AppState>, request: Request, next: Next) -> Response
```

`AppState` gains `mcp_gate: Arc<McpGate>`. The middleware, in this order:

| Step | Refused with |
| --- | --- |
| 1. The Client ID: from the JWT in `Cf-Access-Jwt-Assertion`, checked with `verify_service`. With Access off (loopback only, `config.rs`), from the request's `CF-Access-Client-Id` header instead, unverified | `401 access_required` |
| 2. `mcp_enabled` is true | `403 mcp_off`, "MCP is switched off" |
| 3. A live `mcp_clients` row has this `client_id` | `403 mcp_unknown_client`, "this connection is not registered, or was revoked" |
| 4. Its user is active and has changed the first password | `403 account_disabled` or `403 password_change_required` |

It then puts a `McpCaller` in the request's extensions, records `used`, and passes on. The bodies are the API's error envelope (`http/error.rs`).

**The user it acts as.** `SignedIn` is built from the row's user with:

- `user.role` set to `user`, whatever the account's role. So a connection of the admin's account reads that account's own work and what was shared with it, and never another user's (`Caller::of`, `db/caller.rs`). No `admin_opened` event is ever written by a connection.
- `session`: a `SessionRow` that is in no table, `id_hash` the SHA-256 of `mcp:` and the row's id, `expires_at` one hour from now. It keys the rate limit. Anything that looks for it in `sessions` refuses, which is why no job can start (W1 changes that on purpose).
- `access_email`: `mcp:` and the connection's name, so the audit log says which connection acted.
- `client`: the address and user agent of the real request (`Client::of`).

**The two doors refuse each other.** A person's JWT has the other audience and no `common_name`; a service token's has no `email`. The feed's token has a third audience.

**Never logged:** the JWT, `Authorization`, `CF-Access-Client-Secret`. Cloudflare may pass on the header it read the token from, so the middleware removes `Authorization`, `CF-Access-Client-Id` and `CF-Access-Client-Secret` from the request once step 1 is done.

**On the test stack,** Access is off and the app listens on the box's loopback. A registered Client ID alone then opens the door to anyone with a login on the box, as `CF-Access-Client-Id`. That is accepted for test data, and the manual says so.

**Tests first.** `tests/integration/app/mcp_access.rs`, over `support/keys.rs` with a service-token claim set for a new `MCP_AUDIENCE`:

- a registered token passes; each of a missing JWT, a wrong signature, a wrong audience, an expired one, one without `common_name`, the dashboard's and the feed's is `401`;
- off, unknown, revoked and a disabled user each give their code from the table;
- the MCP token is `401` on every route of `route_table.rs`;
- with Access off, the header alone names the client, and with Access on it is ignored;
- `/api/mcp` with a dashboard session cookie and no service token is `401`;
- `tests/integration/app/secrets.rs` gains an MCP call, and finds neither the JWT nor the secret in any row or log line;
- `tests/unit/app/config.rs`: unset, set, and equal to the dashboard's.

Until T4 the middleware guards a stand-in handler in the tests only.

## T4: the endpoint

**The crate.** `rmcp = { version = "3.17.0", default-features = false, features = ["server", "transport-streamable-http-server"] }` in the workspace, for `ssp-app` alone. Check crates.io on the day and take the newest 3.x; read its changelog if it is not 3.17.0. `tower` moves from `ssp-app`'s dev-dependencies to its dependencies, for `oneshot`. `form_urlencoded` 1.2 is in the lock file already and becomes a direct dependency. For the tests, `rmcp` again as a dev-dependency with `client` and `transport-streamable-http-client-reqwest`.

**Mounting** (`http.rs::router`):

```rust
let mcp = Router::new()
    .route_service("/api/mcp", mcp::service(state.clone()))
    .layer(middleware::from_fn_with_state(state.clone(), require_mcp_client));
Router::new().route("/health", get(health::health)).merge(mcp).merge(api)
```

The exact path wins over `/api/{*rest}`. The dashboard's layers do not cover it.

**`mcp/mod.rs`, the service.** `StreamableHttpService` with a handler that implements `ServerHandler` by hand (no macros), and:

| Setting | Value | Why |
| --- | --- | --- |
| `with_legacy_session_mode(false)` | stateless for the older revisions too | nothing to lose at a restart |
| `with_json_response(true)` | one JSON body | no tool streams |
| `with_max_request_body_bytes(BODY_LIMIT)` | 1 MiB, as the API | nginx's limit is the same |
| `enforce_origin_validation()` with no origins | a request with an `Origin` header is `403` | the specification's rule; no browser page calls this |
| Access required: `disable_allowed_hosts()` | any `Host` | the default admits loopback names only, and nginx passes the public name. Every request already carries a JWT Cloudflare signed for this audience |
| Access off: the default hosts | loopback only | the DNS rebinding guard for a local server |

Capabilities: `tools` alone, without `listChanged`. `listen` stays unimplemented, so `subscriptions/listen` answers "method not found" at once and no stream is held open across a deploy.

**A tool is a row** (`mcp/tools.rs`):

```rust
pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub input: fn() -> Schema,
    pub ask: fn(Value) -> Result<Ask, ToolError>,
    pub cut: fn(Answer, &Value) -> Result<Value, ToolError>,
}

pub struct Answer { pub status: StatusCode, pub body: Value }

pub enum Ask { Route { method: Method, path: String, query: Vec<(&'static str, String)>, body: Option<Value> }, Text(String) }
```

- `input` is `schemars`' schema of the tool's own argument struct, each with `#[serde(deny_unknown_fields)]`, so a wrong argument is refused by name.
- `ask` parses the arguments and builds the request. Ids are `Uuid`, versions `i32`, so no argument can add a path segment. A name put into a path (an analysis table's) must be letters, digits, `_` and `-`. Queries are encoded with `form_urlencoded`.
- `cut` takes the route's answer and the arguments. `plain`, which most tools use, returns a `2xx` body unchanged and makes anything else the error below. The others reshape the body ([tools.md](tools.md#cutting-an-answer-to-size)); two of them, `validate_strategy` and `get_holdout`, also turn one refusal into a normal answer.
- One tool call is one request, never two.
- `tools/list` answers the rows in their fixed order, each with `readOnlyHint: true` and `openWorldHint: false`.

T4 builds this with one row, `market_status`. T5 to T7 add rows.

**A call** (`mcp/call.rs`):

1. The `McpCaller` comes from the call's context: `context.extensions.get::<http::request::Parts>()`, then its own `extensions`.
2. Its turn: `state.limits.request` (20 a second, burst 40, made `pub(crate)`), then a place among 2 calls at once for this connection and 2 for all of them (`mcp/turns.rs`, two semaphores). A call waits up to 30 seconds for its place, since Claude sends several at once. Run results are decoded on the async workers, so this bounds how many it can hold: live has 3 CPUs and as many of those threads, and four calls that decode results used 3.4 cores in [the trial](../../../../engine/reports/2026-12-24/e28-mcp-test-stack.md) §5. One connection can hold both places.
3. The request goes to `routes().with_state(state)` by `oneshot`, with `Authentication(Ok(caller.signed))` in its extensions. No cookie, no CSRF header: `authenticate` returns the extension's caller at once (`auth/session.rs:118`).
4. The whole call, its wait included, has 50 seconds. Claude Code gives a server 60 to start answering.
5. The route's body is read up to 8 MiB (`ROUTE_BYTES` in `mcp/call.rs`), seven times the largest a tool met in the trial, and cut to size ([tools.md](tools.md#cutting-an-answer-to-size)). The answer becomes the tool's result, one text block of compact JSON. No `structuredContent`, which would send the same bytes twice.

**Errors.** Only an unknown tool is a protocol error (`-32602`). Everything else is a result with `isError: true`, which the specification says a client should show the model, so it can correct itself:

| What happened | The result's text |
| --- | --- |
| Wrong arguments | `{"error":{"code":"bad_arguments","message":…}}`, serde's message naming the field |
| The route answered 4xx | its own envelope, unchanged: `not_found`, `conflict`, `validation_failed` with its `details`, `scan_unread`, … |
| `429` from the limit, or no place in 30 seconds | `{"error":{"code":"busy","message":"… try again in N seconds"}}` |
| The answer is over 48 KiB after its cut | `{"error":{"code":"too_large","message":"the answer is N bytes and the most is 49152: <this tool's own way to ask for less>"}}` |
| The route's body is over 8 MiB | `{"error":{"code":"too_large","message":"the answer is over 8388608 bytes before it is cut, the most a tool reads: <this tool's own way to ask for less>"}}` |
| Over 50 seconds | `{"error":{"code":"timed_out",…}}` |
| 5xx | `{"error":{"code":"internal","request_id":…}}`; the cause is in the app's log only |

**The log.** Each `tools/call` writes one `audit_events` row: `action` `mcp_called`, the user as actor, `target_kind` `mcp_client`, `target_id` the connection's id, `access_email` `mcp:<name>`, the address, and `detail` `{"tool","arguments","outcome","code","ms","bytes"}`. A strategy document in the arguments is logged as its size, and arguments over 2 KiB as their size. `tools/list` and `server/discover` are not logged. A row that cannot be written fails the call. Since PRJ-26 a call refused as `busy` writes no row, and a request refused at the door writes an `mcp_refused` row with its reason, at most once an hour for each reason of each connection, unknown Client ID or address ([data-model](../../data-model.md) §2). `db/audit.rs::list`'s `target_name` (`:56`) gains `mcp_client`, so the Audit page names the connection.

**Tests first.** `tests/integration/app/mcp_protocol.rs`, with `rmcp`'s own client against `TestApp`:

- on 2026-07-28: `server/discover`, `tools/list`, `tools/call market_status`, and the answer equals `GET /api/v1/market/status` for the same user;
- the same on 2025-11-25, through `initialize`, with no session header in any answer;
- by hand with `reqwest`: a public `Host` passes with a JWT; an `Origin` header is `403`; `GET` is `405`; a body over 1 MiB is `413`; `subscriptions/listen` ends at once;
- `app.stop()` returns within its usual time while a client is connected.

`tests/integration/app/mcp_calls.rs`: one row in the log a call, its fields, a long argument as its size; a third call at once for one connection waits for a place, and one that never gets it answers `busy` (the wait injected, not slept); `mcp_enabled` set to false refuses the next call. `tests/unit/app/mcp/tools.rs`: names are unique and fit the specification's characters, every row's route is in `routes()`, and **every row's method is `GET`, but for the two listed `POST`s that write nothing**, `/api/v1/strategies/validate` and `/api/v1/runs/compare`. That last test is the guard on "only reads".

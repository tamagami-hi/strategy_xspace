# E28: an MCP server, so Claude can read StrategySpace

**Status:** written 2026-12-23 by the local session for the cloud agent, from `main` plus E27 at `7644252`. **Built, and on live in 1.7.0, switched off:** T1 to T10 landed on 2026-12-24 (`29fae2ce` to `a78ce70a`), and T11, the CI and [the trial on the test stack](../../../../engine/reports/2026-12-24/e28-mcp-test-stack.md), the same day, with the fixes of what it found (`574a96a2` to `ad8ce3c3`). No real Claude Code session has asked it a question yet. **Open:** T12, T13, and W1 to W4. The plan replaces the cloud agent's draft of 2026-12-21 (its branch's `docs/plans/next/mcp-server-plan.md`, which does not land). Where the two differ, this plan wins: the corrections are [below](#where-this-plan-corrects-the-draft).

**Answered 2026-12-23:** the operator took all five [decisions](#decisions-for-the-operator) as recommended (PRJ-24, ACC-8): read only first, one Cloudflare service token a connection, the public address behind its own Access application, the operator's account alone at first, Claude Code first and claude.ai after it. T1 to T10 are built as written. W1 to W4 (tools that change something) are not built until the operator asks for them. **On 2026-12-24** (PRJ-26): the first patch is built in E31 T7 to T9, in release 1.8.0; Cloudflare (T12) is set up later, with the operator, and until then a stand-in session asks the questions.

| File | Holds |
| --- | --- |
| [server.md](server.md) | T1 to T4: the routes as one inner router, the table and settings, the sign-in, the MCP endpoint, its limits and its log |
| [tools.md](tools.md) | T5 to T7: every tool, its inputs, the route it calls, how its answer is cut to size, its errors; W1 to W4 |
| [admin-and-live.md](admin-and-live.md) | T8 to T13: the admin's routes and page, the manual, Cloudflare, connecting Claude, the test stack, live |

Paths without a crate are under `crates/ssp-app/src/`. `ssp-core/src/` and `ssp-feed/src/` are under `crates/`. Test paths start at `tests/`.

## The goal

The operator, 2026-12-21, as the cloud agent recorded it: an MCP server for StrategySpace, and a page that sets which agents, and how many, may connect, with the concern of how agents get through Cloudflare Access. On 2026-12-23: "make a subagent to work on the mcp plans and docs such that we can let the cloud session handle the build, after that we will move to the feed work".

**In plain words:** the operator asks Claude about a backtest, and Claude reads the numbers from StrategySpace itself, through a fixed list of tools, instead of from a screenshot or a pasted table.

**What it does**

- It answers MCP requests at one address, `/api/mcp`, inside `ssp-app`.
- It offers 33 tools that only read: what data exists, the caller's strategies, runs, sweeps, analyses and jobs, and the manuals.
- Every connection is registered by the admin, belongs to one app user, and sees exactly what that user sees as a plain user.
- Every call is written to the audit log.

**What it does not do**

- **No orders, ever** (rule 1). StrategySpace places none, and no tool here changes that.
- It starts no run, saves no strategy and deletes nothing, until decision 1 says otherwise. Even then never: deletes, shares and copies, locking or spending a hold-out, accounts, settings and every other admin route, imports, the store.
- It gives no bulk market data. That is the feed's work ([feed-api](../../../../manual/feed-api.md)).
- It changes nothing in `ssp-core`'s backtest, candle or metrics code. The engine freeze (ENG-14) is not touched.

## How it works

```
Claude ── HTTPS ──> Cloudflare Access ──> tunnel ──> nginx ──> ssp-app
                    checks the service                         1 checks the JWT Cloudflare signed
                    token, signs a JWT                         2 finds the registered connection and its user
                                                               3 runs the tool as that user
```

1. **One credential a connection: a Cloudflare service token.** The operator creates it in Cloudflare and registers its Client ID on the admin's page against an app user. Cloudflare checks the secret at the edge and forwards a signed JWT whose `common_name` is that Client ID. The app verifies the JWT and looks the Client ID up. The app never sees the secret and issues none of its own.
2. **Its own door.** `/api/mcp` gets its own Cloudflare Access application with its own audience, as `/api/feed` has (ACC-4). A person's Google sign-in does not open it, and a connection's token opens nothing else.
3. **A tool is an existing route.** Each tool call becomes one request to a route the dashboard already uses, sent inside the process with the connection's user already signed in. So the checks, the numbers and the errors are the dashboard's own, and nothing is worked out twice.
4. **Answers are cut to size openly.** A tool returns at most 48 KiB. An answer over it is refused with its size and how to ask for less. Nothing is cut silently (rule 5).

## Where this plan corrects the draft

Checked on 2026-12-23 against the code at `7644252` and the pages under [Sources](#sources).

| The draft says | What is so | Here |
| --- | --- | --- |
| The current MCP specification is 2025-11-25 | It is **2026-07-28**: no handshake, no sessions, no GET stream; every request carries its version and client. Claude Code speaks it since v2.1.323 and falls back to the older handshake | T4 serves both, statelessly |
| claude.ai and Claude Desktop connectors take OAuth and no custom headers | Custom connectors now send **request headers** on every plan, up to four. Names other than `authorization`, `x-api-key` and `x-auth-token` need Anthropic's approval first. Cloudflare can read a service token from the single `Authorization` header | [admin-and-live.md](admin-and-live.md#connecting-claude); no OAuth is needed |
| Two secrets an agent: the service token and an app-issued agent key | One is enough. The JWT already names the token, signed by Cloudflare; a second secret on the same machine guards nothing more, and it would need an approved header name on claude.ai | the registered Client ID, [server.md](server.md#t3-the-sign-in) |
| Tools call the handlers' inner functions, with §5a's list of what E27 changed in them | The handlers can be called whole: `authenticate` takes the caller from an `Authentication` extension when the request carries one (`auth/session.rs:118`). E27's changes then come along by themselves | T1, T4 |
| A queued run "meets" the queue as the dashboard's does | `admit` locks a live row of `sessions` (`http/limits/admission.rs:23`); a connection has none, so every start would answer `session_expired` | W1 |
| Nothing on the SDK's own checks | `rmcp` refuses every `Host` but loopback by default, so every request through the public hostname would answer 403 | T4 sets it |
| Results capped at 64 KiB | Claude Code moves a result over 50,000 characters to a file and stops at 25,000 tokens; claude.ai's limit is about 150,000 characters | 48 KiB |
| `get_bars`, `get_chain` and the day lists are "small slices" | A day of 1m bars is about 60 KB as JSON objects, a whole chain has no strike filter, and the day lists reach back to 2019 (estimates, from the row shapes) | the cuts in [tools.md](tools.md#cutting-an-answer-to-size) |
| `validate_strategy` maps straight to its route | The route answers `400` with the issues when the document is wrong (`http/strategies.rs:289`), which a client would show as a failed call | T6 turns it into a normal answer |
| A `mcp_calls` table, six read scopes, a rotate button | The audit log already has retention, a page and filters. All first tools only read, so a scope would divide nothing anyone asked to divide. A new token is a new registration | `audit_events`; no scopes |
| Resources hold the strategy spec | Not every client shows resources, and `docs/engine/` is not in the image. The manuals are (`docs/manual`) | the tool `read_manual`, T7 |
| The test server needs its own hostname and Access application | It runs on the box's loopback with the development sign-in ([test-stack](../../../../manual/test-stack.md)) | reached through an SSH tunnel, T11 |

**Confirmed as the draft had it:** migration `0025` is the next free one; nginx's `location /` already sends `/api/mcp` to `ssp-app` unbuffered, so the edge needs no change; `verify_service` exists (`ssp-core/src/access/token.rs:108`) and refuses a JWT without `common_name`; Access gives the more specific path precedence and inherits no rule from the wider one.

**Not proven yet:** the feed's service-token path has tests but has never been used live, since no application has been connected to it. So T12 is the first time a service token reaches this app.

## The order of work

**cloud** builds; **local** needs the server, Cloudflare or tally. One commit a task.

| # | Task | Part | Who | Needs first |
| --- | --- | --- | --- | --- |
| T1 | The API's routes as one inner router, `http.rs` split | [server](server.md) | cloud | |
| T2 | Migration 0025: `mcp_clients`; the settings `mcp_enabled` and `mcp_max_clients` | [server](server.md) | cloud | |
| T3 | The sign-in: a service token to a registered connection to a user | [server](server.md) | cloud | T2 |
| T4 | The endpoint: `rmcp`, stateless, one tool (`market_status`), limits, the log | [server](server.md) | cloud | T1, T3 |
| T5 | The market and strategy tools | [tools](tools.md) | cloud | T4 |
| T6 | The run, sweep, analysis and job tools | [tools](tools.md) | cloud | T4 |
| T7 | `read_manual`, the schema tool and the server's instructions | [tools](tools.md) | cloud | T4 |
| T8 | The admin's routes for connections | [admin and live](admin-and-live.md) | cloud | T2 |
| T9 | The admin's page, Claude connections | [admin and live](admin-and-live.md) | cloud | T8 |
| T10 | The manual and the plans' docs | [admin and live](admin-and-live.md) | cloud | T4 to T9 |
| T11 | The full local CI, then Claude Code against the test stack | [admin and live](admin-and-live.md) | local | T1 to T10 |
| T12 | Cloudflare, the live release, the first real connection | [admin and live](admin-and-live.md) | local, with the operator | T11, decisions 2 to 5, the operator's go |
| T13 | The close: evidence, records | [admin and live](admin-and-live.md) | local | T12 |
| W1 to W4 | Tools that change something | [tools](tools.md#the-tools-that-change-something) | cloud | decision 1 answered yes, T4 |

T1 and T2 can be built side by side, and so can T5, T6 and T7. Push once, after T10.

## How each task is built and proven

- **One commit per task,** subject `type(scope): what it does (E28 T?)`, the body the log (rule 16). Every commit passes the workspace's tests.
- **Tests first, each seen failing on its assertion** (rule 12). A guard that passes from the start is proven once by breaking the code by hand; say how in the body.
- No comments in source, no `#[allow]`, every field wired, no `unsafe`, files under 400 lines.
- **The release before must still run on the new database** (rule 9). Migration 0025 only adds a table and an index, and an unknown settings key is ignored by the release before (`db/settings.rs:173`).
- **Nothing the dashboard answers may change.** T1 moves code only: `tests/integration/app/route_table.rs`, `isolation_routes.rs` and `access.rs` stay green untouched by it.
- **Numbers marked "estimate" are estimates.** The local session measures them in T11.

**The checks before pushing** are the [board's](../README.md#the-checks-to-run-before-pushing). For the journeys: `admin.spec.ts`, `menu.spec.ts`, `crawl.spec.ts`, `roles.spec.ts`, `pages.spec.ts` and `docs.spec.ts`, and the new one of T9. `cargo audit` must stay clean with `rmcp` in the lock file.

## Decisions for the operator

All five were answered on 2026-12-23 as recommended (PRJ-24, ACC-8). They stay here as they were put.

1. **May Claude only read, or also start backtests and save strategies?** Recommended: read only first, then add starting a run and saving a strategy version once the reading has been used for a while. Meanwhile: read only. Waits: W1 to W4.
2. **How does a connection sign in?** Recommended: one Cloudflare service token a connection, made by the operator in Cloudflare and registered on the admin page. The alternative is Cloudflare's Google sign-in for MCP clients, which needs a person at a browser and makes every connection the same company account. Meanwhile: the service token. Waits: T12.
3. **Is it reachable at the public address?** Recommended: yes, at `/api/mcp` on the existing hostname, behind its own Access application that admits service tokens only. The alternative is the test stack alone, through an SSH tunnel: the live app refuses every request Cloudflare did not sign, so there is no private way in to live. Meanwhile: built either way, switched off. Waits: T12.
4. **Who may have a connection?** Recommended: only the operator's own account at first; the admin page can add another user's later. Meanwhile: the page takes any active user, and none is registered. Waits: T12.
5. **May claude.ai and the Claude apps on desktop and phone connect, as well as Claude Code?** It means the token is stored in the operator's Claude account and the requests come from Anthropic's servers. Recommended: yes, after Claude Code works. It needs one more setting on the Access application, which Cloudflare documents only for its command line and API. Meanwhile: the app accepts either form without a change. Waits: the last step of T12.

**Built without asking, and said so in the report:** a connection never gets the admin's wider reading, even when it belongs to the admin's account (it sees that account's own work and what was shared with it); calls are kept as long as the audit log (`SSP_AUDIT_DAYS`); no limit on the number of connections until the admin sets one (rule 7).

## Out of scope

- OAuth of the app's own, Cloudflare's Managed OAuth and MCP server portals.
- MCP sampling, elicitation, tasks, subscriptions, resources and prompts.
- Anything a user could run as code (ENG-2), and any tool that takes a URL or a file path.
- Replays over MCP: they stream, hold memory and are one a user.
- The feed. The operator moves to it after this.

## What not to do

- **No separate container.** It would need a session on the app's API or its own copy of the checks.
- **No second copy of a number.** A tool reshapes an answer (drops or lists fields); it never computes a metric.
- **No Cloudflare API credential in the app,** to create or revoke tokens. If it leaked, it could rewrite every Access policy on the account.
- **No credential in a URL,** in a log line, in the audit log or in this repository. The Client ID is an identifier and may be shown to the admin; the secret never reaches the app.

## Sources

Read on 2026-12-23.

| Fact | Page |
| --- | --- |
| The current revision, 2026-07-28; what it removed; the endpoint, headers and `Origin` rule; tool errors; the tool list may differ by credential; authorization is optional | <https://modelcontextprotocol.io/specification/2026-07-28/changelog>, [streamable-http](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http), [tools](https://modelcontextprotocol.io/specification/2026-07-28/server/tools), [authorization](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization) |
| The official Rust SDK, `rmcp` 3.17.0 (2026-12-22, Rust 1.88, Apache-2.0): both revisions, stateless serving, the default loopback `Host` list, `http::request::Parts` in the call's context | <https://crates.io/crates/rmcp>, its README and the published 3.17.0 source |
| Claude Code: `--transport http`, `--header`, `${VAR}` in a server's headers, revision 2026-07-28, a rejected `Authorization` header is a failed connection, 25,000 tokens, 50,000 characters, 60 seconds to the first byte | <https://code.claude.com/docs/en/mcp> |
| claude.ai, Desktop and mobile: connect from Anthropic's servers, request headers, four at most, which names need approval | <https://claude.com/docs/connectors/custom/remote-mcp>, <https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp> |
| Their limits: about 150,000 characters a result, 240 seconds a call; a fixed header cannot tell people apart on Team plans | <https://claude.com/docs/connectors/building>, [authentication](https://claude.com/docs/connectors/building/authentication) |
| Cloudflare: Service Auth policies, the two headers, the single header, strict mode; path precedence; Managed OAuth | [service tokens](https://developers.cloudflare.com/cloudflare-one/access-controls/service-credentials/service-tokens/), [application paths](https://developers.cloudflare.com/cloudflare-one/access-controls/policies/app-paths/), [managed OAuth](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/managed-oauth/) |

**Not confirmed, and settled in T12 by trying:**

- whether an Access application set to read the token from `Authorization` still takes the two `CF-Access-…` headers;
- whether Cloudflare passes that `Authorization` header on to the app (T3 ignores it and logs it nowhere, either way);
- whether Anthropic has already approved the header names `CF-Access-Client-Id` and `CF-Access-Client-Secret` for connectors;
- whether any Claude client sends an `Origin` header, which T4 refuses.

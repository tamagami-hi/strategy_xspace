# E28, part 3: the admin's side, connecting Claude, and going live

T8 to T13 of [the plan](README.md).

## T8: the admin's routes

`admin/mcp_clients.rs`, admin only, each change with its audit event in the same transaction, as every admin route does.

| Method and path | Request | Answer |
| --- | --- | --- |
| `GET /api/v1/admin/mcp-clients` | `?limit&cursor` | `{"configured","enabled","most","active","items":[{"id","name","user":{"id","username"},"client_id","created_ts","created_by":{"id","username"},"last_used_ts","last_address","calls_24h","revoked_ts"}],"next_cursor","total"}`, live ones first, then newest first. `configured` is whether the MCP gate can admit anyone (`SSP_MCP_ACCESS_AUD` set, or Access off). `most` is `mcp_max_clients`, null for no limit |
| `POST /api/v1/admin/mcp-clients` | `{"name","user_id","client_id"}` | `201` with the item. `400 validation_failed` on a name outside 1 to 60 characters, or a Client ID that is empty, has a space or is over 200. `404` when no active user has that id. `409 conflict` when a live connection has the name or the Client ID. `409 limit_reached` when `most` are live |
| `POST /api/v1/admin/mcp-clients/{id}/revoke` | | `204`; `404` for an unknown one; a second revoke is `204` and changes nothing |

- The count against `most` and the insert happen under `settings::lock`, so two at once cannot pass it. Lowering `most` below the live count revokes nobody; it only stops new ones.
- `client_id` is trimmed. A value that looks like a **secret** (it starts with `cfast_`, or is 64 hexadecimal characters) is refused with "this is the token's secret; paste its Client ID", and is written nowhere.
- Audit events: `mcp_client_added` and `mcp_client_revoked`, target the connection, `detail` its name, its user and its Client ID.
- The two settings change through `PUT /api/v1/admin/settings/{key}`, as every setting.

**Tests first.** `tests/integration/app/mcp_clients.rs`: the three routes and each refusal above; two adds at once against a limit of one; the next call after a revoke is `403 mcp_unknown_client`; a user is `403 forbidden` on all three. The routes join `route_table.rs`.

## T9: the page, Claude connections

`ui/src/pages/admin/AdminClaudePage.tsx` at `/admin/claude`, in `adminPages.ts`' `system` group after `Settings`, named **Claude connections**. The current look, both themes, 1280 wide (UI-2, UI-4), no `px` (UI-1). Reads with the other admin queries in `ui/src/api/queries/admin.ts`.

1. **A switch and a number:** "Claude may connect" (`mcp_enabled`) and "Most connections" (`mcp_max_clients`, empty for no limit), both through the settings route, the switch behind `Confirm` as `market_hours_hold` is. When `configured` is false the page says that the server's `.env` lacks `SSP_MCP_ACCESS_AUD`, and that nobody can connect until it is set.
2. **The table:** name, user, Client ID, added, last used (time and address), calls in the last 24 hours, and Revoke behind `Confirm`. Revoked ones are under a "Show revoked" control. Each name links to the Audit page filtered to `mcp_called`.
3. **Add a connection:** name, user (from the accounts list) and Client ID, with one line on where to find it: "In Cloudflare, Access controls, Service credentials: create a service token and copy its Client ID. Never paste the secret here."
4. **After adding:** how to connect Claude Code, with the Client ID filled in and the secret as `${SSP_MCP_CLIENT_SECRET}`, and a link to the manual. The address shown is the page's own origin plus `/api/mcp`.

`AdminSettingsPage` lists the two new keys with plain descriptions, like the others.

**Tests first.** `ui/tests/pages/admin/AdminClaudePage.test.tsx`: the four parts, each refusal's words by the field it belongs to, the limit reached, not configured, no connection yet, a read that fails keeps what was shown. `ui/tests/e2e/claudeConnections.spec.ts`: the admin turns it on, adds a connection for a user, calls `/api/mcp` with that Client ID from the test (Access is off in the journeys), sees "last used" change, revokes it, and the next call is refused; both themes; a user has no such page in the menu.

## T10: the documents

- **`docs/manual/claude.md`**, "Connect Claude", new, for users: what Claude can and cannot see and do, how to ask the admin for a connection, how to connect each client (below), what a refused call means (each code of [server.md](server.md), in words), how to stop it. It joins the Docs page (`ui/src/pages/docs/manuals.ts`) and `read_manual`'s list.
- `docs/manual/containers-and-deployment.md`, step 2: the third Access application, from T12's list; step 3's table: `SSP_MCP_ACCESS_AUD`.
- `docs/manual/test-stack.md`: that MCP works there without Cloudflare, and that a registered Client ID alone opens it to anyone with a login on the box.
- [http-api](../../http-api.md): `POST /api/mcp` in §1 as the one route outside the session, §9's three routes, §11's limits. [data-model](../../data-model.md) §2 the table, §4 the settings. [architecture](../../architecture.md) the `mcp` module, the crate and the key. [accounts-and-access](../../../../completed/accounts/accounts-and-access.md): a §6b, "Claude's service tokens", and §8's tests.

**Tests first:** the Docs page's own tests count the manuals and check every link (`ui/tests/pages/docs/`).

## Connecting Claude

The examples hold no value: `<…>` is filled in by the reader, and `${…}` is read from the environment by Claude Code itself.

**Claude Code** (terminal, the desktop app's Code tab, an editor). Put the two values in the environment, then add the server for the user. The single quotes keep `${…}` as written, so the secret stays out of Claude's settings file:

```bash
claude mcp add-json --scope user strategy-space '{"type":"http","url":"https://strategyspace.beonedge.in/api/mcp","headers":{"CF-Access-Client-Id":"${SSP_MCP_CLIENT_ID}","CF-Access-Client-Secret":"${SSP_MCP_CLIENT_SECRET}"}}'
```

`claude mcp get strategy-space` says whether it connected.

**claude.ai, and the Claude apps on desktop and phone** (decision 5). They connect from Anthropic's servers, not from the user's computer.

1. The Access application must read the token from `Authorization` (T12, step 7).
2. On claude.ai: Customize, Connectors, Add, Add custom connector, and the address `https://strategyspace.beonedge.in/api/mcp`.
3. Sign-in method: API key. Send as: "Authorization (no prefix)". The value is one line: `{"cf-access-client-id": "<Client ID>", "cf-access-client-secret": "<secret>"}`.

A connector added there also appears in Claude Code signed in to the same account. On a Team or Enterprise plan one stored value serves every member, so such a connection must belong to a user whose work all of them may see.

**Another MCP client** works if it speaks Streamable HTTP and can send fixed headers.

**The test stack** (T11), through an SSH tunnel to the box, with no secret, since Cloudflare is not in the path:

```bash
ssh -N -L 47460:127.0.0.1:47460 <the server>
```

```bash
claude mcp add --transport http strategy-space-test http://127.0.0.1:47460/api/mcp --header "CF-Access-Client-Id: <the registered id>"
```

## T11: the checks here (local)

1. The full local CI on the branch's tip, every journey included, then the landing (the [board's](../README.md#how-each-round-works-agreed-with-the-operator-2026-12-11) round).
2. The image on the test stack. A connection registered for the operator's test user, Claude Code connected through the tunnel, and these asked in plain words: which underlyings hold minute data; the newest run's figures against the results page; why a figure is unknown; two runs compared; a wrong strategy document put right with `validate_strategy`.
3. **Measured,** in place of this plan's estimates: each tool's largest answer over the test stack's real runs, the longest call, and the app's memory over 50 calls, two at a time. A tool whose ordinary answer passes the cap goes back to the cloud with its size.
4. The words Claude is given: does it use the right tool, and does it say "unknown" where a value is null? The descriptions are changed until it does.

## T12: live (local, with the operator)

Needs the operator's go, as every deploy (rule 2, DEP-8), and answers to decisions 2 to 5. The Cloudflare and `.env` steps are the operator's own hands (rule 3).

1. The release with E28 on live, `SSP_MCP_ACCESS_AUD` empty and `mcp_enabled` off: nothing is open.
2. **Cloudflare, a token:** Zero Trust, Access controls, Service credentials, Create service token, one for each connection (`claude-code-laptop`). The secret is shown once and goes straight to where Claude reads it. Choose its duration there; an expired one stops connecting.
3. **Cloudflare, the application:** Applications, self-hosted, `strategy-space-mcp`, destination `strategyspace.beonedge.in/api/mcp`, one policy with the action **Service Auth** that names those tokens, not "any service token". With any other action Cloudflare asks for a Google sign-in.
4. Its *Application Audience (AUD) Tag* into the `.env` as `SSP_MCP_ACCESS_AUD`, then `release_manager/status.sh --do reload`.
5. **Checked from outside before switching on:** `/api/mcp` with no token is refused by Cloudflare (401, 403 or a redirect to its sign-in, depending on the account's strict setting); with the token it reaches the app and answers `403 mcp_off`; the token opens neither `/` nor `/api/feed`; a signed-in browser is refused at `/api/mcp`.
6. The admin's page: the connection registered, the switch on. Claude Code connects, and one answer is compared with the page it came from. The Audit page shows the calls.
7. **For claude.ai and the apps (decision 5):** the application's `read_service_tokens_from_header` set to `Authorization`. Cloudflare documents this for its `cf` command line and its API only: `cf zero-trust access applications get <APP_ID> > app.json`, the field added, `cf zero-trust access applications update <APP_ID> --body "$(cat app.json)"`. Then step 5 again and Claude Code again, since it is not documented whether the two `CF-Access-…` headers still work beside it. If they do not, Claude Code sends the same `Authorization` line.

**To undo it:** the switch off stops every call at once; revoking one connection stops that one; deleting the token in Cloudflare stops it at the edge.

## T13: the close (local)

The report under `docs/engine/reports/<date>/` or `docs/reports/<date>/`: T11's measurements, T12's outside checks, what was not confirmed before and is now. Tally's records: milestone E28 and its tasks, the operator's answers as decisions (a new ACC row for the door and its credential), the board's row. CLAUDE.md's one line.

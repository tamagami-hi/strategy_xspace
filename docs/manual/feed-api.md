# The market data API

`ssp-feed` answers finished archived days to other applications, read-only, behind a Cloudflare Access service token. It never reads an ongoing capture and never reaches a broker. [underlyings.md](underlyings.md) has the catalogue's fields; [the plan](../market_data/next/feed-api-plan.md) has what it was built from and its tests, and [the keys plan](../market_data/next/instrument-keys-plan.md) how an instrument is named.

Broker candles are not built: `source=candles` answers `422 unconfigured` and every instrument's `candle_timeframes` is empty until tickvault writes them (BAR-4). `source=derived` builds bars from archived seconds.

## Running it

| Variable | Meaning |
| --- | --- |
| `SSP_FEED_BIND` | where it listens, `0.0.0.0:47451` when unset |
| `SSP_ARCHIVE_DIR` | the archive, mounted read-only (**required**) |
| `SSP_FEED_DATABASE_URL` | the read-only role `ssp_feed` (**required**) |
| `SSP_ACCESS_TEAM_DOMAIN`, `SSP_FEED_ACCESS_AUD` | the Access check (**required** unless `SSP_REQUIRE_ACCESS=false`) |
| `SSP_CACHE_DIR` | the replay store, mounted read-only; unset, every day reads the archive |
| `SSP_APP_DATA_DIR` | not read since E9. The compose file still sets it and mounts `registry/` read-only for a rollback to the release before; this release opens neither |
| `SSP_REQUIRE_ACCESS=false`, `SSP_DEV_ACCESS_EMAIL` | development on a loopback bind only: the name logged for each request |
| `SSP_LOG` | the log filter, `info` when unset |

With a required variable unset it logs `feed configuration incomplete` and serves `/health` as `unconfigured`; data routes answer `401` until the gate has its settings. The day listing and the five admin tables (the rates, the sessions, the special sessions, the lot sizes and the charges) are reloaded every minute. The scan records (`source_days`, read through `ssp_feed`) are checked every minute and read again only when their count or newest `scanned_at` has changed. A database that is down keeps the last rows read in force.

## Checking it with no network

`ssp-feed check --archive <dir> --admin <file> --requests <file> [--cache <dir>]` answers each request path of the file, one a line, through the service's own router, with no database and no listener. The admin rows are `ssp-app check run`'s file. It prints each path's status, milliseconds, bytes, `meta.source` and error code as JSON, keeping no bodies, and exits 0 whatever those statuses are, 1 on a flag or a file it cannot read. The development gate stands in and the limits are lifted. It parses every JSON body whole, which a server does not, so its own peak memory overstates a JSON request. On `beonedge` it runs only while tickvault is idle, as [the other checks](containers-and-deployment.md) do; [B10's report](../market_data/reports/2026-11-04/b10-feed.md) has that run.

## Authentication

- **Only applications, only with a service token** (ACC-4, FEED-2). The consumer sends, on every request:

  ```
  CF-Access-Client-Id: <the token's client id>.access
  CF-Access-Client-Secret: <the token's secret>
  ```

- Cloudflare checks them against the feed's Access application (`strategyspace.beonedge.in/api/feed`, Service Auth policy) and forwards the request with `Cf-Access-Jwt-Assertion`.
- **`ssp-feed` verifies that JWT** (the team's keys, `aud` = `SSP_FEED_ACCESS_AUD`, `iss`, `exp`, a non-empty `common_name`) and refuses anything else with `401`.
- The secret never reaches `ssp-feed`. The `common_name` is logged per request, so each consumer's use is visible ([accounts-and-access](../completed/accounts/accounts-and-access.md) §6).
- A token is created per consuming application, named after it, and revoked when the application is retired. Nothing about tokens lives in this repository.

## Conventions

- **Base path:** `https://strategyspace.beonedge.in/api/feed/v1`.
  - A breaking change becomes `/v2`; `v1` keeps working for one release after `v2` ships (the spirit of RULES.md rule 9).
  - Additive changes (a new field, a new route) stay in `v1`, so **consumers must ignore fields they do not know**.
- **Formats:**
  - JSON by default.
  - Bulk routes (candles, seconds) also answer **Arrow IPC** (`Accept: application/vnd.apache.arrow.stream` or `?format=arrow`) and **CSV** (`?format=csv`: a header row, and IST times as ISO 8601 beside the Unix ms). Either carries the rows alone, with no envelope, and `x-next-cursor` where JSON has `meta.next_cursor` ("Limits and paging"); a `depth` is JSON text in its cell.
  - Streams are server-sent events ("Archived availability and streams").
- **Numbers:**
  - Prices are **integer paise** (`*_paise`, i64), as the archive stores them; a consumer divides by 100 for rupees. No float price is ever sent.
  - Quantities and OI are integers.
  - India VIX is ×100 (`vix_x100`).
- **Times:**
  - `ts` is Unix milliseconds (UTC epoch).
  - Query times accept Unix ms or ISO 8601 with an offset (`2026-10-28T11:42:00+05:30`); a bare date means 00:00 IST.
  - Trading dates are IST `YYYY-MM-DD`.
- **Absent is absent** (RULES.md rule 5):
  - A field not captured is omitted in JSON and null in Arrow and CSV, never `0`.
  - A price tickvault wrote as `0` is not captured: every price field (`ltp`, `bid`, `ask`, `ohlc_*`, `spot_price`, `vix`, the depth prices) equal to `0` is answered as absent. A quantity, volume or OI of `0` is a value and is returned ([tickvault-archive](../market_data/reference/tickvault-archive.md)).
  - A second without a frame and a minute without a candle are not in the response. `seconds` lists the seconds missing between the first and last frames of its range under `data.gaps`, on every JSON page; a candle counts what it lacks in `gapped`; nothing lists a minute with no bar.
- **Identity** ([instrument-keys-plan](../market_data/next/instrument-keys-plan.md) §1, SID-8 to SID-10):
  - An instrument is named by its **key**, its text form: `IDX:NSE:NIFTY`, `IDX:NSE:INDIAVIX`, `EQ:NSE:M&M`, `FUT:NFO:NIFTY:2026-11-27`, `OPT:NFO:NIFTY:2026-11-03:2420000:CE`, `SFUT:NFO:<symbol>:<expiry>`, `SOPT:NFO:M&M:2026-12-29:350000:CE`. `FUT` and `OPT` are index derivatives, `SFUT` and `SOPT` a stock's.
  - A key is the query parameter `key`, percent-encoded (`&` is `%26`, so `EQ:NSE:M%26M`), never a path segment. Several keys are the parameter repeated (`?key=…&key=…`), never a comma list, since a symbol may hold any character but `:`.
  - A key that does not parse is refused `400` with its code: `key_unknown_kind`, `key_malformed` (naming the field), `key_out_of_range` (naming the field) or `key_kind_mismatch` (an `OPT` or `FUT` on a stock, an `SOPT` or `SFUT` on an index). An all-digits text is `key_malformed`, saying that a key, not a number, is wanted; `security_id` is refused `400 bad_request` ("security_id is retired"). Every row carries its `key`; there is no numeric id.
  - **One canonical source per key** ([instrument-keys-plan](../market_data/next/instrument-keys-plan.md) §4): an index spot comes from its own chain file's `spot_price`, India VIX from NIFTY's chain file. Another source is read only when the request names it with `origin` (`origin=index_fno` for the `INDICES_FnO` spot leg, `origin=chain:BANKNIFTY` for VIX from that file), and `meta.origin` always says which source answered.
- **Schema-1 index days** (row 28) are `axis_untrusted`: a data route reaching one answers `409 axis_untrusted` unless the request adds `allow_untrusted=1`, and then `meta.axis_untrusted` is `true`.

### The envelope

```json
{ "data": … ,
  "meta": { "source": "store" | "archive" | "candles" | "derived",
            "origin": "chain:NIFTY" | "index_fno" | "stocks" | null,
            "axis_untrusted": false,
            "as_of_ts": 1793165520000,
            "truncated_at": null | "limit",
            "next_cursor": null | "…",
            "request_id": "019a…" } }
```

`meta.source` is `store` only when every source of the request read the store, and `candles` is not answered until tickvault writes candles (BAR-4). `meta.origin` is null when a request's instruments have different origins. `request_id` is a UUID v7.

Errors:

```json
{ "error": { "code": "span_too_large", "message": "seconds: at most 1 day per request", "request_id": "019a…" } }
```

| Status | `code` |
| --- | --- |
| 400 | `bad_request`, `bad_time`, `bad_timeframe`, `unknown_field`, `key_unknown_kind`, `key_malformed`, `key_out_of_range`, `key_kind_mismatch` |
| 401 | `access_required` (no or invalid Access JWT) |
| 404 | `unknown_security` (no scanned day holds the key), `no_data` (the source has no archived file that day, or `chain` found no frame by `ts`, or no spot to centre `atm±N`, or a spot more than half a strike gap beyond the listed strikes, so no strike is ATM (SPEC-29); a key the archived day does not list answers no rows) |
| 409 | `axis_untrusted` (a schema-1 index day, row 28, without `allow_untrusted=1`) |
| 413 | `span_too_large`: a span past its limit, or a `candles` read that ran out of its 15 minutes |
| 422 | `unconfigured` (candles before tickvault has written them, BAR-4: "no candle data"; derived candles with no session in force; no archive configured; `underlyings` before the first reload) |
| 429 | `rate_limited`, with `Retry-After`; `too_many_streams` |
| 500 | `internal` |
| stream `error` event | `too_slow` (the consumer fell behind its buffer; "Archived availability and streams") |

A query the framework cannot read (a required `from`, `to`, `ts`, `timeframe`, `source` or `underlying` left out, a `limit` that is no number) answers `400 bad_request` in this envelope, with the request's id, as does a path that is not UTF-8. So does a `fields` that names a field twice.

## Routes

| Method and path | Query | Returns |
| --- | --- | --- |
| `GET /health` | | `{"status":"ok"\|"unconfigured","version":"…","archive_days":502,"store_days":40,"candles":"unconfigured"}` (counts illustrative). `status` is `unconfigured` while a required variable is unset; `archive_days` appears once the first reload has listed them, `store_days` when a store is configured. Loopback only through nginx; behind Access outside. |
| `GET /api/feed/v1/underlyings` | `from`, `to`, `allow_untrusted=1` | **What can be backtested** (the platform's PRJ-9): the catalogue of the dashboard's `GET /api/v1/market/underlyings` ([http-api](../plans/next/http-api.md) §8), the same object with the same fields, order and reasons, in `data` (`meta.source: "archive"`). Every underlying the archive holds, its kind and exchange from the one classifier, its instruments with their first and last days and day counts, its untrusted days (row 28), and whether each instrument can be backtested over the range, with the reasons when it cannot. `allow_untrusted=1` counts schema-1 index days as usable, as a run's `include_untrusted_days` does, and the object's `include_untrusted_days` says so. The lot sizes, charge rates and sessions it checks are read through the role `ssp_feed`. |
| `GET /api/feed/v1/days` | `source=index:NIFTY\|stocks\|index_fno\|candles`, `from`, `to` | Archived trading days available, each with `expiry` (index chains, from the header), `in_store`, `axis_untrusted` (row 28) and, for a stored day, `seconds`, the frames its `day.json` counts (an archive-only day would need a whole decode to count, so it is absent). No ongoing-capture day is listed. `source=candles` answers `422 unconfigured` until tickvault writes candles (BAR-4). |
| `GET /api/feed/v1/instruments` | `underlying` (**required**) and `date` (alive that archived day) or `expiry` (**one required**); `q` (free text: `NIFTY 25000 CE 2026-10-28`), `kind=IDX\|EQ\|FUT\|OPT\|SFUT\|SOPT`, `limit`, `cursor` | `{"key","kind","exchange","underlying","tradingsymbol"?,"expiry"?,"strike_paise"?,"option_type"?,"first_date"?,"last_date"?,"broker_token"?,"has_seconds","candle_timeframes":[]}`, in key order, at most 1,000 a page. One underlying's contracts that day or that expiry, read from its chain day and from the matrix holdings the scan records hold; there is no list of every contract. A listing without an underlying, or without a date or an expiry, is refused `400 bad_request`, naming what it lacks. `kind` matches exactly: `FUT` lists index futures and `SFUT` stock futures. An `expiry` applies to every kind, so an expiry listing has no spots. `tradingsymbol` is given for `EQ` and `SFUT`; `broker_token` is the Kite token the matrix header holds for the key. `has_seconds` is `true` and `candle_timeframes` empty. |
| `GET /api/feed/v1/instruments?key=…` | `key` alone (one) | One instrument, as a listing row, with its first and last scanned days and its `broker_token`. Any other parameter beside `key` is refused `400 bad_request`, and a key no scanned day holds answers `404 unknown_security`. |
| `GET /api/feed/v1/candles` | `key` (repeated for several, at most 20), `timeframe=1m\|3m\|5m\|10m\|15m\|30m\|60m\|1d`, `from`, `to`, `source=candles\|derived` (default `candles`), `origin`, `format`, `cursor` | Candles whose **close** is in `(from, to]`: `{"ts_open","key","ts_close","open_paise","high_paise","low_paise","close_paise","volume"?,"gapped","partial"}`, `gapped` the seconds missing from the bar, `partial` 1 for a bar a session's end cut. `source=derived` builds from archived seconds (BAR-3), a bar from the seconds after its `ts_open` up to and including its `ts_close`, as a broker's candle (a second holds the last values before it), labels the source and returns only closed bars; `volume` is absent for a spot or VIX. `source=candles` answers `422 unconfigured` until tickvault writes candles (BAR-4), and any other source `400 bad_request`. Derived bars are computed in memory, never persisted; a session's end is the close of the F&O session in force for the instrument's exchange, and with none in force the route answers `422 unconfigured`. A range with no archived day answers no rows. |
| `GET /api/feed/v1/seconds` | `key` (repeated, at most 50), `fields=ltp,bid,ask,bid_qty,ask_qty,volume,oi,…` (**required**, no default), `from`, `to`, `origin`, `format`, `cursor` | Archived per-second rows `{"ts","key",fields…}` at or before `to`, under `data.rows` beside `data.gaps`, the seconds without a frame (`from_ts`, `to_ts`); CSV and Arrow carry the rows alone, and the cursor in `x-next-cursor`. **Only on request** (FEED-1), one archived trading day per request ("Limits and paging"). |
| `GET /api/feed/v1/chain` | `underlying`, `ts` (the second; the latest captured at or before it), `strikes=all\|atm±N`, `greeks=1` | The archived option chain at that second: `{"ts","spot_paise"?,"vix_x100"?,"expiry","forward_paise"?,"strikes":[{"strike_paise","ce":{…},"pe":{…}}]}`, `ce` and `pe` holding the index option's fields below by name. With `greeks=1`, each adds `iv`, `delta`, `gamma`, `theta`, `vega` and `rho`, and the chain `forward_paise`, from `greeks` and the admin's rate in force that day (ENG-7/ENG-8), read through `ssp_feed` and reloaded every minute. With no rate in force, or a quote outside its bounds, they are absent, and `greeks_unknown` names why: `no_risk_free_rate`, `unclassified`, `no_session`, `expired`, `no_forward`, `no_quote`, `no_bid`, `no_ask`, `ask_under_bid`, `under_intrinsic`, `over_upper_bound` or `solver` (`ssp-core::greeks::Unknown::code`, D52). |
| `GET /api/feed/v1/snapshot` | `key` (repeated, at most 200), `fields` (**required**), `ts`, `origin` | Latest archived values at or before `ts` that day, a row per instrument, `{"key","fields":{<field>:{"value","value_ts"}}}`, so stale remains visible; a field with no value that day is left out. |
| `GET /api/feed/v1/stream` | either `key` (repeated, at most 50) with `fields` (**required**), or `underlying` with `strikes=all\|atm±N`; `from`, `to` (an archived day) | Ordered server-sent events from that finished archived range ("Archived availability and streams"), never ongoing capture. DATA's B4 clock control is not this service. |

`fields` for seconds, snapshots and streams are the archive's own column names ([tickvault-archive](../market_data/reference/tickvault-archive.md)), per instrument kind and source:

| Instrument (source) | Fields |
| --- | --- |
| index option (its chain file) | `ltp`, `oi`, `volume`, `buy_quantity`, `sell_quantity`, `bid`, `bid_qty`, `ask`, `ask_qty`, `oi_day_high`, `oi_day_low`, `ohlc_open`, `ohlc_high`, `ohlc_low`, `ohlc_close` |
| index spot (canonical: its chain file) | `spot_price` |
| India VIX (canonical: NIFTY's chain file; another chain by `origin`) | `vix` |
| index spot (`origin=index_fno`), index future, stock, stock future (the matrix files) | `ltp`, `oi`, `volume`, `buy_quantity`, `sell_quantity`, `oi_day_high`, `oi_day_low`, `ohlc_open`, `ohlc_high`, `ohlc_low`, `ohlc_close`; `bid`, `bid_qty`, `ask`, `ask_qty`, which are `depth[0]`'s `bid_price`, `bid_qty`, `ask_price`, `ask_qty`; and `depth`, the five levels, each `bid_price`, `bid_qty`, `bid_orders`, `ask_price`, `ask_qty`, `ask_orders` |

`ohlc_*` are the exchange's day OHLC as tickvault captured them each second, not candles. A field the instrument does not have is refused (`400 unknown_field`), not returned empty.

## Archived availability and streams (FEED-3, FEED-4)

The old ongoing-capture section and its tailer, latency target and raw/archive handover are withdrawn by row 32. No capture folder is mounted, no growing file is watched and no write latency is claimed. An archived day can be served before its transcode exists; the archive is the truth, and the store remains rebuildable. `market_scan` writes each archived source-day's scan record after the close; it assigns nothing.

The SSE route reads a finished archived range, one trading day at most, in timestamp order, with a reader of its own per stream, so a slow consumer delays nobody else.

- **`frame`:** `id` is the frame's `timestamp_unix_ms`; `data` is `{"ts","rows":[…]}` for securities, each row as `seconds` answers it (rows of one timestamp share one event), or the chain route's object, without Greeks, for an `underlying`. With `atm±N`, a frame with no spot, or one whose spot lies more than half a strike gap beyond the listed strikes (SPEC-29), carries an empty `strikes`.
- **`gap`:** `data` is `{"from_ts","to_ts"}`, sent before the next frame for the seconds missing since the last one. It has no id.
- **`end`:** `data` is `{"reason":"range"}` when the range is delivered, or `"shutdown"`.
- **`error`:** `data` is `{"code","message"}`, the last event: `too_slow`, or a refusal met while reading.
- **Resume:** the range starts past `Last-Event-ID`, so nothing is lost or repeated and nothing already sent is read again. A resume past the range ends at once.
- **Bounded:** each stream buffers 1,024 events or 1 MiB, whichever fills first, and reads 1 MiB pages of whole seconds. A reader that finds the buffer still full after 5 seconds stops and the consumer gets `too_slow` after what it had buffered. Reading stops there: the reader never waits longer.
- A request that cannot stream is refused before the stream opens, with the usual statuses: no archived day (`no_data`), an untrusted day (`axis_untrusted`), more than one day (`span_too_large`). The stream ends at the requested range, not at a wall-clock close.

## Limits and paging

| What | Limit |
| --- | --- |
| `candles` span | 1m: 31 days; 3m–15m: 100 days; 30m–60m: 365 days; 1d: 2,000 days (Kite's own spans, as targets) |
| `seconds` span | one trading day per request, ≤ 50 securities |
| `chain` | one second per request |
| `stream` | ≤ 50 securities or one underlying's chain per stream; ≤ 4 open streams per token, ≤ 8 in all, then `429 too_many_streams` (targets) |
| rows per response | 100,000 (JSON and CSV) or 1,000,000 (Arrow); a `seconds` page also ends at 12 MiB of held values (`LimitSettings.page_bytes`), so Arrow rarely reaches its 1,000,000, and a `candles` page at 78,643 rows, that 12 MiB at 160 bytes a bar; beyond either, `meta.next_cursor` or `x-next-cursor` continues where it stopped (`truncated_at: "limit"`) |
| requests | per token: 20 a second, burst 40 (targets); `429` with `Retry-After` |
| concurrency | at most 8 requests in flight in `ssp-feed`, each weighed from its query: up to 32 MiB takes its weight from a 64 MiB pool, at least 16 MiB for `seconds`, `candles`, `chain` and `snapshot`; heavier takes the one large lane, as does a `candles` read past 32 security-days and a query that cannot be read; a listing takes only a slot. The rest wait up to 10 s, then `429` (it has 0.5 CPU, [architecture](../plans/next/architecture.md) §6 "Resources"). A hold outlives a client that left, and lasts until the answer is written. A `candles` read asks before each day whether its client left or its 15 minutes passed (`read_limit`), and a write that takes no byte for 30 s drops the connection (`write_stall`). Open streams do not count against this |

Paging is by cursor only: pass `cursor` back with the same query. JSON carries it in `meta.next_cursor`, CSV and Arrow in the `x-next-cursor` header. `seconds`' cursor is `<ts_ms>-<instrument>`, the last row's time and its place in the request's list, so a reader resumes by position and decodes nothing before it. `instruments`' is the last row's key: the next page starts after it in key order. `candles`' is still a row offset over bars built in memory: each page builds the range's bars again.

## Caching

- **A finished day never changes,** so answers of `seconds`, `candles`, `chain` and `snapshot` carry `Cache-Control: private, max-age=86400` and a strong `ETag`, the hash of the request's URI and the format `Accept` chose, with `Vary: Accept`; `If-None-Match` answers `304` before any read, and takes no hold. Store or archive give the same values, so the store's day version is not part of it.
- **`instruments`, `days` and the catalogue (`underlyings`)** carry `max-age=60`: the catalogue changes when a day is scanned or an admin row changes, and the feed reloads what it is built from every minute.
- **Nothing keeps decoded blocks.** The in-memory LRU of decoded store blocks and candle files is not built: each request opens the store and decodes what it reads. A pass is at most 4 MiB of rows, or the page's bytes when fewer, and reads a column once for every member, and a snapshot walks the store newest first and stops when every field is known, so one with a field unknown all day walks the whole day. A wide read took longer from the store than from the archive in [the report](../market_data/reports/2026-11-04/b10-feed.md), which predates that pass. A group naming a key the stored day lacks reads the archive whole. There is no live tailer. **Derived bars are never persisted:** no file, store block or database row; they are built from archived seconds in memory for each request and are gone when the process restarts.

## Examples

```bash
FEED=https://strategyspace.beonedge.in/api/feed/v1
AUTH=(-H "CF-Access-Client-Id: $SSP_FEED_CLIENT_ID" -H "CF-Access-Client-Secret: $SSP_FEED_CLIENT_SECRET")

curl -s "${AUTH[@]}" "$FEED/days?source=index:NIFTY&from=2026-10-01&to=2026-10-28"
curl -s "${AUTH[@]}" "$FEED/instruments?underlying=NIFTY&q=25000%20CE&date=2026-10-27"
curl -s "${AUTH[@]}" "$FEED/instruments?key=EQ:NSE:M%26M"
curl -s "${AUTH[@]}" "$FEED/candles?key=IDX:NSE:NIFTY&timeframe=5m&from=2026-10-27T09:15:00%2B05:30&to=2026-10-27T11:42:00%2B05:30&source=derived"
curl -s "${AUTH[@]}" "$FEED/seconds?key=OPT:NFO:NIFTY:2026-10-28:2500000:CE&fields=ltp,bid,ask&from=2026-10-27T09:15:00%2B05:30&to=2026-10-27T09:30:00%2B05:30&format=csv"
curl -s "${AUTH[@]}" "$FEED/chain?underlying=NIFTY&ts=2026-10-27T11:42:00%2B05:30&strikes=atm%C2%B110&greeks=1"
curl -sN "${AUTH[@]}" "$FEED/stream?underlying=NIFTY&strikes=atm%C2%B15&from=2026-10-27T09:15:00%2B05:30&to=2026-10-27T09:30:00%2B05:30"
```

The token's id and secret come from the consumer's own configuration; they are shown here as variables only.

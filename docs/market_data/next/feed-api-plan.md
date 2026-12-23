# The market data API (`ssp-feed`): a plan

**Status: proposed 2026-10-29. FEED-1, FEED-2 and the platform's ACC-4 are decided ([decisions.md](../decisions.md)); FEED-3/FEED-4 were replaced by the operator on 2026-10-31 (row 32), and this archive-only correction is published at the permitted DATA close on 2026-11-03. The API serves finished archived days only, up to the requested point in time, OHLC by default and seconds only when asked, behind a Cloudflare Access service token. It never reads an ongoing capture or reaches a broker. Candles wait on tickvault's real files (BAR-4); derived bars from archived seconds stay separate. Since E9 it names instruments by key alone and reads the scan records, never a registry (SID-8). The existing timestamp rule, per-kind fields, canonical `origin`, unknown zero prices and schema-1 refusal (row 28) remain. `underlyings` answers the dashboard's catalogue (PRJ-9), and `ssp_feed` reads five admin tables and the scan records. Built in B10 (`36bd0d1` to `295d667`, measured in `e18b447`, 2026-11-04, and held within its 256 MiB by the second review, `569d3c9` to `54c1326`, 2026-11-05): every route of §4, the gate, the limits, the three formats, the stream and `ssp-feed check`, with [the manual](../../manual/feed-api.md), which holds §2 to §8 as built, and [B10's report](../reports/2026-11-04/b10-feed.md) of the documented requests on `beonedge`. Not built: candles from the FYERS files (`source=candles`, `candle_timeframes`, the candles' mount), and a cache of decoded blocks (§7).** **The candles, and the API's first use, are planned in [E29](../../plans/next/board/e29-feed/README.md) (2026-12-23), which wins wherever this plan still says that candles wait for tickvault or C1 (BAR-4).** This plan describes what is built, and stays in `next/` until E29 is.

## 1. What it is, and what it is not

- **It is** `ssp-feed`, a Rust axum binary in its own container on `127.0.0.1:47451`, behind nginx's `location /api/feed/` ([architecture](../../plans/next/architecture.md) §1). It is **read-only**. It reads, all mounted read-only, through `ssp-core`'s `feed` module:
  - the archive (`/data/archive`);
  - the replay store (`/data/store`);
  - the scan records (`source_days`, written only by `ssp-app`'s `market_scan`, read through `ssp_feed`, [instrument-keys-plan](instrument-keys-plan.md) §3), checked every minute and read again when their count or newest `scanned_at` changes; it no longer reads `/app/data` (the retired registry stays mounted only for a rollback);
  - once E29 builds it, the candle files (`/data/candles`, [candles-plan](candles-plan.md) §3). There is no candles index: days are listed from file names. Today it reads neither.

  These are the same queries the dashboard's charts use. **From the database it reads five admin tables and the scan records and nothing else,** through the read-only role `ssp_feed` (`SSP_FEED_DATABASE_URL`, [architecture](../../plans/next/architecture.md) §5, §7): `risk_free_rates`, `market_sessions` and `special_sessions` for its chains' IV and Greeks, and `lot_sizes` and `charge_rates`, with the sessions, for what can be backtested (`underlyings`, §4). They are reloaded every minute. No users' table is granted to it, and it writes nothing.
- **It is not:**
  - the dashboard's API (that is `ssp-app`'s `/api/v1`, [http-api](../../plans/next/http-api.md));
  - a backtester;
  - a broker feed. **No request reaches a broker,** and nothing is pushed unless a consumer opened a stream (§5).
- **"Up to the requested point in time"** (FEED-1): every data route takes a time `to` (and usually `from`) and answers with what had happened by `to`: candles that had **closed** by `to`, and seconds captured at or before `to`. A consumer drawing a chart "as of 11:42" gets exactly what a screen showed at 11:42, never later data.
- **A day exists only once it is archived** (FEED-3, FEED-4). For an unarchived date `seconds`, `chain`, `snapshot` and `stream` answer `404 no_data`, and `days` and `candles`, which read a range, leave it out. Nothing falls back to an ongoing capture or a broker. Today's data comes from the broker API in the operator's other applications.
- **The market stays open to it:** backtests run through the F&O session unless the admin holds them to the close (the platform's PRJ-6, D8), and the API serves and streams throughout either way.

## 2. Authentication

- **Only applications, only with a service token** (ACC-4, FEED-2). The consumer sends, on every request:

  ```
  CF-Access-Client-Id: <the token's client id>.access
  CF-Access-Client-Secret: <the token's secret>
  ```

- Cloudflare checks them against the feed's Access application (`strategyspace.beonedge.in/api/feed`, Service Auth policy) and forwards the request with `Cf-Access-Jwt-Assertion`.
- **`ssp-feed` verifies that JWT** (the team's keys, `aud` = `SSP_FEED_ACCESS_AUD`, `iss`, `exp`, a non-empty `common_name`) and refuses anything else with `401`.
- The secret never reaches `ssp-feed`. The `common_name` is logged per request, so each consumer's use is visible ([accounts-and-access](../../completed/accounts/accounts-and-access.md) §6).
- A token is created per consuming application, named after it, and revoked when the application is retired. Nothing about tokens lives in this repository.

## 3. Conventions

- **Base path:** `https://strategyspace.beonedge.in/api/feed/v1`.
  - A breaking change becomes `/v2`; `v1` keeps working for one release after `v2` ships (the spirit of RULES.md rule 9).
  - Additive changes (a new field, a new route) stay in `v1`, so **consumers must ignore fields they do not know**.
- **Formats:**
  - JSON by default.
  - Bulk routes (candles, seconds) also answer **Arrow IPC** (`Accept: application/vnd.apache.arrow.stream` or `?format=arrow`) and **CSV** (`?format=csv`: a header row, and IST times as ISO 8601 beside the Unix ms). Either carries the rows alone, with no envelope, and `x-next-cursor` where JSON has `meta.next_cursor` (§6); a `depth` is JSON text in its cell.
  - Streams are server-sent events (§5).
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
  - A price tickvault wrote as `0` is not captured: every price field (`ltp`, `bid`, `ask`, `ohlc_*`, `spot_price`, `vix`, the depth prices) equal to `0` is answered as absent. A quantity, volume or OI of `0` is a value and is returned ([tickvault-archive](../reference/tickvault-archive.md)).
  - A second without a frame and a minute without a candle are not in the response. `seconds` lists the seconds missing between the first and last frames of its range under `data.gaps`, on every JSON page; a candle counts what it lacks in `gapped`; nothing lists a minute with no bar.
- **Identity:**
  - Instruments are addressed by their **key** (SID-8 to SID-10, [instrument-keys-plan](instrument-keys-plan.md) §1), the text form `IDX:NSE:NIFTY`, `EQ:NSE:M&M`, `FUT:NFO:NIFTY:2026-11-27`, `OPT:NFO:NIFTY:2026-11-03:2420000:CE`, `SFUT:…`, `SOPT:…`, as the query parameter `key`, percent-encoded, repeated for several, never a path segment or a comma list. A key that does not parse is `400` with its `KeyError` code (`key_unknown_kind`, `key_malformed`, `key_out_of_range`, `key_kind_mismatch`); an all-digits text is `key_malformed`, and `security_id` is refused ("security_id is retired"). Every row carries its `key`; there is no numeric id.
  - **One canonical source per key** ([instrument-keys-plan](instrument-keys-plan.md) §4): an index spot comes from its own chain file's `spot_price`, India VIX from NIFTY's chain file. Another source is read only when the request names it with `origin` (`origin=index_fno` for the `INDICES_FnO` spot leg, `origin=chain:BANKNIFTY` for VIX from that file), and `meta.origin` always says which source answered.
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
| stream `error` event | `too_slow` (the consumer fell behind its buffer; §5) |

A query the framework cannot read (a required `from`, `to`, `ts`, `timeframe`, `source` or `underlying` left out, a `limit` that is no number) answers `400 bad_request` in this envelope, with the request's id, as does a path that is not UTF-8. So does a `fields` that names a field twice.

## 4. Routes

| Method and path | Query | Returns |
| --- | --- | --- |
| `GET /health` | | `{"status":"ok"\|"unconfigured","version":"…","archive_days":502,"store_days":40,"candles":"unconfigured"}` (counts illustrative). `status` is `unconfigured` while a required variable is unset; `archive_days` appears once the first reload has listed them, `store_days` when a store is configured. Loopback only through nginx; behind Access outside. |
| `GET /api/feed/v1/underlyings` | `from`, `to`, `allow_untrusted=1` | **What can be backtested** (the platform's PRJ-9): the catalogue of the dashboard's `GET /api/v1/market/underlyings` ([http-api](../../plans/next/http-api.md) §8), the same object with the same fields, order and reasons, in `data` (`meta.source: "archive"`). Every underlying the archive holds, its kind and exchange from the one classifier, its instruments with their first and last days and day counts, its untrusted days (row 28), and whether each instrument can be backtested over the range, with the reasons when it cannot. `allow_untrusted=1` counts schema-1 index days as usable, as a run's `include_untrusted_days` does, and the object's `include_untrusted_days` says so. The lot sizes, charge rates and sessions it checks are read through the role `ssp_feed` (§1). Built in B10. |
| `GET /api/feed/v1/days` | `source=index:NIFTY\|stocks\|index_fno\|candles`, `from`, `to` | Archived trading days available, each with `expiry` (index chains, from the header), `in_store`, `axis_untrusted` (row 28) and, for a stored day, `seconds`, the frames its `day.json` counts (an archive-only day would need a whole decode to count, so it is absent). No ongoing-capture day is listed. `source=candles` answers `422 unconfigured` until tickvault writes candles (BAR-4). |
| `GET /api/feed/v1/instruments` | `underlying` (**required**) and `date` (alive that archived day) or `expiry` (**one required**); `q` (free text: `NIFTY 25000 CE 2026-10-28`), `kind=IDX\|EQ\|FUT\|OPT\|SFUT\|SOPT`, `limit`, `cursor` | `{"key","kind","exchange","underlying","tradingsymbol"?,"expiry"?,"strike_paise"?,"option_type"?,"first_date"?,"last_date"?,"broker_token"?,"has_seconds","candle_timeframes":[]}`, in key order, at most 1,000 a page. One underlying's contracts that day or that expiry, read from its chain day and from the matrix holdings the scan records hold; there is no list of every contract. A listing without an underlying, or without a date or an expiry, is refused `400 bad_request`, naming what it lacks. `kind` matches exactly: `FUT` lists index futures and `SFUT` stock futures. An `expiry` applies to every kind, so an expiry listing has no spots. `tradingsymbol` is given for `EQ` and `SFUT`; `broker_token` is the Kite token the matrix header holds for the key. `has_seconds` is `true` and `candle_timeframes` empty. |
| `GET /api/feed/v1/instruments?key=…` | `key` alone (one) | One instrument, as a listing row, with its first and last scanned days and its `broker_token`. Any other parameter beside `key` is refused `400 bad_request`, and a key no scanned day holds answers `404 unknown_security`. |
| `GET /api/feed/v1/candles` | `key` (repeated for several, at most 20), `timeframe=1m\|3m\|5m\|10m\|15m\|30m\|60m\|1d`, `from`, `to`, `source=candles\|derived` (default `candles`), `origin`, `format`, `cursor` | Candles whose **close** is in `(from, to]`: `{"ts_open","key","ts_close","open_paise","high_paise","low_paise","close_paise","volume"?,"gapped","partial"}`, `gapped` the seconds missing from the bar, `partial` 1 for a bar a session's end cut. `source=derived` builds from archived seconds (BAR-3), labels the source and returns only closed bars; `volume` is absent for a spot or VIX. `source=candles` answers `422 unconfigured` until tickvault writes candles (BAR-4), and any other source `400 bad_request`. Derived bars are computed in memory, never persisted; a session's end is the close of the F&O session in force for the instrument's exchange, and with none in force the route answers `422 unconfigured`. A range with no archived day answers no rows. |
| `GET /api/feed/v1/seconds` | `key` (repeated, at most 50), `fields=ltp,bid,ask,bid_qty,ask_qty,volume,oi,…` (**required**, no default), `from`, `to`, `origin`, `format`, `cursor` | Archived per-second rows `{"ts","key",fields…}` at or before `to`, under `data.rows` beside `data.gaps`, the seconds without a frame (`from_ts`, `to_ts`); CSV and Arrow carry the rows alone, and the cursor in `x-next-cursor`. **Only on request** (FEED-1), one archived trading day per request (§6). |
| `GET /api/feed/v1/chain` | `underlying`, `ts` (the second; the latest captured at or before it), `strikes=all\|atm±N`, `greeks=1` | The archived option chain at that second: `{"ts","spot_paise"?,"vix_x100"?,"expiry","forward_paise"?,"strikes":[{"strike_paise","ce":{…},"pe":{…}}]}`, `ce` and `pe` holding the index option's fields below by name. With `greeks=1`, each adds `iv`, `delta`, `gamma`, `theta`, `vega` and `rho`, and the chain `forward_paise`, from `greeks` and the admin's rate in force that day (ENG-7/ENG-8), read through `ssp_feed` and reloaded every minute. With no rate in force, or a quote outside its bounds, they are absent, and `greeks_unknown` names why (D52; the codes are [the manual's](../../manual/feed-api.md)). |
| `GET /api/feed/v1/snapshot` | `key` (repeated, at most 200), `fields` (**required**), `ts`, `origin` | Latest archived values at or before `ts` that day, a row per instrument, `{"key","fields":{<field>:{"value","value_ts"}}}`, so stale remains visible; a field with no value that day is left out. |
| `GET /api/feed/v1/stream` | either `key` (repeated, at most 50) with `fields` (**required**), or `underlying` with `strikes=all\|atm±N`; `from`, `to` (an archived day) | Ordered server-sent events from that finished archived range (§5), never ongoing capture. DATA's B4 clock control is not this service. |

`fields` for seconds, snapshots and streams are the archive's own column names ([tickvault-archive](../reference/tickvault-archive.md)), per instrument kind and source:

| Instrument (source) | Fields |
| --- | --- |
| index option (its chain file) | `ltp`, `oi`, `volume`, `buy_quantity`, `sell_quantity`, `bid`, `bid_qty`, `ask`, `ask_qty`, `oi_day_high`, `oi_day_low`, `ohlc_open`, `ohlc_high`, `ohlc_low`, `ohlc_close` |
| index spot (canonical: its chain file) | `spot_price` |
| India VIX (canonical: NIFTY's chain file; another chain by `origin`) | `vix` |
| index spot (`origin=index_fno`), index future, stock, stock future (the matrix files) | `ltp`, `oi`, `volume`, `buy_quantity`, `sell_quantity`, `oi_day_high`, `oi_day_low`, `ohlc_open`, `ohlc_high`, `ohlc_low`, `ohlc_close`; `bid`, `bid_qty`, `ask`, `ask_qty`, which are `depth[0]`'s `bid_price`, `bid_qty`, `ask_price`, `ask_qty`; and `depth`, the five levels, each `bid_price`, `bid_qty`, `bid_orders`, `ask_price`, `ask_qty`, `ask_orders` |

`ohlc_*` are the exchange's day OHLC as tickvault captured them each second, not candles. A field the instrument does not have is refused (`400 unknown_field`), not returned empty.

## 5. Archived availability and streams (FEED-3, FEED-4)

The old ongoing-capture section and its tailer, latency target and raw/archive handover are withdrawn by row 32. No capture folder is mounted, no growing file is watched and no write latency is claimed. An archived day can be served before its transcode exists; the archive is the truth, and the store remains rebuildable. `market_scan` writes each day's scan record after the close; nothing assigns ids, since a key is spelled from the contract itself (SID-8).

The SSE route reads a finished archived range, one trading day at most, in timestamp order, with a reader of its own per stream, so a slow consumer delays nobody else.

- **`frame`:** `id` is the frame's `timestamp_unix_ms`; `data` is `{"ts","rows":[…]}` for keys, each row as `seconds` answers it (rows of one timestamp share one event), or the chain route's object, without Greeks, for an `underlying`. With `atm±N`, a frame with no spot, or one whose spot lies more than half a strike gap beyond the listed strikes (SPEC-29), carries an empty `strikes`.
- **`gap`:** `data` is `{"from_ts","to_ts"}`, sent before the next frame for the seconds missing since the last one. It has no id.
- **`end`:** `data` is `{"reason":"range"}` when the range is delivered, or `"shutdown"`.
- **`error`:** `data` is `{"code","message"}`, the last event: `too_slow`, or a refusal met while reading.
- **Resume:** the range starts past `Last-Event-ID`, so nothing is lost or repeated and nothing already sent is read again. A resume past the range ends at once.
- **Bounded:** each stream buffers 1,024 events or 1 MiB, whichever fills first, and reads 1 MiB pages of whole seconds. A reader that finds the buffer still full after 5 seconds stops and the consumer gets `too_slow` after what it had buffered. Reading stops there: the reader never waits longer.
- A request that cannot stream is refused before the stream opens, with the usual statuses: no archived day (`no_data`), an untrusted day (`axis_untrusted`), more than one day (`span_too_large`). The stream ends at the requested range, not at a wall-clock close.

## 6. Limits and paging

| What | Limit |
| --- | --- |
| `candles` span | 1m: 31 days; 3m–15m: 100 days; 30m–60m: 365 days; 1d: 2,000 days (Kite's own spans, as targets) |
| `seconds` span | one trading day per request, ≤ 50 keys |
| `chain` | one second per request |
| `stream` | ≤ 50 keys or one underlying's chain per stream; ≤ 4 open streams per token, ≤ 8 in all, then `429 too_many_streams` (targets) |
| rows per response | 100,000 (JSON and CSV) or 1,000,000 (Arrow); a `seconds` page also ends at 12 MiB of held values (`LimitSettings.page_bytes`), so Arrow rarely reaches its 1,000,000, and a `candles` page at 78,643 rows, that 12 MiB at 160 bytes a bar; beyond either, `meta.next_cursor` or `x-next-cursor` continues where it stopped (`truncated_at: "limit"`) |
| requests | per token: 20 a second, burst 40 (targets); `429` with `Retry-After` |
| concurrency | at most 8 requests in flight in `ssp-feed`, each weighed from its query: up to 32 MiB takes its weight from a 64 MiB pool, at least 16 MiB for `seconds`, `candles`, `chain` and `snapshot`; heavier takes the one large lane, as does a `candles` read past 32 key-days and a query that cannot be read; a listing takes only a slot. The rest wait up to 10 s, then `429` (it has 0.5 CPU, [architecture](../../plans/next/architecture.md) §6). A hold outlives a client that left, and lasts until the answer is written. A `candles` read asks before each day whether its client left or its 15 minutes passed (`read_limit`), and a write that takes no byte for 30 s drops the connection (`write_stall`). Open streams do not count against this |

Paging is by cursor only: pass `cursor` back with the same query. JSON carries it in `meta.next_cursor`, CSV and Arrow in the `x-next-cursor` header. `seconds`' cursor is `<ts_ms>-<instrument>`, the last row's time and its place in the request's list, so a reader resumes by position and decodes nothing before it. `instruments`' is the last row's key: the next page starts after it in key order. `candles`' is still a row offset over bars built in memory: each page builds the range's bars again.

## 7. Caching

- **A finished day never changes,** so answers of `seconds`, `candles`, `chain` and `snapshot` carry `Cache-Control: private, max-age=86400` and a strong `ETag`, the hash of the request's URI and the format `Accept` chose, with `Vary: Accept`; `If-None-Match` answers `304` before any read, and takes no hold. Store or archive give the same values, so the store's day version is not part of it.
- **`instruments`, `days` and the catalogue (`underlyings`)** carry `max-age=60`: the catalogue changes when a day is scanned or an admin row changes, and the feed looks at what it is built from every minute.
- **Nothing keeps decoded blocks.** The in-memory LRU of decoded store blocks and candle files is not built: each request opens the store and decodes what it reads. A pass is at most 4 MiB of rows, or the page's bytes when fewer, and reads a column once for every member, and a snapshot walks the store newest first and stops when every field is known, so one with a field unknown all day walks the whole day. A wide read took longer from the store than from the archive in [the report](../reports/2026-11-04/b10-feed.md), which predates that pass. A group naming a key the stored day lacks reads the archive whole. There is no live tailer. **Derived bars are never persisted:** no file, store block or database row; they are built from archived seconds in memory for each request and are gone when the process restarts.

## 8. Examples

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

## 9. Building it

- **`crates/ssp-feed/`:**
  - `main.rs`, `lib.rs` and `config.rs`: configuration, the listener, graceful shutdown (open streams are sent `end` with `"reason":"shutdown"`);
  - `http.rs`, `routes*.rs`, `envelope.rs`, `format.rs`, `limits.rs` and `stream.rs`: routes, the envelope, formats, limits, server-sent events;
  - `gate.rs`: a thin layer over `ssp-core::access`, where the Access JWT check lives once for both services ([architecture](../../plans/next/architecture.md) §2); `ssp-feed` passes its own audience, `SSP_FEED_ACCESS_AUD`;
  - `refresh.rs` and `db.rs`: the minute's reload, and `ssp-app`'s `db/tables.rs` and `admin_rows.rs` taken by `#[path]`, because the feed's image copies `crates/` only and `ssp-app` embeds `migrations/`;
  - `check.rs`: `ssp-feed check`.

  All market logic lives in `ssp-core::feed`, reading archived sources through the existing archive modules and stored days through `StoredSource`. There is no `archive::live`.
- **The image:** `ssp-feed`, non-root uid 10001, read-only root filesystem.
  - Its mounts, all `:ro`, join the compose file in C3: the archive, the store (with the candles index `ssp-app` builds) and the candles when available; the retired registry at `/app/data/registry` stays mounted for a rollback past E9 and is not read. No capture-folder mount. It writes nothing to disk.
  - Started unconfigured, it logs `feed configuration incomplete` and `serving the market data API on 0.0.0.0:47451`, which the export's acceptance run checks ([architecture](../../plans/next/architecture.md) §7).
  - No route falls back to an ongoing capture.
- **The manual:** `docs/manual/feed-api.md` is §2 to §8 as built (`428d578`), with how to run and check the service.

## 10. Tests

In `tests/unit/core/feed/`, `tests/unit/feed/` and `tests/integration/feed/` (RULES.md rule 12), each built in B10. Three clauses hold by construction, with no test of their own: the archive is never written or locked, no route opens a capture folder or a broker path, and derived bars leave no file or row, since the feed has no such path.

- **Up to `to`:** for every route, no candle whose close is after `to` and no second after `to`; `snapshot` returns the latest at or before `ts`, with its `value_ts`.
- **Absent:** a gap in the seconds stays a gap; a missing field is omitted in JSON and null in Arrow and CSV, never `0`; `unknown_field` for a field the instrument lacks.
- **Archived sources:** each segment is read against its own header/axis under the archive's timestamp rule; malformed frames remain refused, never repaired, and the source directory is never written or locked. An unarchived date answers `no_data` without opening a capture folder or broker path.
- **Streams:**
  - `frame` events arrive in order, and `gap` is sent for missing seconds;
  - `Last-Event-ID` resumes with no frame lost or repeated;
  - a consumer that stops reading gets `too_slow` while the others carry on;
  - `end` follows the requested archived range; no ongoing-capture or handover behavior exists.
- **Keys:** every row carries its `key`; a `security_id` parameter or an all-digits key is refused, and a key no scanned day holds answers `404 unknown_security` (SID-8).
- **What can be backtested:** `underlyings` answers, in `data`, the object `ssp-app`'s `GET /api/v1/market/underlyings` answers for the same fixture archive, scan records and admin rows, reason for reason; `allow_untrusted=1` gives what `include_untrusted_days=true` gives; with `ssp_feed`'s grants alone it reads every table it needs, and nothing else.
- **Sources:** an index spot and VIX come from their canonical files with `meta.origin` saying so; `origin=index_fno` reads the spot leg; a day without the canonical file answers `404 no_data` unless `origin` names another.
- **Zeros:** a price written as `0` in a fixture is absent in every format; a volume of `0` is returned as `0`.
- **Schema 1:** a v1 fixture day answers `409 axis_untrusted`, and with `allow_untrusted=1` returns its frames with `meta.axis_untrusted: true`, a v1 frame whose vectors differ in length from the header axis being absent.
- **Derived bars:** `source=derived` returns only bars closed by `to`, built from archived seconds (after each bar's start up to its end) with BAR-3's gap/session-cut flags. Serving them creates no file or database row.
- **Candles before tickvault writes them (BAR-4):** `source=candles` answers `422 unconfigured`; `source=derived` works for finished days and names its source.
- **Formats:** JSON, Arrow and CSV of one query carry identical values.
- **Auth:** the JWT checks of [accounts-and-access](../../completed/accounts/accounts-and-access.md) §8; the dashboard's JWT is refused; `common_name` is logged, and the secret never is.
- **Limits:** a span past its limit answers `413` (`seconds`' one day and 50 keys, `candles`' 1m; the other timeframes by their table); paging by cursor returns every row exactly once, and a page ends at its bytes before its rows; the fifth stream on one token answers `429 too_many_streams`.

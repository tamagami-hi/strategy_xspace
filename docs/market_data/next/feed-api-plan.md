# The market data API (`ssp-feed`): a plan and the manual to be

**Status: proposed 2026-10-29. FEED-1, FEED-2 and the platform's ACC-4 are decided ([decisions.md](../decisions.md)); FEED-3/FEED-4 were replaced by the operator on 2026-10-31 (row 32), and this archive-only correction is published at the permitted DATA close on 2026-11-03. The API serves finished archived days only, up to the requested point in time, OHLC by default and seconds only when asked, behind a Cloudflare Access service token. It never reads an ongoing capture or reaches a broker. Candles wait on tickvault's real files (BAR-4); derived bars from archived seconds stay separate. The existing timestamp rule, per-kind fields, canonical `origin`, unknown zero prices and schema-1 refusal (row 28) remain. `underlyings` answers the dashboard's catalogue (PRJ-9), and `ssp_feed` reads four admin tables. Built so far is only the skeleton, `GET /health` (status/version) and its image (A0). B10 remains unbuilt; this correction changes no environment example, fixture or source.** When built, §3 to §8 move to `docs/manual/feed-api.md`, and the plan to `completed/`.

## 1. What it is, and what it is not

- **It is** `ssp-feed`, a Rust axum binary in its own container on `127.0.0.1:47451`, behind nginx's `location /api/feed/` ([architecture](../../plans/next/architecture.md) §1). It is **read-only**. It reads, all mounted read-only, through `ssp-core`'s `feed` module:
  - the archive (`/data/archive`);
  - the replay store (`/data/store`);
  - the registry (`/app/data/registry`, written only by `ssp-app`, [security-id-plan](security-id-plan.md) §3);
  - the candles (`/data/candles`) and the candles index `ssp-app` builds beside the store ([candles-plan](candles-plan.md) §4).

  These are the same queries the dashboard's charts use. **From the database it reads four admin tables and nothing else,** through the read-only role `ssp_feed` (`SSP_FEED_DATABASE_URL`, [architecture](../../plans/next/architecture.md) §5, §7): `risk_free_rates` and `market_sessions` for its chains' IV and Greeks, and `lot_sizes` and `charge_rates`, with the sessions, for what can be backtested (`underlyings`, §4). They are reloaded every minute. No users' table is granted to it, and it writes nothing.
- **It is not:**
  - the dashboard's API (that is `ssp-app`'s `/api/v1`, [http-api](../../plans/next/http-api.md));
  - a backtester;
  - a broker feed. **No request reaches a broker,** and nothing is pushed unless a consumer opened a stream (§5).
- **"Up to the requested point in time"** (FEED-1): every data route takes a time `to` (and usually `from`) and answers with what had happened by `to`: candles that had **closed** by `to`, and seconds captured at or before `to`. A consumer drawing a chart "as of 11:42" gets exactly what a screen showed at 11:42, never later data.
- **A day exists only once it is archived** (FEED-3, FEED-4). An unarchived date answers `404 no_data`; it never falls back to an ongoing capture or a broker. Today's data comes from the broker API in the operator's other applications.
- **The market stays open to it:** backtests never run during the F&O session (the platform's PRJ-6), but the API serves and streams throughout.

## 2. Authentication

- **Only applications, only with a service token** (ACC-4, FEED-2). The consumer sends, on every request:

  ```
  CF-Access-Client-Id: <the token's client id>.access
  CF-Access-Client-Secret: <the token's secret>
  ```

- Cloudflare checks them against the feed's Access application (`strategyspace.beonedge.in/api/feed`, Service Auth policy) and forwards the request with `Cf-Access-Jwt-Assertion`.
- **`ssp-feed` verifies that JWT** (the team's keys, `aud` = `SSP_FEED_ACCESS_AUD`, `iss`, `exp`, a non-empty `common_name`) and refuses anything else with `401`.
- The secret never reaches `ssp-feed`. The `common_name` is logged per request, so each consumer's use is visible ([accounts-and-access](../../plans/next/accounts-and-access.md) §6).
- A token is created per consuming application, named after it, and revoked when the application is retired. Nothing about tokens lives in this repository.

## 3. Conventions

- **Base path:** `https://strategyspace.beonedge.in/api/feed/v1`.
  - A breaking change becomes `/v2`; `v1` keeps working for one release after `v2` ships (the spirit of RULES.md rule 9).
  - Additive changes (a new field, a new route) stay in `v1`, so **consumers must ignore fields they do not know**.
- **Formats:**
  - JSON by default.
  - Bulk routes (candles, seconds) also answer **Arrow IPC** (`Accept: application/vnd.apache.arrow.stream` or `?format=arrow`) and **CSV** (`?format=csv`: a header row, and IST times as ISO 8601 beside the Unix ms).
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
  - A second without a frame and a minute without a candle are not in the response; `gaps` lists them.
- **Identity:**
  - Instruments are addressed by `security_id`, the platform's own dense id (SID-2), which never changes meaning, or by the canonical `key` ([security-id-plan](security-id-plan.md) §2). Every route that takes one takes the other.
   - The response always carries the `key`, and the `security_id` once the registry holds that archived contract's key. Registration remains `ssp-app`'s, never the feed's.
  - **One canonical source per id** ([security-id-plan](security-id-plan.md) §3): an index spot comes from its own chain file's `spot_price`, India VIX from NIFTY's chain file. Another source is read only when the request names it with `origin` (`origin=index_fno` for the `INDICES_FnO` spot leg, `origin=chain:BANKNIFTY` for VIX from that file), and `meta.origin` always says which source answered.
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
            "request_id": "01JB…" } }
```

Errors:

```json
{ "error": { "code": "span_too_large", "message": "seconds: at most 1 day per request", "request_id": "01JB…" } }
```

| Status | `code` |
| --- | --- |
| 400 | `bad_request`, `bad_time`, `bad_timeframe`, `unknown_field` |
| 401 | `access_required` (no or invalid Access JWT) |
| 404 | `unknown_security`, `no_data` (the security exists, but not on that day) |
| 409 | `axis_untrusted` (a schema-1 index day, row 28, without `allow_untrusted=1`) |
| 413 | `span_too_large` |
| 422 | `unconfigured` (candles before tickvault has written them, BAR-4: "no candle data") |
| 429 | `rate_limited`, with `Retry-After`; `too_many_streams` |
| 500 | `internal` |
| stream `error` event | `too_slow` (the consumer fell behind its buffer; §5) |

## 4. Routes

| Method and path | Query | Returns |
| --- | --- | --- |
| `GET /health` | | `{"status":"ok"\|"unconfigured","version":"…","archive_days":502,"store_days":40,"candles":"unconfigured"}` (counts illustrative). `status` is `unconfigured` while a required variable is unset (`SSP_ARCHIVE_DIR` or `SSP_FEED_DATABASE_URL` since A0); fields after `version` arrive with their readers in B10, not this close. Loopback only through nginx; behind Access outside. |
| `GET /api/feed/v1/underlyings` | `from`, `to`, `allow_untrusted=1` | **What can be backtested** (the platform's PRJ-9): the catalogue of the dashboard's `GET /api/v1/market/underlyings` ([http-api](../../plans/next/http-api.md) §8), the same object with the same fields, order and reasons, in `data` (`meta.source: "archive"`). Every underlying the archive holds, its kind and exchange from the one classifier, its instruments with their first and last days and day counts, its untrusted days (row 28), and whether each instrument can be backtested over the range, with the reasons when it cannot. `allow_untrusted=1` counts schema-1 index days as usable, as a run's `include_untrusted_days` does, and the object's `include_untrusted_days` says so. The lot sizes, charge rates and sessions it checks are read through the role `ssp_feed` (§1). Built in B10. |
| `GET /api/feed/v1/days` | `source=index:NIFTY\|stocks\|index_fno\|candles`, `from`, `to` | Archived trading days available, each with `expiry` (index chains, from the header), `in_store`, `axis_untrusted` (row 28) and, for a stored day, `seconds`, the frames its `day.json` counts (an archive-only day would need a whole decode to count, so it is absent). No ongoing-capture day is listed. |
| `GET /api/feed/v1/instruments` | `q` (free text: `NIFTY 25000 CE 2026-10-28`), `kind=IDX\|EQ\|FUT\|OPT`, `underlying`, `expiry`, `date` (alive that archived day), `limit`, `cursor` | `{"security_id"?,"key","kind","exchange","underlying","tradingsymbol"?,"expiry"?,"strike_paise"?,"option_type"?,"first_date","last_date","has_seconds":true,"candle_timeframes":["1m","5m"]}`. An unregistered archived key is still addressable by `key`. |
| `GET /api/feed/v1/instruments/{security_id or key}` | | One instrument, with the broker token the registry holds for it, its latest (`registry.v1.log` records each change, but the table keeps the newest). |
| `GET /api/feed/v1/candles` | `security_id` or `key` (or several, comma-separated, at most 20), `timeframe=1m\|3m\|5m\|10m\|15m\|30m\|60m\|1d`, `from`, `to`, `source=candles\|derived` (default `candles`), `format` | Candles whose **close** is in `(from, to]`: `{"ts_open","ts_close","open_paise","high_paise","low_paise","close_paise","volume"?,"gapped","partial"}`, `gapped` the seconds missing from the bar, `partial` 1 for a bar a session's end cut. `source=derived` builds from archived seconds (BAR-3), labels the source and returns only closed bars; `volume` is absent for a spot or VIX. `source=candles` answers `422 unconfigured` until tickvault writes candles (BAR-4). Derived bars are computed in memory, never persisted. |
| `GET /api/feed/v1/seconds` | `security_id` or `key` (at most 50), `fields=ltp,bid,ask,bid_qty,ask_qty,volume,oi,…` (**required**, no default), `from`, `to`, `origin`, `format`, `cursor` | Archived per-second rows `{"ts","security_id"?,"key",fields…}` at or before `to`, under `data.rows` beside `data.gaps`, the seconds without a frame (`from_ts`, `to_ts`); CSV and Arrow carry the rows alone. **Only on request** (FEED-1), one archived trading day per request (§6). |
| `GET /api/feed/v1/chain` | `underlying`, `ts` (the second; the latest captured at or before it), `strikes=all\|atm±N` | The archived option chain at that second: `{"ts","spot_paise","vix_x100","expiry","forward_paise","strikes":[{"strike_paise","ce":{…},"pe":{…}}]}`. With `greeks=1`, IV/delta use `greeks` and the admin's rate in force that day (ENG-7/ENG-8), read through `ssp_feed` and reloaded every minute. With no rate in force they are absent. |
| `GET /api/feed/v1/snapshot` | `security_id` or `key` (at most 200), `fields` (**required**), `ts`, `origin` | Latest archived values at or before `ts` that day, each `{"value","value_ts"}` so stale remains visible. |
| `GET /api/feed/v1/stream` | either `security_id` or `key` (at most 50) with `fields` (**required**), or `underlying` with `strikes=all\|atm±N`; `from`, `to` (an archived day) | Ordered server-sent events from that finished archived range (§5), never ongoing capture. DATA's B4 clock control is not this service. |

`fields` for seconds, snapshots and streams are the archive's own column names ([tickvault-archive](../reference/tickvault-archive.md)), per instrument kind and source:

| Instrument (source) | Fields |
| --- | --- |
| index option (its chain file) | `ltp`, `oi`, `volume`, `buy_quantity`, `sell_quantity`, `bid`, `bid_qty`, `ask`, `ask_qty`, `oi_day_high`, `oi_day_low`, `ohlc_open`, `ohlc_high`, `ohlc_low`, `ohlc_close` |
| index spot (canonical: its chain file) | `spot_price` |
| India VIX (canonical: NIFTY's chain file; another chain by `origin`) | `vix` |
| index spot (`origin=index_fno`), index future, stock, stock future (the matrix files) | `ltp`, `oi`, `volume`, `buy_quantity`, `sell_quantity`, `oi_day_high`, `oi_day_low`, `ohlc_open`, `ohlc_high`, `ohlc_low`, `ohlc_close`; `bid`, `bid_qty`, `ask`, `ask_qty`, which are `depth[0]`'s `bid_price`, `bid_qty`, `ask_price`, `ask_qty`; and `depth`, the five levels, each `bid_price`, `bid_qty`, `bid_orders`, `ask_price`, `ask_qty`, `ask_orders` |

`ohlc_*` are the exchange's day OHLC as tickvault captured them each second, not candles. A field the instrument does not have is refused (`400 unknown_field`), not returned empty.

## 5. Archived availability and streams (FEED-3, FEED-4)

The old ongoing-capture section and its tailer, latency target and raw/archive handover are withdrawn by row 32. No capture folder is mounted, no growing file is watched and no write latency is claimed. An archived day can be served before its transcode exists; the archive is the truth, and the store remains rebuildable. `registry_check` assigns keys in archive order after the close.

The SSE route reads a finished archived range, one trading day at most, in timestamp order, with a reader of its own per stream, so a slow consumer delays nobody else.

- **`frame`:** `id` is the frame's `timestamp_unix_ms`; `data` is `{"ts","rows":[…]}` for securities, each row as `seconds` answers it (rows of one timestamp share one event), or the chain route's object for an `underlying`. With `atm±N`, a frame with no spot carries an empty `strikes`.
- **`gap`:** `data` is `{"from_ts","to_ts"}`, sent before the next frame for the seconds missing since the last one. It has no id.
- **`end`:** `data` is `{"reason":"range"}` when the range is delivered, or `"shutdown"`.
- **`error`:** `data` is `{"code","message"}`, the last event: `too_slow`, or a refusal met while reading.
- **Resume:** `Last-Event-ID` skips every frame at or before that `id`, so nothing is lost or repeated.
- **Bounded:** each stream buffers 1,024 events. A reader that finds the buffer still full after 5 seconds stops and the consumer gets `too_slow` after what it had buffered. Reading stops there: the reader never waits longer, and holds a window of an hour's rows at most.
- A request that cannot stream is refused before the stream opens, with the usual statuses: no archived day (`no_data`), an untrusted day (`axis_untrusted`), more than one day (`span_too_large`). The stream ends at the requested range, not at a wall-clock close.

## 6. Limits and paging

| What | Limit |
| --- | --- |
| `candles` span | 1m: 31 days; 3m–15m: 100 days; 30m–60m: 365 days; 1d: 2,000 days (Kite's own spans, as targets) |
| `seconds` span | one trading day per request, ≤ 50 securities |
| `chain` | one second per request |
| `stream` | ≤ 50 securities or one underlying's chain per stream; ≤ 4 open streams per token, ≤ 16 in all, then `429 too_many_streams` (targets) |
| rows per response | 100,000 (JSON) or 1,000,000 (Arrow); beyond that, `meta.next_cursor` continues where it stopped (`truncated_at: "limit"`) |
| requests | per token: 20 a second, burst 40 (targets); `429` with `Retry-After` |
| concurrency | at most 8 requests in flight in `ssp-feed`; the rest wait up to 10 s, then `429` (it has 0.5 CPU, [architecture](../../plans/next/architecture.md) §6); open streams do not count against this |

Paging is by cursor only (opaque, stable): pass `cursor` back with the same query.

## 7. Caching

- **A finished day never changes,** so the data routes' responses carry `Cache-Control: private, max-age=86400` and a strong `ETag`, the hash of the request's path and query; `If-None-Match` answers `304` before any read. Store or archive give the same values, so the store's day version is not part of it.
- **The `instruments` list, `days` and the catalogue (`underlyings`)** carry `max-age=60`: the catalogue changes when a day is registered or an admin row changes, and the feed builds it again every minute.
- `ssp-feed` will keep decoded store blocks and candle files in an in-memory LRU within its 256 MiB. There is no live tailer. **Derived bars are never persisted:** no file, store block or database row; they are built from archived seconds in memory for each request and are gone when the process restarts.

## 8. Examples

```bash
FEED=https://strategyspace.beonedge.in/api/feed/v1
AUTH=(-H "CF-Access-Client-Id: $SSP_FEED_CLIENT_ID" -H "CF-Access-Client-Secret: $SSP_FEED_CLIENT_SECRET")

curl -s "${AUTH[@]}" "$FEED/days?source=index:NIFTY&from=2026-10-01&to=2026-10-28"
curl -s "${AUTH[@]}" "$FEED/instruments?q=NIFTY%2025000%20CE&date=2026-10-27"
curl -s "${AUTH[@]}" "$FEED/candles?security_id=1&timeframe=5m&from=2026-10-27T09:15:00%2B05:30&to=2026-10-27T11:42:00%2B05:30&source=derived"
curl -s "${AUTH[@]}" "$FEED/seconds?security_id=1042&fields=ltp,bid,ask&from=2026-10-27T09:15:00%2B05:30&to=2026-10-27T09:30:00%2B05:30&format=csv"
curl -s "${AUTH[@]}" "$FEED/chain?underlying=NIFTY&ts=2026-10-27T11:42:00%2B05:30&strikes=atm%C2%B110&greeks=1"
curl -sN "${AUTH[@]}" "$FEED/stream?underlying=NIFTY&strikes=atm%C2%B15&from=2026-10-27T09:15:00%2B05:30&to=2026-10-27T09:30:00%2B05:30"
```

The token's id and secret come from the consumer's own configuration; they are shown here as variables only.

## 9. Building it

- **`crates/ssp-feed/`:**
  - `main.rs`: configuration, the listener, graceful shutdown (open streams are sent `end` with `"reason":"shutdown"`);
  - `http/`: routes, the envelope, formats, server-sent events;
  - `auth/`: a thin layer over `ssp-core::access`, where the Access JWT check lives once for both services ([architecture](../../plans/next/architecture.md) §2); `ssp-feed` passes its own audience, `SSP_FEED_ACCESS_AUD`.

  All market logic will live in `ssp-core::feed`, reading archived sources through the existing archive modules. No `archive::live` is planned.
- **The image:** `ssp-feed`, non-root uid 10001, read-only root filesystem.
  - Its mounts, all `:ro`: the archive, the store (with the candles index `ssp-app` builds), the registry at `/app/data/registry` and the candles when available. No capture-folder mount. It writes nothing to disk.
  - Started unconfigured, it logs `feed configuration incomplete` and `serving the market data API on 0.0.0.0:47451`, which the export's acceptance run checks ([architecture](../../plans/next/architecture.md) §7).
  - An unarchived day is `404 no_data`, never an ongoing-capture fallback.
- **The manual:** `docs/manual/feed-api.md` is written from §3 to §8 in the same change that ships the service (RULES.md rule 21).

## 10. Tests

In `tests/unit/core/feed/`, `tests/unit/feed/` and `tests/integration/feed/` (RULES.md rule 12); still B10 work, not tests claimed by this DATA close:

- **Up to `to`:** for every route, no candle whose close is after `to` and no second after `to`; `snapshot` returns the latest at or before `ts`, with its `value_ts`.
- **Absent:** a gap in the seconds stays a gap; a missing field is omitted in JSON and null in Arrow and CSV, never `0`; `unknown_field` for a field the instrument lacks.
- **Archived sources:** each segment is read against its own header/axis under the archive's timestamp rule; malformed frames remain refused, never repaired, and the source directory is never written or locked. An unarchived date answers `no_data` without opening a capture folder or broker path.
- **Streams:**
  - `frame` events arrive in order, and `gap` is sent for missing seconds;
  - `Last-Event-ID` resumes with no frame lost or repeated;
  - a consumer that stops reading gets `too_slow` while the others carry on;
  - `end` follows the requested archived range; no ongoing-capture or handover behavior exists.
- **Archived ids:** a key not yet registered is addressable by `key`, with no invented `security_id`.
- **What can be backtested:** `underlyings` answers, in `data`, the object `ssp-app`'s `GET /api/v1/market/underlyings` answers for the same fixture archive, registry and admin rows, reason for reason; `allow_untrusted=1` gives what `include_untrusted_days=true` gives; with `ssp_feed`'s grants alone it reads every table it needs, and nothing else.
- **Sources:** an index spot and VIX come from their canonical files with `meta.origin` saying so; `origin=index_fno` reads the spot leg; a day without the canonical file answers absent unless `origin` names another.
- **Zeros:** a price written as `0` in a fixture is absent in every format; a volume of `0` is returned as `0`.
- **Schema 1:** a v1 fixture day answers `409 axis_untrusted`, and with `allow_untrusted=1` returns its frames with `meta.axis_untrusted: true`, a v1 frame whose vectors differ in length from the header axis being absent.
- **Derived bars:** `source=derived` returns only bars closed by `to`, built from archived seconds with BAR-3's gap/session-cut flags. Serving them creates no file or database row.
- **Candles before tickvault writes them (BAR-4):** `source=candles` answers `422 unconfigured`; `source=derived` works for finished days and names its source.
- **Formats:** JSON, Arrow and CSV of one query carry identical values.
- **Auth:** the JWT checks of [accounts-and-access](../../plans/next/accounts-and-access.md) §8; the dashboard's JWT is refused; `common_name` is logged, and the secret never is.
- **Limits:** each span limit answers `413`; paging by cursor returns every row exactly once; the fifth stream on one token answers `429 too_many_streams`.

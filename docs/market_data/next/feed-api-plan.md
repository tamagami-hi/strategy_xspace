# The market data API (`ssp-feed`): a plan

**Status: proposed 2026-10-29. FEED-1, FEED-2 and the platform's ACC-4 are decided ([decisions.md](../decisions.md)); FEED-3/FEED-4 were replaced by the operator on 2026-10-31 (row 32), and this archive-only correction is published at the permitted DATA close on 2026-11-03. The API serves finished archived days only, up to the requested point in time, OHLC by default and seconds only when asked, behind a Cloudflare Access service token. It never reads an ongoing capture or reaches a broker. Candles are read from the FYERS files `tools/fyers` writes (E29); derived bars from archived seconds stay separate. Since E9 it names instruments by key alone and reads the scan records, never a registry (SID-8). The existing timestamp rule, per-kind fields, canonical `origin`, unknown zero prices and schema-1 refusal (row 28) remain. `underlyings` answers the dashboard's catalogue (PRJ-9), and `ssp_feed` reads five admin tables and the scan records. Built in B10 (`36bd0d1` to `295d667`, measured in `e18b447`, 2026-11-04, and held within its 256 MiB by the second review, `569d3c9` to `54c1326`, 2026-11-05): every route of §4, the gate, the limits, the three formats, the stream and `ssp-feed check`, with [the manual](../../manual/feed-api.md), which holds §2 to §8 as built, and [B10's report](../reports/2026-11-04/b10-feed.md) of the documented requests on `beonedge`. Candles from the FYERS files (`source=candles`, `candle_timeframes`, `/data/candles`, `GET /indices`, `days?source=candles`, `chain?source=candles`, the year files' day candles) and compressed answers were built in [E29](../../plans/next/board/e29-feed/README.md) T1 to T11 (2026-12-23); the first program to connect is the operator's own research scripts, once its Cloudflare application is made with the operator (FEED-6). Not built: a cache of decoded blocks (§7).** This plan describes what is built; [the manual](../../manual/feed-api.md) holds it as the reader sees it.

## 1. What it is, and what it is not

- **It is** `ssp-feed`, a Rust axum binary in its own container on `127.0.0.1:47451`, behind nginx's `location /api/feed/` ([architecture](../../plans/next/architecture.md) §1). It is **read-only**. It reads, all mounted read-only, through `ssp-core`'s `feed` module:
  - the archive (`/data/archive`);
  - the replay store (`/data/store`);
  - the scan records (`source_days`, written only by `ssp-app`'s `market_scan`, read through `ssp_feed`, [instrument-keys-plan](instrument-keys-plan.md) §3), checked every minute and read again when their count or newest `scanned_at` changes; it no longer reads `/app/data` (the retired registry stays mounted only for a rollback);
  - the candle files (`/data/candles`, [candles-plan](candles-plan.md) §3, `SSP_CANDLES_DIR`): the `1MIN` day files and the `1DAY` year files. There is no candles index: days are listed from file names, and each day's `EQUITY` list, every `INDEX` folder and each stock's chain and futures days are read in the background when the scan records' mark changes.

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

`meta.source` is `store` only when every source of the request read the store, and `candles` when the candle files answered; `refused_frames`, `day_files`, `unread_days` and `unreadable` appear where they apply ([the manual](../../manual/feed-api.md), "The envelope"). `meta.origin` is null when a request's instruments have different origins. `request_id` is a UUID v7.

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
| 413 | `span_too_large`: a span past its limit, too many keys, or `days?source=candles` over 366 days |
| 422 | `unconfigured` (no candle root: "no candle data"; derived candles with no session in force; no archive configured; `underlyings` or `indices` before the first reload); `source_refused` (a candle file the reader refuses whole) |
| 429 | `rate_limited`, with `Retry-After`; `too_many_streams` |
| 500 | `internal` |
| stream `error` event | `too_slow` (the consumer fell behind its buffer; §5) |

A query the framework cannot read (a required `from`, `to`, `ts`, `timeframe`, `source` or `underlying` left out, a `limit` that is no number) answers `400 bad_request` in this envelope, with the request's id, as does a path that is not UTF-8. So does a `fields` that names a field twice.

## 4. Routes

| Method and path | Query | Returns |
| --- | --- | --- |
| `GET /health` | | `{"status":"ok"\|"unconfigured","version":"…","archive_days":502,"store_days":40,"candles":"ok"\|"unreadable"\|"unconfigured"}` (counts illustrative). `status` is `unconfigured` while a required variable is unset; `archive_days` appears once the first reload has listed them, `store_days` when a store is configured. `candles` is `ok` when the root's `1MIN` folder can be listed, `unreadable` when the setting names a folder that cannot, `unconfigured` when unset. Loopback only through nginx; behind Access outside. |
| `GET /api/feed/v1/underlyings` | `from`, `to`, `allow_untrusted=1` | **What can be backtested** (the platform's PRJ-9): the catalogue of the dashboard's `GET /api/v1/market/underlyings` ([http-api](../../plans/next/http-api.md) §8), the same object with the same fields, order and reasons, in `data` (`meta.source: "archive"`). Every underlying the archive holds, its kind and exchange from the one classifier, its instruments with their first and last days and day counts, its untrusted days (row 28), and whether each instrument can be backtested over the range, with the reasons when it cannot. `allow_untrusted=1` counts schema-1 index days as usable, as a run's `include_untrusted_days` does, and the object's `include_untrusted_days` says so. With the candle root set, each entry's `minute_instruments` names what the candle files hold in the range, a stock only the `EQUITY` lists hold is listed with the reason `minutes_only`, and `equity_days_unread` counts the `EQUITY` days whose list is not read yet, all as the dashboard marks them; until the first background walk ends nothing is marked. The lot sizes, charge rates and sessions it checks are read through the role `ssp_feed`. |
| `GET /api/feed/v1/indices` | | Every index with an `INDEX` folder in the candle files, `{"name","exchange","key"?,"first_date","last_date"}`, by exchange and name. `name` is the newest file's header's, since a folder turns a space or `&` into `_`; `key` is absent when the name is longer than a key's 15 characters, so such an index cannot be asked for. Listed in the background; `422 unconfigured` until the first listing. An `IDX` key whose name the classifier does not know is accepted by `candles`, `days?source=candles` and the instruments lookup when this list holds it, and refused `400 key_kind_mismatch` otherwise; `seconds`, `snapshot`, `stream` and `chain` refuse it, and its options are refused. |
| `GET /api/feed/v1/days` | `source=index:NIFTY\|stocks\|index_fno`, `from`, `to`; or `source=candles`, `underlying`, `from`, `to` | **Archived:** trading days available, each with `expiry` (index chains, from the header), `in_store`, `axis_untrusted` (row 28) and, for a stored day, `seconds`, the frames its `day.json` counts (an archive-only day would need a whole decode to count, so it is absent). No ongoing-capture day is listed. **`source=candles`:** the candle files' days of one index or stock (as the catalogue spells it), at most 366 days (`413`): an index's `{"date","spot","chain","vix","futures","expiry"?}`, a stock's `{"date","spot","spot_unknown","chain","futures","expiry"?}`, the words and rows of the dashboard's `GET /api/v1/market/candle-days`. A stock's `spot` is `null` with `spot_unknown` `unread` or `refused` while its day's list is not known, and `false` with `no_cash_candle` when the day's list leaves it out; `expiry` is the chain's. An index `GET /indices` lists but the classifier does not know gets `{"date","spot"}` alone. `meta` adds `unread_days` and `unreadable` (folders that could not be listed, and refused `EQUITY` files). `400` without `underlying` or with it beside another source, `404 unknown_security` for a name with no candle folder and in no list, `422` without the candle root. |
| `GET /api/feed/v1/instruments` | `underlying` (**required**) and `date` or `expiry` (**one required**); `q` (free text: `NIFTY 25000 CE 2026-10-28`), `kind=IDX\|EQ\|FUT\|OPT\|SFUT\|SOPT`, `limit`, `cursor` | `{"key","kind","exchange","underlying","tradingsymbol"?,"expiry"?,"strike_paise"?,"option_type"?,"first_date"?,"last_date"?,"broker_token"?,"has_seconds","candle_timeframes"}`, in key order, at most 1,000 a page, each contract once whichever source holds it. From the archive: its chain day and the matrix holdings the scan records hold. From the candle files: the index's or stock's spot that day (a stock's from its day's list), the futures its `FUTURES` header lists, and both sides of every strike on its chain's axis under the header's expiry. With `expiry` alone the candle chain days of that expiry are the run of days ending on it (walked back from the expiry, stopping at a day of an earlier expiry or after 100 days without one), their strikes united, and the futures of that expiry from the last of them. There is no list of every contract. A listing without an underlying, or without a date or an expiry, is refused `400 bad_request`, naming what it lacks. `kind` matches exactly: `FUT` lists index futures and `SFUT` stock futures. `has_seconds` is a fact: the archive holds the contract on the listed day or a day of the listed expiry; `candle_timeframes` is `["1m","3m","5m","10m","15m","30m","60m","1d"]` when the candle files hold it, else `[]`. `first_date`, `last_date`, `broker_token` (the Kite token the matrix header holds) and `tradingsymbol` (`EQ`, `SFUT`) are the archive's, absent for a contract only the candles hold. |
| `GET /api/feed/v1/instruments?key=…` | `key` alone (one) | One instrument, as a listing row. Held by the archive when a scanned day holds it; by the candle files when an index has its folder, a stock is in a read day's list, or a future or option is listed by the last file on or before its expiry within 100 days. Any other parameter beside `key` is refused `400 bad_request`; a key neither holds answers `404 unknown_security`. |
| `GET /api/feed/v1/candles` | `key` (repeated: at most 100 from the files, 20 derived), `timeframe=1m\|3m\|5m\|10m\|15m\|30m\|60m\|1d`, `from`, `to`, `source=candles\|derived` (default `candles`), `greeks=1` (files), `origin` (derived), `format`, `cursor` | Candles whose **close** is in `(from, to]`: `{"ts_open","key","ts_close","open_paise","high_paise","low_paise","close_paise","volume"?,"oi"?,"gapped","partial","built"?}` and, with `greeks=1`, `iv` (a fraction), `delta`, `gamma`, `theta`, `vega`, FYERS' own or absent. **From the files:** `1m` is FYERS' minute as written, `3m` to `60m` are built from the minutes on a grid from 09:15 IST, `gapped` the seconds of the bar's minutes that hold no candle and `partial` 1 for a future's or option's bar the session's end cut ([the manual](../../manual/feed-api.md) has the cases); `1d` runs from 00:00 IST to the next 00:00, known only from that midnight, and comes from the year file (`built` 0) where one holds the day, a stock with no candle in that day's frame having no day; elsewhere it is built from the day's minutes from 09:15 (`built` 1), and futures and options are always built. `meta.day_files` names the year files' sources (`fyers 1D`, or `fyers 1D+1MIN`, which holds some days built from minutes without saying which). `origin` is refused. **`source=derived`** builds from archived seconds (BAR-3), a bar from the seconds after its `ts_open` up to and including its `ts_close`, labels the source, returns only closed bars and refuses `greeks=1`; `volume` is absent for a spot or VIX; a session's end is the close of the F&O session in force, and with none in force it answers `422 unconfigured`. Any other source is `400 bad_request`. A range with no file or archived day answers no rows. |
| `GET /api/feed/v1/seconds` | `key` (repeated, at most 50), `fields=ltp,bid,ask,bid_qty,ask_qty,volume,oi,…` (**required**, no default), `from`, `to`, `origin`, `format`, `cursor` | Archived per-second rows `{"ts","key",fields…}` at or before `to`, under `data.rows` beside `data.gaps`, the seconds without a frame (`from_ts`, `to_ts`); CSV and Arrow carry the rows alone, and the cursor in `x-next-cursor`. **Only on request** (FEED-1), one archived trading day per request (§6). |
| `GET /api/feed/v1/chain` | `underlying`, `ts` (the second; the latest captured at or before it), `strikes=all\|atm±N`, `greeks=1`, `source=candles` | **Without `source`,** the archived option chain at that second: `{"ts","spot_paise"?,"vix_x100"?,"expiry","forward_paise"?,"strikes":[{"strike_paise","ce":{…},"pe":{…}}]}`, `ce` and `pe` holding the index option's fields below by name. With `greeks=1`, each adds `iv`, `delta`, `gamma`, `theta`, `vega` and `rho`, and the chain `forward_paise`, from `greeks` and the admin's rate in force that day (ENG-7/ENG-8), read through `ssp_feed` and reloaded every minute. With no rate in force, or a quote outside its bounds, they are absent, and `greeks_unknown` names why: `no_risk_free_rate`, `unclassified`, `no_session`, `expired`, `no_forward`, `no_quote`, `no_bid`, `no_ask`, `ask_under_bid`, `under_intrinsic`, `over_upper_bound` or `solver` (`ssp-core::greeks::Unknown::code`, D52). An archived day never falls back to the candles; its `no_data` says `ask source=candles` when the candle files hold that day. **With `source=candles`,** an index's or stock's chain at the last minute whose close is at or before `ts` (none yet: `404 no_data`): `{"ts","expiry","spot_paise"?,"vix_x100"?,"strikes":[…]}`, `ts` the minute's close, each side `open`, `high`, `low`, `close` (paise), `volume`, `oi`, each absent when not known, and `{}` for a leg with no candle; there is no bid or ask. With `greeks=1`: an index's `iv` and `delta` are FYERS' own where the minute has them and computed in the gaps, marked `iv_computed` and `delta_computed`, by the code a run's `fyers` delta uses (the dashboard's own chain shows our IV instead, SRC-16), with `greeks_unknown` naming why when neither; a stock's are FYERS' only, `greeks_unknown: "not_computed"` where it gave none; `gamma`, `theta` and `vega` are FYERS' or absent. A day with a spot and no chain is `404 no_data`, saying so. Never cached. |
| `GET /api/feed/v1/snapshot` | `key` (repeated, at most 200), `fields` (**required**), `ts`, `origin` | Latest archived values at or before `ts` that day, a row per instrument, `{"key","fields":{<field>:{"value","value_ts"}}}`, so stale remains visible; a field with no value that day is left out. With option keys, 200 of them pass 8 KB of URL, which nginx refuses with `414`: ask at most about 150 options a request. |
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
| `candles` span | from the files: any range, in pages; derived: 1m 31 days, 3m–15m 100 days, 30m–60m 365 days, 1d 2,000 days (Kite's own spans, as targets) |
| `candles` keys | from the files ≤ 100, derived ≤ 20 (`413`) |
| `days?source=candles` | ≤ 366 days |
| `seconds` span | one trading day per request, ≤ 50 keys |
| `chain` | one second per request |
| `stream` | ≤ 50 keys or one underlying's chain per stream; ≤ 4 open streams per token, ≤ 8 in all, then `429 too_many_streams` (targets) |
| rows per response | 100,000 (JSON and CSV) or 1,000,000 (Arrow); a `seconds` or `candles` page also ends at 12 MiB of held values (`LimitSettings.page_bytes`), so Arrow rarely reaches its 1,000,000, a candle counting with its key and its cells; beyond either, `meta.next_cursor` or `x-next-cursor` continues where it stopped (`truncated_at: "limit"`). A `candles` page also ends after its 60 s (`page_time`) at a day's end, with `truncated_at: "time"` and a cursor past that day |
| requests | per token: 20 a second, burst 40 (targets); `429` with `Retry-After` |
| concurrency | at most 8 requests in flight in `ssp-feed`, each weighed from its query: up to 32 MiB takes its weight from a 64 MiB pool, at least 16 MiB for `seconds`, derived `candles`, `chain`, `snapshot` and `instruments`, 32 MiB for a `candles` or `chain` read of the candle files; heavier takes the one large lane, as does a derived `candles` read past 32 security-days and a query that cannot be read; another listing takes only a slot. The rest wait up to 10 s, then `429` (it has 0.5 CPU, [architecture](../../plans/next/architecture.md) §6 "Resources"). A hold outlives a client that left, and lasts until the answer is written. A `candles` read asks after each day whether its client left or its 60 s passed (`page_time`), and a write that takes no byte for 30 s drops the connection (`write_stall`). Open streams do not count against this |

Paging is by cursor only: pass `cursor` back with the same query. JSON carries it in `meta.next_cursor`, CSV and Arrow in the `x-next-cursor` header. `seconds`' cursor is `<ts_ms>-<instrument>`, the last row's time and its place in the request's list, so a reader resumes by position and decodes nothing before it. `instruments`' is the last row's key: the next page starts after it in key order. `candles`' is `<ts_open>-<instrument>`, the last row's open time and its place in the request's list, for both sources: the next page starts after it and reads no day before it.

## 7. Caching

- **A finished archived day never changes,** so answers of `seconds`, derived `candles`, the archive's `chain` and `snapshot` carry `Cache-Control: private, max-age=86400` and a weak `ETag` (`W/"…"`), the hash of the request's URI and the format `Accept` chose, with `Vary: accept, accept-encoding`; `If-None-Match` compares weakly and answers `304` before any read, and takes no hold. Store or archive give the same values, so the store's day version is not part of it.
- **The candle files are rewritten** by the downloader's top-ups, so a `candles` or `chain?source=candles` read of them carries `Cache-Control: no-store`, no `ETag`, and never answers `304`.
- **Answers leave compressed** when the client asks (`Accept-Encoding: gzip`, or `zstd`), JSON, CSV and Arrow alike, at the fastest level; `/stream`'s events never are.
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
  - Its mounts, all `:ro`, join the compose file in C3: the archive, the store and the candles (`/data/candles`, E29 T1); the retired registry at `/app/data/registry` stays mounted for a rollback past E9 and is not read. No capture-folder mount. It writes nothing to disk.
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
- **Candles from the files (E29):** without the candle root `source=candles` answers `422 unconfigured`; with it, `candles`, `days`, `instruments`, `chain` and `indices` read the fixture files, and each task's tests are named in [E29](../../plans/next/board/e29-feed/README.md); `source=derived` works for finished days and names its source.
- **Formats:** JSON, Arrow and CSV of one query carry identical values.
- **Auth:** the JWT checks of [accounts-and-access](../../completed/accounts/accounts-and-access.md) §8; the dashboard's JWT is refused; `common_name` is logged, and the secret never is.
- **Limits:** a span past its limit answers `413` (`seconds`' one day and 50 keys, `candles`' 1m; the other timeframes by their table); paging by cursor returns every row exactly once, and a page ends at its bytes before its rows; the fifth stream on one token answers `429 too_many_streams`.

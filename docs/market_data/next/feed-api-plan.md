# The market data API (`ssp-feed`): a plan and the manual to be

**Status: proposed 2026-10-29 by the planning agent. FEED-1 to FEED-4 are decided ([decisions.md](../decisions.md)), and so is the platform's ACC-4. The API is a service of its own for the operator's other applications. It hands over data up to a requested point in time, OHLC by default and per-second only when asked, and is reachable only with a Cloudflare Access service token. Today's session is served, and streamed on request, while tickvault is still capturing it (FEED-3). Candles are read once tickvault has written them (BAR-4). Today's OHLC is derived from the live seconds in memory only (FEED-4). Revised the same day for the readiness reviews: one timestamp rule with the archive, a field table per instrument kind, canonical sources and the `origin` qualifier, prices of `0` read as absent, and schema-1 index days refused unless asked for (row 28). Corrected 2026-10-30 for the platform's PRJ-9: `GET /api/feed/v1/underlyings`, what can be backtested, answers the dashboard's catalogue (§4), and the role `ssp_feed` reads `lot_sizes` and `charge_rates` beside the rates and sessions (§1). Built so far: the `ssp-feed` skeleton, `GET /health` (status and version) and its image (A0, 2026-10-29).** When it is built, §3 to §8 move to `docs/manual/feed-api.md` as the manual consumers read, and this plan moves to `completed/`.

## 1. What it is, and what it is not

- **It is** `ssp-feed`, a Rust axum binary in its own container on `127.0.0.1:47451`, behind nginx's `location /api/feed/` ([architecture](../../plans/next/architecture.md) §1). It is **read-only**. It reads, all mounted read-only, through `ssp-core`'s `feed` module:
  - the archive (`/data/archive`);
  - tickvault's live capture folder (`/live`, `SSP_LIVE_DIR`, §5);
  - the replay store (`/data/store`);
  - the registry (`/app/data/registry`, written only by `ssp-app`, [security-id-plan](security-id-plan.md) §3);
  - the candles (`/data/candles`) and the candles index `ssp-app` builds beside the store ([candles-plan](candles-plan.md) §4).

  These are the same queries the dashboard's charts use. **From the database it reads four admin tables and nothing else,** through the read-only role `ssp_feed` (`SSP_FEED_DATABASE_URL`, [architecture](../../plans/next/architecture.md) §5, §7): `risk_free_rates` and `market_sessions` for its chains' IV and Greeks, and `lot_sizes` and `charge_rates`, with the sessions, for what can be backtested (`underlyings`, §4). They are reloaded every minute. No users' table is granted to it, and it writes nothing.
- **It is not:**
  - the dashboard's API (that is `ssp-app`'s `/api/v1`, [http-api](../../plans/next/http-api.md));
  - a backtester;
  - a broker feed. **No request reaches a broker,** and nothing is pushed unless a consumer opened a stream (§5).
- **"Up to the requested point in time"** (FEED-1): every data route takes a time `to` (and usually `from`) and answers with what had happened by `to`: candles that had **closed** by `to`, and seconds captured at or before `to`. A consumer drawing a chart "as of 11:42" gets exactly what a screen showed at 11:42, never later data.
- **Today's session is served too** (FEED-3), from tickvault's live raw files, read as §5 describes. A `to` later than the latest captured second answers with everything captured so far and says so (`"truncated_at": "capture_in_progress"`, with `as_of_ts` the latest captured second).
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
  - The response always carries the `key`. It carries the `security_id` once the registry holds the key: a contract first seen today gets its id after the close (§5).
  - **One canonical source per id** ([security-id-plan](security-id-plan.md) §3): an index spot comes from its own chain file's `spot_price`, India VIX from NIFTY's chain file. Another source is read only when the request names it with `origin` (`origin=index_fno` for the `INDICES_FnO` spot leg, `origin=chain:BANKNIFTY` for VIX from that file), and `meta.origin` always says which source answered.
- **Schema-1 index days** (row 28) are `axis_untrusted`: a data route reaching one answers `409 axis_untrusted` unless the request adds `allow_untrusted=1`, and then `meta.axis_untrusted` is `true`.

### The envelope

```json
{ "data": … ,
  "meta": { "source": "store" | "archive" | "live" | "candles" | "derived",
            "origin": "chain:NIFTY" | "index_fno" | "stocks" | null,
            "axis_untrusted": false,
            "as_of_ts": 1793165520000,
            "truncated_at": null | "capture_in_progress" | "no_candles_today" | "limit",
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
| 502 | `live_frame_refused` (a complete live frame failed to decode; §5) |
| stream `error` event | `too_slow` (the consumer fell behind its buffer; §5), `live_frame_refused` |

## 4. Routes

| Method and path | Query | Returns |
| --- | --- | --- |
| `GET /health` | | `{"status":"ok"\|"unconfigured","version":"…","archive_days":502,"store_days":40,"live":{"date":"2026-10-29","files":3,"last_ts":…},"candles":"unconfigured"}`. `status` is `unconfigured` while a variable the feed needs is unset (`SSP_ARCHIVE_DIR` or `SSP_FEED_DATABASE_URL` since A0); the fields after `version` arrive with their readers (B10). Loopback only through nginx; behind Access from outside. |
| `GET /api/feed/v1/underlyings` | `from`, `to`, `allow_untrusted=1` | **What can be backtested** (the platform's PRJ-9): the catalogue of the dashboard's `GET /api/v1/market/underlyings` ([http-api](../../plans/next/http-api.md) §8), the same object with the same fields, order and reasons, in `data` (`meta.source: "archive"`). Every underlying the archive holds, its kind and exchange from the one classifier, its instruments with their first and last days and day counts, its untrusted days (row 28), and whether each instrument can be backtested over the range, with the reasons when it cannot. `allow_untrusted=1` counts schema-1 index days as usable, as a run's `include_untrusted_days` does, and the object's `include_untrusted_days` says so. The lot sizes, charge rates and sessions it checks are read through the role `ssp_feed` (§1). Built in B10. |
| `GET /api/feed/v1/days` | `source=index:NIFTY\|stocks\|index_fno\|candles`, `from`, `to` | The trading days available. Each has `seconds`, `expiry` (index chains, from the header's `expiry_date`), `in_store`, `axis_untrusted` (row 28), and `live: true` for a day still being captured. |
| `GET /api/feed/v1/instruments` | `q` (free text: `NIFTY 25000 CE 2026-10-28`), `kind=IDX\|EQ\|FUT\|OPT`, `underlying`, `expiry`, `date` (alive that day), `limit`, `cursor` | `{"security_id"?,"key","kind","exchange","underlying","tradingsymbol"?,"expiry"?,"strike_paise"?,"option_type"?,"first_date","last_date","has_seconds":true,"candle_timeframes":["1m","5m"]}`. `security_id` is absent for a key first seen today (§5). |
| `GET /api/feed/v1/instruments/{security_id or key}` | | One instrument, with the broker tokens seen and their dates. |
| `GET /api/feed/v1/candles` | `security_id` or `key` (or several, comma-separated, at most 20), `timeframe=1m\|3m\|5m\|10m\|15m\|30m\|60m\|1d`, `from`, `to`, `source=candles\|derived` (default `candles`), `format` | Candles whose **close** is in `(from, to]`: `{"ts_open","ts_close","open_paise","high_paise","low_paise","close_paise","volume","oi"?}`. `source=derived` builds them from finished days' seconds (BAR-3) and says so. `source=candles` answers `422 unconfigured` until tickvault has written candles (BAR-4). For today, `source=derived` builds bars from the live seconds (FEED-4) and returns each once it has closed; `source=candles` reaching into today returns up to the last day that has candles, with `truncated_at: "no_candles_today"`. Derived bars, today's or a finished day's, are computed in memory and never written anywhere. |
| `GET /api/feed/v1/seconds` | `security_id` or `key` (at most 50), `fields=ltp,bid,ask,bid_qty,ask_qty,volume,oi,…` (**required**, no default), `from`, `to`, `format` | Per-second rows `{"ts","security_id"?,"key",fields…}` at or before `to`, today included (`source: "live"`). **Only on request** (FEED-1), and limited to one trading day per request (§6). |
| `GET /api/feed/v1/chain` | `underlying`, `ts` (the second; the latest captured at or before it), `strikes=all\|atm±N` | The option chain at that second, today included: `{"ts","spot_paise","vix_x100","expiry","forward_paise","strikes":[{"strike_paise","ce":{…},"pe":{…}}]}`. With `greeks=1`, IV and delta come from `greeks` (ENG-7), using the admin's risk-free rate in force that day (the engine's ENG-8), which `ssp-feed` reads with its read-only role `ssp_feed` (`SSP_FEED_DATABASE_URL`, §1) and reloads every minute ([architecture](../../plans/next/architecture.md)). With no rate in force, they are absent. |
| `GET /api/feed/v1/snapshot` | `security_id` or `key` (at most 200), `ts` | The latest captured values of each at or before `ts`, and the second each came from (`value_ts`), so a stale value is visible as stale. Today included. |
| `GET /api/feed/v1/stream` | either `security_id` or `key` (at most 50) with `fields` (**required**), or `underlying` with `strikes=all\|atm±N` (a chain stream); `from` (optional, a second of today) | **Server-sent events of today's session as it is captured** (§5). Only today; a stream for a finished day is refused with `400 bad_request` (use `seconds`). |

`fields` for seconds, snapshots and streams are the archive's own column names ([tickvault-archive](../reference/tickvault-archive.md)), per instrument kind and source:

| Instrument (source) | Fields |
| --- | --- |
| index option (its chain file) | `ltp`, `oi`, `volume`, `buy_quantity`, `sell_quantity`, `bid`, `bid_qty`, `ask`, `ask_qty`, `oi_day_high`, `oi_day_low`, `ohlc_open`, `ohlc_high`, `ohlc_low`, `ohlc_close` |
| index spot (canonical: its chain file) | `spot_price` |
| India VIX (canonical: NIFTY's chain file; another chain by `origin`) | `vix` |
| index spot (`origin=index_fno`), index future, stock, stock future (the matrix files) | `ltp`, `oi`, `volume`, `buy_quantity`, `sell_quantity`, `oi_day_high`, `oi_day_low`, `ohlc_open`, `ohlc_high`, `ohlc_low`, `ohlc_close`; `bid`, `bid_qty`, `ask`, `ask_qty`, which are `depth[0]`'s `bid_price`, `bid_qty`, `ask_price`, `ask_qty`; and `depth`, the five levels, each `bid_price`, `bid_qty`, `bid_orders`, `ask_price`, `ask_qty`, `ask_orders` |

`ohlc_*` are the exchange's day OHLC as tickvault captured them each second, not candles. A field the instrument does not have is refused (`400 unknown_field`), not returned empty.

## 5. Today's session (FEED-3)

### Where it comes from

tickvault writes each day raw, uncompressed, during the session, then compresses it whole into the archive and removes the raw file once the archive is verified ([tickvault-archive](../reference/tickvault-archive.md)).

- **The live folder.** On the VPS it is `/srv/dev_stack/DATA_DOWNLOADER/MARKET_DATA`, mounted **read-only** at `/live` in `ssp-feed` (`SSP_LIVE_DIR=/live`). The feed reads:
  - `INDICES/<INDEX>/<date>.bin`;
  - `INDICES_FnO/<date>.bin`;
  - `STOCKS/<date>.bin`;
  - each file's axis segments, `<date>.pN.bin`.

  It never reads `_state/` (mode 0700) or `_instruments/`.
- **Checked on 2026-10-29 at 11:12 IST** (`ssh beonedge ls -la …`, read-only): `INDICES/NIFTY/2026-10-29.bin` was 178,897,565 bytes, owner uid 10001, mode 0644, in folders of mode 755. `ssp-feed` runs as uid 10001 (SRC-4) and can read them.
- **Nothing is done to tickvault.** Its files are opened read-only and never written, locked, renamed or signalled. Its ZMQ market data bus (off by default in tickvault's configuration) is not used.

### Reading a file that is still growing

- **One tailer per live file,** in `ssp-core`'s `archive` module (`archive::live`), started on the first request for that file and shared by every request and stream that needs it. It decodes each new frame once, with the archive's decoder.
- **Complete frames only.** A file is `[u32 len][payload]` frames: the header, then one data frame per captured second. The tailer keeps the offset of the next frame and works like this:
  1. It reads the length prefix once at least 4 bytes lie beyond that offset.
  2. It decodes the frame only once `offset + 4 + len` bytes exist.
  3. A prefix whose payload is not fully written is the tail: it is waited for, never read early, and never padded (rule 5).
- **New bytes are noticed** by inotify on the file and its folder, with a stat poll as the fallback.
- **The archive's one rule, applied live** ([tickvault-archive](../reference/tickvault-archive.md), "Order, duplicates and torn records"): frames are ordered by `timestamp_unix_ms`, and within one second the last frame is kept. So a second is **served once it is closed**: when any segment of the day has a complete frame of a later second, or at the end of the session. Target: under 2 s from tickvault's write to the second being served (`-unverified` until measured on `beonedge`).
- **An offset index** (the file offset of every captured second of today, 8 bytes each, about 190 KB a day) is built once, by walking the length prefixes from the start, and extended as frames arrive. `seconds`, `chain` and `snapshot` for today seek through it rather than rescanning.
- **Segments.** tickvault rolls to `<date>.p2.bin` when the board's width changes, and an oscillating board goes back to a segment that already matches, so more than one segment can still be growing.
  - The tailer watches the folder for new segments (dotfiles skipped) and tails every segment of the day.
  - Each frame is decoded against its own segment's header (index chains also against their own per-frame strikes, schema 2).
  - The day is the union of the segments, ordered by timestamp.
  - A frame arriving for a second earlier than one already served (which tickvault's single writer does not produce in normal running) cannot be placed live: it is counted, reported as a `late` event, and not served live. After the close the archive path, which sorts the whole day, is the authority for that second.
- **A complete frame that fails to decode is refused, never repaired:**
  - requests reading it answer `502 live_frame_refused`, naming the file and the offset;
  - streams send an `error` event with the same detail;
  - the feed stops reading that file for the day. The archive reader refuses the same frame, counts it and reads the file's other frames; after the close, the archive path is the authority for the rest of that day.

### Security ids for today

The registry assigns ids in archive order (SID-2), and it is written by `ssp-app`, not by the feed.

- A key already in the registry is served with its `security_id`.
- A key first seen today, such as a new expiry's strikes or a new strike, is served by its canonical `key` alone. It gets its id when the day is archived and the registry appends it after the close, in archive order. A consumer may address any instrument by `key`, so nothing waits for the id.

### Streams

`GET /api/feed/v1/stream` answers `text/event-stream`:

| Event | Data | When |
| --- | --- | --- |
| `frame` | `{"ts","rows":[{"security_id"?,"key",fields…}]}` (or a chain, as `chain` returns it) | Each captured second, as soon as its frame is complete; `id:` is the frame's `ts`. |
| `gap` | `{"from_ts","to_ts"}` | When a new frame shows that seconds were not captured since the previous one; a gap is reported, never filled. |
| `late` | `{"ts","file","offset"}` | A frame for a second already served (above); it is not served live. |
| `heartbeat` | `{"as_of_ts"}` | Every 15 s without a frame, so a consumer can tell a quiet market from a dead connection. |
| `error` | `{"code","file","offset"}` | A refused frame (above); the stream ends. |
| `end` | `{"reason":"session_closed","last_ts"}` | After the F&O session's close in force (`market_sessions`), at the first poll that finds no new complete frame. |

- **Resuming.** A consumer that reconnects with `Last-Event-ID: <ts>`, or with `from`, gets every frame after that second from the file, then the live frames. Nothing is missed or sent twice.
- **A slow consumer.** Each stream has a bounded buffer of 300 frames (a target). A consumer that falls further behind is sent `error` with `code: "too_slow"` and disconnected, and resumes with `Last-Event-ID`. The tailer never waits for a consumer.

### After the close: the handover to the archive

- **While the raw file exists, today is read from it.** Once tickvault has removed it, the day is read from the archive.
- **tickvault removes the raw file only after the archive file is verified** and in place under its final name (written as a dotfile, then renamed). So at any instant at least one complete source exists.
- **No gap, no duplicate.**
  - A request reads its whole answer from one source. A tailer holding the raw file open keeps reading it after the unlink, since Linux keeps an open file readable.
  - A stream has ended at the close before the handover. A consumer resuming with `Last-Event-ID` afterwards is served from the archive, from the next second on.
  - A test proves that both sources give the same frames under the archive's rule (§10).
- **The day joins the store after the close.** `transcode` and `registry_check` run after the session (PRJ-6). Until then, the finished day is served from the archive, `source: "archive"`.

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

- **A finished day never changes,** so its responses carry `Cache-Control: private, max-age=86400` and a strong `ETag` (a hash of the query and the store's day version); `If-None-Match` answers `304`.
- **Anything that touches today** (`source: "live"`) carries `Cache-Control: no-store`, since it changes every second.
- **The `instruments` list and the catalogue (`underlyings`)** carry `max-age=60`: the catalogue changes when a day is registered or an admin row changes, and the feed builds it again every minute.
- `ssp-feed` keeps decoded store blocks and candle files in an in-memory LRU within its 256 MiB. The live tailers keep only their offset indexes and the latest frame of each file. **Derived bars are never written anywhere** (FEED-4): no file, no store block, no database row; they are built in memory for each request and are gone when the process restarts.

## 8. Examples

```bash
FEED=https://strategyspace.beonedge.in/api/feed/v1
AUTH=(-H "CF-Access-Client-Id: $SSP_FEED_CLIENT_ID" -H "CF-Access-Client-Secret: $SSP_FEED_CLIENT_SECRET")

curl -s "${AUTH[@]}" "$FEED/days?source=index:NIFTY&from=2026-10-01&to=2026-10-28"
curl -s "${AUTH[@]}" "$FEED/instruments?q=NIFTY%2025000%20CE&date=2026-10-27"
curl -s "${AUTH[@]}" "$FEED/candles?security_id=1&timeframe=5m&from=2026-10-27T09:15:00%2B05:30&to=2026-10-27T11:42:00%2B05:30&source=derived"
curl -s "${AUTH[@]}" "$FEED/seconds?security_id=1042&fields=ltp,bid,ask&from=2026-10-27T09:15:00%2B05:30&to=2026-10-27T09:30:00%2B05:30&format=csv"
curl -s "${AUTH[@]}" "$FEED/chain?underlying=NIFTY&ts=2026-10-27T11:42:00%2B05:30&strikes=atm%C2%B110&greeks=1"
curl -sN "${AUTH[@]}" "$FEED/stream?underlying=NIFTY&strikes=atm%C2%B15"
```

The token's id and secret come from the consumer's own configuration; they are shown here as variables only.

## 9. Building it

- **`crates/ssp-feed/`:**
  - `main.rs`: configuration, the listener, graceful shutdown (open streams are sent `end` with `"reason":"shutdown"`);
  - `http/`: routes, the envelope, formats, server-sent events;
  - `auth/`: a thin layer over `ssp-core::access`, where the Access JWT check lives once for both services ([architecture](../../plans/next/architecture.md) §2); `ssp-feed` passes its own audience, `SSP_FEED_ACCESS_AUD`.

  All market logic lives in `ssp-core::feed`; the live tailer lives in `ssp-core::archive::live`.
- **The image:** `ssp-feed`, non-root uid 10001, read-only root filesystem.
  - Its mounts, all `:ro`: the archive, the store (with the candles index `ssp-app` builds), the registry at `/app/data/registry`, the candles, and `/live` (`SSP_LIVE_DIR`, the host path from `paths.json`'s `data` section). It writes nothing to disk.
  - Started unconfigured, it logs `feed configuration incomplete` and `serving the market data API on 0.0.0.0:47451`, which the export's acceptance run checks ([architecture](../../plans/next/architecture.md) §7).
  - With `SSP_LIVE_DIR` unset, today is not served: a `to` inside today answers up to the last archived day, and `stream` answers `422 unconfigured`.
- **The manual:** `docs/manual/feed-api.md` is written from §3 to §8 in the same change that ships the service (RULES.md rule 21).

## 10. Tests

In `tests/unit/core/feed/`, `tests/unit/core/archive/` (the live tailer), `tests/unit/feed/` and `tests/integration/feed/` (RULES.md rule 12):

- **Up to `to`:** for every route, no candle whose close is after `to` and no second after `to`; `snapshot` returns the latest at or before `ts`, with its `value_ts`.
- **Absent:** a gap in the seconds stays a gap; a missing field is omitted in JSON and null in Arrow and CSV, never `0`; `unknown_field` for a field the instrument lacks.
- **The live tail:**
  - **Growing file.** A fixture file is grown frame by frame and byte by byte inside a frame. The tailer never returns a partial frame, and returns each complete frame exactly once.
  - **Segments.** Two segments grow alternately, as an oscillating board makes them; frames come out in timestamp order, each decoded against its own segment's header.
  - **The one rule.** Two frames in one second: the later is served, once the second has closed, exactly as the archive path chooses; a frame for an already-served second gives a `late` event and is not served.
  - **Refusal.** A corrupt complete frame gives `502 live_frame_refused`, and the stream's `error` names the file and offset.
  - **Read-only.** The fixture directory is read-only, and the tailer still works, proving it never writes or locks.
- **Streams:**
  - `frame` events arrive in order, and `gap` is sent for missing seconds;
  - `Last-Event-ID` resumes with no frame lost or repeated;
  - a consumer that stops reading gets `too_slow` while the others carry on;
  - `end` follows the close in force.
- **Handover:**
  - The same fixture day is served from the raw file, then from the archive copy after the raw file is removed mid-request. The frames are identical, with no gap and no duplicate.
  - A tailer holding the unlinked file finishes its read.
- **Today's ids:** a key first seen today is served by `key` without a `security_id`, and addressing it by `key` works.
- **What can be backtested:** `underlyings` answers, in `data`, the object `ssp-app`'s `GET /api/v1/market/underlyings` answers for the same fixture archive, registry and admin rows, reason for reason; `allow_untrusted=1` gives what `include_untrusted_days=true` gives; with `ssp_feed`'s grants alone it reads every table it needs, and nothing else.
- **Sources:** an index spot and VIX come from their canonical files with `meta.origin` saying so; `origin=index_fno` reads the spot leg; a day without the canonical file answers absent unless `origin` names another.
- **Zeros:** a price written as `0` in a fixture is absent in every format; a volume of `0` is returned as `0`.
- **Schema 1:** a v1 fixture day answers `409 axis_untrusted`, and with `allow_untrusted=1` returns its frames with `meta.axis_untrusted: true`, a v1 frame whose vectors differ in length from the header axis being absent.
- **Today's candles (FEED-4):** `source=derived` reaching into today answers the bars closed so far, built from the live seconds, equal to the same bars derived from the archive once the day is archived; `source=candles` answers up to the previous day with `truncated_at: "no_candles_today"`. A test checks that serving derived bars creates no file and no database row.
- **Candles before tickvault writes them (BAR-4):** `source=candles` answers `422 unconfigured`; `source=derived` works for finished days and names its source.
- **Formats:** JSON, Arrow and CSV of one query carry identical values.
- **Auth:** the JWT checks of [accounts-and-access](../../plans/next/accounts-and-access.md) §8; the dashboard's JWT is refused; `common_name` is logged, and the secret never is.
- **Limits:** each span limit answers `413`; paging by cursor returns every row exactly once; the fifth stream on one token answers `429 too_many_streams`.

# The market data API (`ssp-feed`): a plan and the manual to be

**Status: proposed 2026-10-29 by the planning agent. FEED-1 and FEED-2 are decided ([decisions.md](../decisions.md)), and so is the platform's ACC-4: a service of its own for the operator's other applications, handing over data up to a requested point in time, OHLC by default and per-second only when asked, reachable only with a Cloudflare Access service token. Open: row 18 (the candle files) and row 19 (today's session), each served with its conservative reading. Nothing is built.** When it is built, §3 to §8 move to `docs/manual/feed-api.md` as the manual consumers read, and this plan to `completed/`.

## 1. What it is, and what it is not

- **It is** `ssp-feed`, a Rust axum binary in its own container on `127.0.0.1:47451`, behind nginx's `location /api/feed/` ([architecture](../../plans/next/architecture.md) §1). It is **stateless and read-only**: it reads the archive (`/data/archive`), the replay store (`/data/store`), the registry and the candles (`/data/candles`), all mounted read-only, through `ssp-core`'s `feed` module, the same queries the dashboard's charts use.
- **It is not** the dashboard's API (that is `ssp-app`'s `/api/v1`, [http-api](../../plans/next/http-api.md)), not a backtester, and not a live broker feed: **no request reaches a broker**, and nothing is pushed unasked.
- **"Up to the requested point in time"** (FEED-1): every data route takes a time `to` (and usually `from`) and answers with what had happened by `to`: candles that had **closed** by `to`, seconds captured at or before `to`. A consumer drawing a chart "as of 11:42" gets exactly what a screen showed at 11:42, never later data.
- **Row 19's conservative reading:** only finished, archived days are served. A `to` inside today answers with data up to the last archived day and says so (`"truncated_at": "last_archived_day"`).

## 2. Authentication

- **Only applications, only with a service token** (ACC-4, FEED-2). The consumer sends, on every request:

  ```
  CF-Access-Client-Id: <the token's client id>.access
  CF-Access-Client-Secret: <the token's secret>
  ```

- Cloudflare checks them against the feed's Access application (`strategyspace.beonedge.in/api/feed`, Service Auth policy) and forwards the request with `Cf-Access-Jwt-Assertion`. **`ssp-feed` verifies that JWT** (the team's keys, `aud` = `SSP_FEED_ACCESS_AUD`, `iss`, `exp`, a non-empty `common_name`) and refuses anything else with `401`. The secret never reaches `ssp-feed`; the `common_name` is logged per request, so each consumer's use is visible ([accounts-and-access](../../plans/next/accounts-and-access.md) §6).
- A token is created per consuming application, named after it, and revoked when it is retired; nothing about tokens lives in this repository.

## 3. Conventions

- **Base path:** `https://strategyspace.beonedge.in/api/feed/v1`. A breaking change becomes `/v2`; `v1` keeps working for one release after `v2` ships (RULES.md rule 9's spirit). Additive changes (a new field, a new route) stay in `v1`, so **consumers must ignore fields they do not know**.
- **Formats:** JSON by default. Bulk routes (candles, seconds) also answer **Arrow IPC** (`Accept: application/vnd.apache.arrow.stream` or `?format=arrow`) and **CSV** (`?format=csv`, a header row, IST times as ISO 8601 beside the Unix ms).
- **Numbers:** prices as **integer paise** (`*_paise`, i64), quantities and OI as integers, India VIX ×100 (`vix_x100`), as the archive stores them. A consumer divides by 100 for rupees. No float price is ever sent.
- **Times:** `ts` is Unix milliseconds (UTC epoch). Query times accept Unix ms or ISO 8601 with an offset (`2026-10-28T11:42:00+05:30`); a bare date means 00:00 IST. Trading dates are IST `YYYY-MM-DD`.
- **Absent is absent:** a field not captured is omitted (JSON) or null (Arrow, CSV), never `0`; a second without a frame and a minute without a candle are not in the response, and `gaps` lists them (RULES.md rule 5).
- **Identity:** instruments are addressed by `security_id`, the platform's own dense id (SID-2), which never changes meaning; the response always carries the canonical `key` too.

### The envelope

```json
{ "data": … ,
  "meta": { "source": "store" | "archive" | "candles" | "derived",
            "as_of_ts": 1793165520000,
            "truncated_at": null | "last_archived_day" | "limit",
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
| 404 | `unknown_security`, `no_data` (the security exists but not on that day) |
| 413 | `span_too_large` |
| 422 | `unconfigured` (candles before row 18 is answered: "no candle data") |
| 429 | `rate_limited`, with `Retry-After` |
| 500 | `internal` |

## 4. Routes

| Method and path | Query | Returns |
| --- | --- | --- |
| `GET /health` | | `{"status":"ok","archive_days":502,"store_days":40,"candles":"unconfigured"}` (loopback only through nginx; behind Access from outside) |
| `GET /api/feed/v1/days` | `source=index:NIFTY|stocks|index_fno|candles`, `from`, `to` | the trading days available, each with `seconds`, `expiry` (index chains), `in_store` |
| `GET /api/feed/v1/instruments` | `q` (free text: `NIFTY 25000 CE 2026-10-28`), `kind=IDX|EQ|FUT|OPT`, `underlying`, `expiry`, `date` (alive that day), `limit`, `cursor` | `{"security_id","key","kind","exchange","underlying","tradingsymbol"?,"expiry"?,"strike_paise"?,"option_type"?,"first_date","last_date","has_seconds":true,"candle_timeframes":["1m","5m"]}` |
| `GET /api/feed/v1/instruments/{security_id}` | | one instrument, with the broker tokens seen and their dates |
| `GET /api/feed/v1/candles` | `security_id` (or several, comma-separated, at most 20), `timeframe=1m|3m|5m|10m|15m|30m|60m|1d`, `from`, `to`, `source=candles|derived` (default `candles`), `format` | candles whose **close** is in `(from, to]`: `{"ts_open","ts_close","open_paise","high_paise","low_paise","close_paise","volume","oi"?}`; `source=derived` builds them from seconds (BAR-3) and says so; `source=candles` answers `422 unconfigured` until row 18 |
| `GET /api/feed/v1/seconds` | `security_id` (at most 50), `fields=ltp,bid,ask,bid_qty,ask_qty,volume,oi,…` (**required**, no default), `from`, `to`, `format` | per-second rows `{"ts","security_id",fields…}` at or before `to`; **only on request** (FEED-1) and limited to one trading day per request (§5) |
| `GET /api/feed/v1/chain` | `underlying`, `ts` (the second; the latest captured at or before it), `strikes=all|atm±N` | the option chain at that second: `{"ts","spot_paise","vix_x100","expiry","forward_paise","strikes":[{"strike_paise","ce":{…},"pe":{…}}]}`, IV and delta from `greeks` (ENG-7) when `greeks=1` |
| `GET /api/feed/v1/snapshot` | `security_id` (at most 200), `ts` | the latest captured values of each at or before `ts` and the second each came from (`value_ts`), so a stale value is visible as stale |

`fields` for seconds are the archive's own columns ([tickvault-archive](../reference/tickvault-archive.md)): for an option `ltp`, `bid`, `bid_qty`, `ask`, `ask_qty`, `volume`, `oi`, `buy_quantity`, `sell_quantity`, `oi_day_high`, `oi_day_low`, `day_open`, `day_high`, `day_low`, `day_close`; for stocks and futures also `depth` (five levels each side). A field the instrument does not have is refused (`400 unknown_field`), not returned empty.

## 5. Limits and paging

| What | Limit |
| --- | --- |
| `candles` span | 1m: 31 days; 3m–15m: 100 days; 30m–60m: 365 days; 1d: 2,000 days (Kite's own spans, as targets) |
| `seconds` span | one trading day per request, ≤ 50 securities |
| `chain` | one second per request |
| rows per response | 100,000 (JSON) or 1,000,000 (Arrow); beyond, `meta.next_cursor` continues where it stopped (`truncated_at: "limit"`) |
| requests | per token: 20 a second, burst 40 (targets), `429` with `Retry-After` |
| concurrency | at most 8 requests in flight in `ssp-feed`, the rest wait up to 10 s, then `429` (it has 0.5 CPU, [architecture](../../plans/next/architecture.md) §6) |

Paging is by cursor only (opaque, stable): pass `cursor` back with the same query.

## 6. Caching

- Data for a finished day never changes, so those responses carry `Cache-Control: private, max-age=86400` and a strong `ETag` (a hash of the query and the store's day version); `If-None-Match` answers `304`.
- Responses that touch row 19's truncation or the `instruments` list carry `max-age=60`.
- `ssp-feed` keeps decoded store blocks and candle files in an in-memory LRU within its 256 MiB.

## 7. Examples

```bash
FEED=https://strategyspace.beonedge.in/api/feed/v1
AUTH=(-H "CF-Access-Client-Id: $SSP_FEED_CLIENT_ID" -H "CF-Access-Client-Secret: $SSP_FEED_CLIENT_SECRET")

curl -s "${AUTH[@]}" "$FEED/days?source=index:NIFTY&from=2026-10-01&to=2026-10-28"
curl -s "${AUTH[@]}" "$FEED/instruments?q=NIFTY%2025000%20CE&date=2026-10-27"
curl -s "${AUTH[@]}" "$FEED/candles?security_id=1&timeframe=5m&from=2026-10-27T09:15:00%2B05:30&to=2026-10-27T11:42:00%2B05:30&source=derived"
curl -s "${AUTH[@]}" "$FEED/seconds?security_id=1042&fields=ltp,bid,ask&from=2026-10-27T09:15:00%2B05:30&to=2026-10-27T09:30:00%2B05:30&format=csv"
curl -s "${AUTH[@]}" "$FEED/chain?underlying=NIFTY&ts=2026-10-27T11:42:00%2B05:30&strikes=atm%C2%B110&greeks=1"
```

The token's id and secret come from the consumer's own configuration; they are shown here as variables only.

## 8. Building it

- `crates/ssp-feed/`: `main.rs` (configuration, the listener, graceful shutdown), `http/` (routes, the envelope, formats), `auth/` (the Access JWT, shared code with `ssp-app` through a small module in `ssp-core` or duplicated if smaller; the build decides and records it), all market logic in `ssp-core::feed`.
- The image: `ssp-feed`, non-root uid 10001, read-only root filesystem; started unconfigured it logs `feed configuration incomplete` and `serving the market data API on 0.0.0.0:47451`, which the export's acceptance run checks ([architecture](../../plans/next/architecture.md) §7).
- `docs/manual/feed-api.md` is written from §3–§7 in the same change that ships the service (RULES.md rule 21).

## 9. Tests

In `tests/feed/` and `tests/core/feed/`:

- **Up to `to`:** no candle whose close is after `to`, no second after `to`, for every route; `snapshot` returns the latest at or before `ts` with its `value_ts`.
- **Absent:** a gap in the seconds stays a gap; a missing field is omitted in JSON and null in Arrow and CSV, never `0`; `unknown_field` for a field the instrument lacks.
- **Truncation:** a `to` inside today answers up to the last archived day with `truncated_at` (row 19).
- **Candles before row 18:** `source=candles` answers `422 unconfigured`; `source=derived` works and names its source.
- **Formats:** JSON, Arrow and CSV of one query carry identical values.
- **Auth:** the JWT checks of [accounts-and-access](../../plans/next/accounts-and-access.md) §8; the dashboard's JWT is refused; `common_name` is logged and the secret never is.
- **Limits:** each span limit answers `413`; paging by cursor returns every row exactly once.

# E29, part 3: what exists, the minute chain, the other indices

T6 to T11 of [the plan](README.md). Each route is under `/api/feed/v1`. A listing keeps today's `Cache-Control: private, max-age=60`.

## T6: which stocks each day lists, and the days

**The stocks.** A stock's cash candles share one file a day, and only its header says who is in it. `market_scan` has read each header already and keeps the list as that day's `candle` scan record (SID-8). The API holds them in memory as `ssp-core/src/candles/equity.rs`' `EquityLists`: one name table and a bit a stock a day, about 1.5 MB for nine years (estimate).

- **Read them one row at a time.** `equity_records_after` (`ssp-app/src/db/source_days.rs`) collects every day's list first: about 2,200 days of up to 2,400 keys, some 200 MB (estimate), which the API's 256 MiB cannot hold. Add `fold_equity(pool, after, each)` beside it, over `sqlx`'s `fetch`, as `fold_matrix` does. Move `equity_records_after`'s one caller, `ssp-app/src/http/stock_lists.rs`, to it and remove the old function, so there is one query.
- **When:** in the background after the first reload, then whenever the scan records' mark changes, from the newest `scanned_at` read. Until the first read ends, a stock's spot is unknown, never absent.
- The role `ssp_feed` may read `source_days` already.

**`GET /days?source=candles`**

| | |
| --- | --- |
| **Request** | `underlying` (an index or a stock, as the catalogue spells it), `from`, `to`, at most 366 days (`413 span_too_large`) |
| **Row** | `{"date","spot","chain","futures","vix"?,"expiry"?}`; `vix` for an index; `expiry` is the chain's, when it has one that day. A stock's `spot` is `null` with `spot_unknown` `unread` or `refused` while its day's list is not known, and `no_cash_candle` beside `false` |
| **Built from** | `candles::calendar::index_days` or `stock_days`, `EquityLists::held`, and `chain_expiries` for the range's chain days: the same code and the same words as the dashboard's `GET /market/candle-days` ([http-api](../../http-api.md) §8) |
| **`meta`** | `source: "candles"`, `unread_days`, `unreadable` (folders that could not be listed) |
| **Errors** | `400` without `underlying`; `404 unknown_security` for a name with no candle folder and in no list; `422 unconfigured` without the setting |

`underlying` beside another `source` is refused `400`, not ignored. `source=index:…`, `stocks` and `index_fno` stay as they are.

**Tests first.** `tests/integration/feed/days.rs`: an index and a stock over the fixtures equal the dashboard route's answer in every field both have; an unread day is `null`; a day whose record was refused says so; 367 days are refused. `tests/unit/app/`'s stock-list tests stay green through `fold_equity`. `tests/integration/feed_memory`: 2,300 records of 2,400 stocks loaded, under the ceiling. Control: collect the rows first, and the ceiling breaks.

## T7: instruments, truthfully

`GET /instruments` keeps its form: `underlying` with `date` or `expiry`, or `key` alone. A row's two fixed fields become facts:

- **`has_seconds`:** the archive holds the contract on the listed day, or on a day of the listed expiry.
- **`candle_timeframes`:** `["1m","3m","5m","10m","15m","30m","60m","1d"]` when the candle files hold it, else `[]`.
- `first_date`, `last_date` and `broker_token` stay the archive's, and are absent for a contract only the candles hold.

**With `date`,** the candle files of that day add, to the archive's contracts: the index's or stock's spot, the futures its `FUTURES` header lists, and both sides of every strike on its chain's axis, under the header's expiry. A stock's spot comes from its day's list (T6). One row per key, whichever source holds it, in key order as now.

**With `expiry` alone,** the chain days of that expiry are the run of days ending on it. Walk back from the expiry's own date reading `chain_header`, stop at the first day whose expiry is an earlier one, and unite their strikes. Skip days without a file; stop after 100 days without a match. Futures of that expiry come from the last of those days' headers.

**With `key`:** the row, when either source holds it. An index: its folder. A stock: `EquityLists::knows`. A future or an option: the last file on or before its expiry, within the same 100 days, that lists it. Else `404 unknown_security`.

An unclassified index's folder is T9's. `kind`, `q`, `limit` and `cursor` work over the joined list. The route now reads files, so `held.rs` weighs it 16 MiB.

**Tests first.** `tests/integration/feed/instruments.rs`: a day both sources hold lists each contract once with both facts true; a 2024 day lists candle contracts with `has_seconds: false`; a stock option is listed as `SOPT`; an expiry's strikes are the union over its days; paging in key order across both sources loses and repeats nothing; the lookups, and one of a strike off every axis, `404`.

## T8: the option chain at a minute

`GET /chain?source=candles`. Without `source` the route is as today: the archive's second.

| | |
| --- | --- |
| **Request** | `underlying` (an index or a stock), `ts`, `strikes=all \| atm±N`, `greeks=1` |
| **Which minute** | the last one whose close is at or before `ts`, that day. None yet: `404 no_data` |
| **Answer** | `{"ts","expiry","spot_paise"?,"vix_x100"?,"strikes":[{"strike_paise","ce":{…},"pe":{…}}]}`, `ts` the minute's close |
| **A side** | `open`, `high`, `low`, `close` (paise), `volume`, `oi`, each absent when not known; with `greeks=1`, `iv` (a fraction), `delta`, `gamma`, `theta`, `vega` |
| **`meta`** | `source: "candles"`, `as_of_ts`, `refused_frames` |

- There is **no bid or ask**, and none is made up.
- **IV and delta, for an index:** `CandleReplayDay::open_index` with `close_greeks::CandleGreeks`, the code a run's `fyers` delta uses (SRC-16; the dashboard's own chain shows our IV instead since 2026-12-29): FYERS' own where the minute has them, worked out in the gaps and marked `iv_computed` and `delta_computed`, and `greeks_unknown` naming why when neither. `gamma`, `theta` and `vega` are FYERS' own or absent.
- **For a stock:** `read_chain`, FYERS' own values only, and `greeks_unknown: "not_computed"` where it gave none.
- `atm±N` uses `view::atm::atm_of` on the minute's spot, with its rule for a spot beyond the strikes (SPEC-29).
- A day with a spot and no chain is `404 no_data`, saying so. An archived day asked without `source` never falls back to the candles; its `no_data` message names `source=candles` when that file exists.
- Never cached (T3). Weight 32 MiB.

**Tests first.** `tests/unit/feed/routes_chain.rs`, new: every strike and side equal the fixture's minute; a request at 10:00:30 gives the minute closed at 10:00; at 09:15:30 there is none; the index's IV and delta equal `CandleGreeks`' for the same minute, computed marks included (the dashboard's chain asks it too, `ssp-app/src/replay/candle_series.rs`); a leg with no candle is an empty side; a stock's chain; `atm±2` at the axis' edge.

## T9: the other indices

`IDX:NSE:NIFTYIT` is refused today because the classifier knows seven indices, and it must stay so: the classifier decides what can be backtested, and SRC-18 keeps such an index out of the underlyings until the builder takes one. **Nothing in `exchange.rs` or `instrument/` changes.** The API alone serves its candles.

**`GET /indices`**, new:

- Every index with an `INDEX` folder: `{"name","exchange","key"?,"first_date","last_date"}`, ordered by exchange and name.
- `name` is the one in its newest file's header, since a folder's name turns a space or `&` into `_`.
- `key` is absent when the name is longer than a key's 15 characters (77 of 194). Such an index cannot be asked for, and the answer says it by leaving the key out.
- Listed in the background when the scan records' mark changes, and kept in memory (194 rows). Before the first listing it answers `422 unconfigured`, as `underlyings` does.

**Its candles:** where the files are read (T3's `candles`, T6's `days`, T7's lookup), an `IDX` key whose name the classifier does not know is accepted when `GET /indices` lists that key; otherwise `400 key_kind_mismatch`, as now. `seconds`, `snapshot`, `stream` and `chain` go on refusing it. `days` gives it `spot` alone.

An index whose options exist but which the classifier does not know (NIFTYNXT50, NIFTYFPI150 on the NSE, FOCIT on the BSE) is served as a spot only. Its options are refused as today.

**Tests first.** Over the fixture's `NIFTY100`: listed with its name and dates; its candles answered; its option refused; `seconds` refuses it; a made-up `IDX:NSE:NOSUCH` is refused; a name with a space comes from the header, not the folder; a name of 16 characters has no key.

## T10: the catalogue says what has minutes

`GET /underlyings` is described as the dashboard's object, and lacks its `minutes`. Mark it with the same functions `ssp-app/src/catalogue.rs` uses: `chain_underlyings`, `stock_derivative_days`, and `catalogue::sources::with_minutes` and `with_stock_minutes`, the stocks from T6's lists, called as `Catalogues::answer` calls them, `from` and `to` included.

The folders are walked in the background when the scan records' mark changes, never in a request: three folders for each of about 3,000 stocks, of which about 220 exist. The dates kept are about 5 MB (estimate).

**Tests first.** `tests/integration/feed/tables.rs` compares the two objects field by field already; give both the candle fixtures. A stock only the `EQUITY` lists hold is there with `minutes_only`; a range narrows `minute_instruments`.

## T11: answers leave compressed

A year of one index's minutes is about 18 MB of JSON. Cloudflare compresses JSON for the client, never CSV or Arrow, and the server's own upload to Cloudflare is not compressed at all. E13 did this for the dashboard.

- `tower_http::compression::CompressionLayer`, already in the workspace, at its fastest level, outside `tagged` and `held`, on every route but `/stream` (its default rule leaves server-sent events alone; a test holds it to that).
- The `ETag` becomes weak (`W/"…"`), since two encodings now share it, and `If-None-Match` compares weakly. `Vary` names `accept` and `accept-encoding`.

**Tests first.** A client that asks for gzip gets it for JSON, CSV and Arrow, and the unpacked bytes equal the plain answer's; one that does not ask gets it plain; the stream is never compressed and its first event arrives before its last is written; `304` still works. The memory test runs with gzip asked for.

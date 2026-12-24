# E29: the market data API serves the candles, and goes live

**Status:** written 2026-12-23 by the local session for the cloud agent, against the code at release 1.6.0. **Built, and on live in 1.7.0, connected to nobody:** T1 to T12 landed on 2026-12-24 (`c5e7c0d6` to `5173fe60`, the review's fixes `2857b053` to `654e508c`), and T13, the CI and [the check over the server's real files](../../../../market_data/reports/2026-12-24/e29-feed.md), the same day. **Open:** T14 and T15. It came after [E28](../e28-mcp/README.md) (row 54). **The operator, 2026-12-23: build it first, and decide afterwards which program connects and who may use the data** (FEED-5; decisions 2 and 4 [below](#decisions-for-the-operator)). **Decided on 2026-12-24 (FEED-6), both as recommended:** the operator's own research scripts first, and only programs the operator alone uses; Cloudflare is set up later, with the operator. So T1 to T12 are built as written, connected to nobody. Decision 3 is answered yes (ENG-15), so T5 is built with the rest.

| File | Holds |
| --- | --- |
| [data.md](data.md) | what data there is today, what the API reaches of it, what it cannot; every figure with how it was read |
| [candles.md](candles.md) | T1 to T5: the mount, the reader, the `candles` route, longer bars, day candles |
| [listings-and-chain.md](listings-and-chain.md) | T6 to T11: days, instruments, the minute chain, the other indices, the catalogue, compressed answers |
| [live.md](live.md) | T12 to T15: the documents, the checks and measurements, going live, the close |

Paths without a crate are under `crates/ssp-feed/src/`. `ssp-core/src/` and `ssp-app/src/` are under `crates/`. Test paths start at `tests/`.

## The goal, in the operator's words

- **2026-10-29** (FEED-1, as recorded): a service of its own, for the operator's other applications, that hands over data up to a requested point in time. OHLC by default, per-second data only when asked.
- **2026-10-31** (FEED-3, FEED-4): "A day exists for StrategySpace once its file is in the archive." Finished days only; today's data comes from the broker in the other applications.
- **2026-12-15:** "ask the subagent to actually work with historical data only and no need to work with the live data, cause its for the feed. it should focus only with the /srv/data/DATA_DOWNLOADER folder which actually contains all the data."
- **2026-12-17:** the audit of that folder, made before the registry was removed, "needs re-auditing and planning", at halt until asked for.
- **2026-12-23:** "after that we will move to the feed work", and then "now start the plan for the feed".

**In plain words:** another program of the operator's asks for the price history of anything the server has saved, and gets it, correct and complete, with a token of its own.

**The cloud agent's own feed review and plan of 2026-12-15,** with its seven questions, were never in this repository: they stayed in its own files when the registry's removal came first. **Before T1, the cloud agent compares them with this plan** and lists in its report anything this one lacks. It builds nothing beyond this plan without the operator's word.

## Where it stands

**Built and kept** (B10, then E9 T7 by key, then E27 T18 and T19): `ssp-feed` in its own container (half a core, 256 MiB, read-only), its sign-in check, limits, three formats, the stream, eight data routes, `ssp-feed check`, about 2,700 lines of code and 5,400 of tests. Its per-second side works and is not redesigned here.

**What is wrong or missing,** each seen in the code or on the server on 2026-12-23:

| # | What | Where it shows | Task |
| --- | --- | --- | --- |
| 1 | **Nobody can use it.** Its log on live: `feed configuration incomplete missing=SSP_FEED_ACCESS_AUD`. The Access application was left until a first application connects (ACC-4), so every data route answers `401` | `/health` says `"status":"unconfigured"`; `config.rs` | T14 |
| 2 | **The default request always fails.** `candles` without `source` means OHLC candles (FEED-1), and answers `422 "no candle data"` whatever is asked | `routes_candles.rs`, `None \| Some("candles")` | T2, T3 |
| 3 | **It cannot see the candle files.** Written in December, they cover 2017-12-07 to 2026-12-21, every NSE stock and 194 indices. The container does not mount them, and `ssp-feed` has no setting for them. The deploy's own check forbids any container but `ssp-app` to mount them | the mounts on live; `_ssp_candles.sh` | T1 |
| 4 | So it reaches **106 days** (from 2026-07-23) where the server holds about nine years | `/health`: `archive_days` 106 | T2 to T5 |
| 5 | `/health` says `"candles":"unconfigured"`, and every instrument `"candle_timeframes":[]` and `"has_seconds":true`, as fixed text, not as facts | `http.rs`, `routes_listings.rs` | T1, T7 |
| 6 | Stock options answer `404`; an index outside the classifier's seven answers `400 key_kind_mismatch` | `ssp-core/src/feed/address.rs`, `instrument/key.rs` | T2, T9 |
| 7 | **A long request dies at Cloudflare.** It cuts an answer that has not begun after 125 seconds (524), while the feed lets a `candles` read run 15 minutes | `limits.rs`, `read_limit` | T3 |
| 8 | A `candles` cursor is a row count: each page builds the whole range's bars again and throws the earlier ones away | `routes_candles.rs`, `routes.rs::page` | T3 |
| 9 | Answers are cached for a day because "a finished day never changes". Candle files do change: E11 rewrote the futures and E17 the chains | `http.rs`, `FINISHED_DAY` | T3 |
| 10 | `underlyings` names no minute data, though the manual calls it the dashboard's same object | `refresh.rs`; [http-api](../../http-api.md) §8 | T10 |
| 11 | The manual and the plan still say candles wait for tickvault (BAR-4) | [feed-api](../../../../manual/feed-api.md) | T12 |

## What it will do, and will not

**It will** give, for any saved day: candles of 1 minute to 1 day for indices, stocks, futures and options; an option chain at any minute; the per-second data it gives now; and lists of what exists. A fact that is not known is absent, with its reason where the source has one.

**It will not:**

- place or carry an order (rule 1);
- serve today's session, or ask a broker for anything (FEED-3, FEED-4);
- write anything: the archive, the candle files, the store and the database are all read-only to it;
- mix the two sources in one answer. Candles come from FYERS' files, seconds from tickvault's archive, and `meta.source` says which. The two differ slightly on purpose ([data.md](data.md#the-two-sources-differ));
- serve MCX: only raw answers exist, and reading them is not decided (SRC-22);
- change what a run computes. **No engine file is edited by T1 to T4 or T6 to T12.** `ssp-core/src/feed/` is the API's own module, which no run uses. T5 alone adds a file beside the engine's readers, which the operator allowed (ENG-15).

## The order of work

**cloud** builds; **local** needs the server, Cloudflare or tally. One commit a task. No migration: E28 has 0025 and 0026, and nothing here needs one.

| # | Task | Part | Who | Needs first |
| --- | --- | --- | --- | --- |
| T1 | The candle files mounted, named and checked | [candles](candles.md) | cloud | |
| T2 | One day's 1-minute candles of up to 100 keys, from the files | [candles](candles.md) | cloud | T1 |
| T3 | `GET /candles` answers from them by default; pages by position, within 60 s, never cached | [candles](candles.md) | cloud | T2 |
| T4 | 3-minute to 60-minute and day bars, built from the minutes | [candles](candles.md) | cloud | T3 |
| T5 | Day candles from the year files, back to 1997 | [candles](candles.md) | cloud | T4 |
| T6 | Which stocks each day lists, held in memory; `GET /days?source=candles` | [listings](listings-and-chain.md) | cloud | T1 |
| T7 | `GET /instruments` lists both sources, truthfully | [listings](listings-and-chain.md) | cloud | T2, T6 |
| T8 | `GET /chain?source=candles`: the chain at a minute | [listings](listings-and-chain.md) | cloud | T2 |
| T9 | The other indices: `GET /indices`, and their candles | [listings](listings-and-chain.md) | cloud | T3 |
| T10 | `GET /underlyings` says what has minute data, as the dashboard's does | [listings](listings-and-chain.md) | cloud | T6 |
| T11 | Answers leave compressed | [listings](listings-and-chain.md) | cloud | T3 |
| T12 | The manual and the plans, with a client example | [live](live.md) | cloud | T1 to T11 |
| T13 | The full local CI, then measured on the server's real files | [live](live.md) | local | T12 |
| T14 | Cloudflare, the release, the first application | [live](live.md) | local, with the operator | T13, decisions 2 and 4, the operator's go |
| T15 | The close; E15's audit closed by it | [live](live.md) | local | T14 |

T6 can be built beside T2. **Push once, after T12.**

## How each task is built and proven

- **One commit per task,** subject `type(scope): what it does (E29 T?)`, the body the log (rule 16). Every commit passes the workspace's tests.
- **Tests first, each seen failing on its assertion** (rule 12). A guard that passes from the start is proven once by breaking the code by hand; say how in the body.
- No comments in source, no `#[allow]`, every field wired, no `unsafe`, files under 400 lines.
- **What the per-second routes answer may not change,** but for T3's cursor on `source=derived` and T11's `ETag`. Their existing tests stay green untouched, but for those two.
- **Nobody calls the API today,** so a changed default costs no consumer. Additive changes stay in `v1`.
- **Unknown stays unknown** (rule 5): a value whose flag is off is absent, never 0; a day with no file is not an empty day; a file that cannot be read is an error that names it.
- **No look-ahead** (rule 6): a candle is answered only when its close is at or before `to`.
- **Numbers marked "estimate" are estimates.** T13 measures them.

**The checks before pushing** are the [board's](../README.md#the-checks-to-run-before-pushing). No page changes, so no journey does; the Docs page's tests read the manual and must pass. `tests/release/live_candles.sh` and the other release scripts must pass, since T1 changes the deploy's candle check.

**Fixtures.** `tests/fixtures/candles/OHLC` already holds index, chain, futures, equity and India VIX days, an index outside the classifier (`NIFTY100`) and 33 broken files. A new one is a day spec beside `tests/fixtures/candles/generate.py`; if its writer cannot run in the cloud (it needs Python 3.14 and tickvault), commit the spec and the tests and name it in the report, and the local session generates the file.

## Decisions for the operator

Put to the operator on 2026-12-23, who asked for the plan to be built first. **2 and 4** were left until it was built (FEED-5), and answered on 2026-12-24 as recommended (FEED-6). **1 and 5** are built as written. **3: yes** (ENG-15).

1. **Is this the whole of the feed work?** This plan makes the API serve everything saved under `DATA_DOWNLOADER` for NSE and BSE, history only, and connects a first application. Recommended: yes. Anything the cloud agent's own plan of 15 December holds beyond it comes back as a question. Meanwhile: as written.
2. **Which application connects first?** Recommended: your own research scripts on your own computer, which Claude Code can run too. It proves the sign-in with no screen to build, and the example in the manual is that script. Meanwhile: built, and connected to nobody. Waits: T14.
3. **May one new file sit beside the engine's candle readers?** The day candles are in files of one year each, which nothing reads yet. Reading them needs a new file `ssp-core/src/candles/year.rs`, one line in `candles/mod.rs`, and six private helpers of `candles/header.rs` made visible to it. No existing function changes and no run calls it, so no result can change. You asked to be asked before anything there changes (ENG-14). Recommended: yes. Meanwhile: day candles are built from the minutes, so they start in 2017 instead of 1997 and close at the last traded minute, not at the exchange's official close. Waits: T5.
4. **Who may see this data?** Its sources do not let it be passed on ([live.md](live.md#who-the-data-is-for)). Recommended: only programs that the operator alone uses, and no application whose screens clients or anyone else see. Meanwhile: nobody is connected. Waits: T14.
5. **Options beyond the nearest expiry?** The files the engine reads hold, each day, the nearest expiry and about 50 strikes either side. Older files hold every expiry and strike for NIFTY (2018 to 2 December 2026), SENSEX (2023 to the same day), BANKNIFTY (to 2020) and FINNIFTY (2021), and nothing writes them any more. Recommended: leave them out now, so every underlying behaves the same. Meanwhile: left out, and the answer says why. Waits: nothing.

**Built without asking, and said so in the report:** 100 keys a candle request; a page ends after 60 seconds or 12 MiB of rows; a day candle counts as known only from the next midnight; candle answers are never cached; every connected application may read everything (market data belongs to no user), and each request is logged by its token's name, as now.

## Out of scope

- A live or streaming candle feed, and a stream of candles. The stream stays per-second.
- `GET /api/v1/market/bars?source=candles`, the dashboard's twin: a change to `ssp-app`, left for the operator to ask for. They did on 2026-12-24 (PRJ-26), and E31 T9 built it on T2 and T3's code; E28's `get_bars` reads it.
- Every stock of a day in one request. 100 keys a request reads each day's file once, so 2,388 stocks are 24 requests a day of history.
- Parquet, gRPC, a client package. Arrow is read by pandas, polars and pyarrow as it is.
- Rewriting the candle files, more expiries in the chain files, MCX: the downloader's work.
- The security ids' folder still mounted in the container for a rollback past E9: untouched.

## What not to do

- **No file under `/data/candles` or `/data/archive` is ever written, renamed or locked.**
- **No second reader of the candle files.** Use `ssp-core/src/candles`' functions as they are. If one does not fit, say so in the report rather than copying it.
- **No filling:** no candle made for a minute that has none, no price carried forward, no candle file's hole filled from the archive.
- **No whole `EQUITY` listing in memory as text or keys** ([T6](listings-and-chain.md#t6-which-stocks-each-day-lists-and-the-days)): it would not fit in 256 MiB.
- **No token, client id or secret in this repository,** a test, a log line or a URL.

## Sources

Read on 2026-12-23.

| Fact | Page |
| --- | --- |
| Service tokens, Service Auth policies, the two headers, a default life of one year, tags, strict mode, the secret's new form | [Cloudflare, service tokens](https://developers.cloudflare.com/cloudflare-one/access-controls/service-credentials/service-tokens/) |
| The more specific path wins and inherits no rule | [Cloudflare, application paths](https://developers.cloudflare.com/cloudflare-one/access-controls/policies/app-paths/) |
| 125 seconds to the first byte, then 524; a tunnel is under it too; a URL of at most 16 KB | [Cloudflare, connection limits](https://developers.cloudflare.com/fundamentals/reference/connection-limits/) |
| Which types the edge compresses: JSON, not CSV or Arrow. It asks the server for `br, gzip` | [Cloudflare, compression](https://developers.cloudflare.com/speed/optimization/content/compression/) |
| A request line over 8 KB is refused with 414 by default | [nginx, `large_client_header_buffers`](https://nginx.org/en/docs/http/ngx_http_core_module.html#large_client_header_buffers) |
| `application/vnd.apache.arrow.stream` is the registered type | [IANA](https://www.iana.org/assignments/media-types/application/vnd.apache.arrow.stream) |

**Confirmed by T13** ([the report](../../../../market_data/reports/2026-12-24/e29-feed.md)): how long a real request takes at half a core and its memory; and that FYERS adjusts a stock's cash candles for splits and bonuses, which its documents do not say. Its futures and options keep their old scale when they had expired before the split; one alive at it can come adjusted in part ([the split check](../../../../engine/reports/2026-12-24/stock-splits.md#1-what-the-files-hold)).

**Not confirmed:**

- a service token reaching this server from outside: E28's T12 or T14 here is the first time, whichever comes first.

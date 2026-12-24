# SPAN margin: a plan

**Status: tasks 1 to 9 are built (C2, ANA-21, 2026-11-24), with an independent review's fixes ([report](../reports/2026-11-24/c2-span-files.md), its §15 the review's points), and every row is answered (§12). Task 10's evidence on `beonedge` is made ([2026-12-24](../reports/2026-12-24/c2-margin-run.md)); the reading of a broker's calculator and the gate are the operator's, so this plan stays here. Since D41 (ANA-31, 2026-11-30) every finished run works out its base view's margin by itself, and each new adjustment its own view's, and the result's Overview shows it beside the capital entered (§7, §8). The real files were read first (task 1), and what differed is corrected below.** Rows 53 to 57 were answered on 2026-11-05 (ANA-14 to ANA-18), and this plan is corrected to match. This is milestone C2 of [build-order](../../plans/next/build-order.md) §3: ANA-7's later feature, return on the margin the positions actually blocked. It is a plan, not a decision: the operator's answers become decisions, and §3 to §9 are corrected to match them. Every outside fact is in §13 with its URL and how it was read. A fact marked *unconfirmed* rested on a source below a primary one; task 1 settled it from the real files, and where they could not, it says *not settled*.

**The shape, in four lines.** The margin is worked out after every run (ANA-31) and whenever a user asks, from a view's stored trades and the exchanges' own files, so no run stores it and nothing is rerun. Each moment is valued on the latest file that existed by then, so the margin moves at a fill and at a new file, and no market day is opened. A daily script fetches the files after the close and keeps each one whole, compressed, in one folder. A held day with no file is unknown, and a run's figures that need that day are unknown too.

## 1. What `M_t` means here

`M_t` is the **peak margin blocked on day t**, in rupees, the base [the risk reference](../reference/return-risk-and-regime-analytics.md) names (§1, "Capital bases"): an intraday strategy must fund its peak, not its average. For a book at second *s*:

```
M(s)  = Σ over underlyings [ span(s) + elm(s) ]  + premium(s)     premium(s) its own column (ANA-17)
M_t   = max over the seconds s of day t at which the book changed or a new file came into force, and its opening book
```

- **It is a model, and the exchange's minimum.** It is what the clearing corporations require a client to have up front, on their published parameters. A broker may block more (§3), so it is labelled "exchange margin", never "the margin blocked at your broker".
- **It is the peak of every moment, not of the exchange's snapshots.** NSE Clearing checks a client's peak at a minimum of four randomly timed snapshots a day. `M_t` looks at every change of the book and of the file, which is the honest reading of "must fund the peak". Those snapshots use begin-of-day parameters (§5), so on a day the parameters ease `M_t` can read below them.
- **On a flat day `M_t` is 0, and known.** It is not a held day: a ratio over held days leaves it out (§8).

## 2. What the exchanges publish

| | NSE Clearing (NCL) | ICCL (BSE) |
| --- | --- | --- |
| **What** | the SPAN Risk Parameter File, six a day on NSE's reports page: begin of day, 1st to 4th intra-day, end of day | the Risk Parameter File, as XML and as SPN, by date, with a "Beginning of the Day" row and T0 and T1 columns |
| **End-of-day name** | `nsccl.YYYYMMDD.s.spn.gz` on the member extranet; `nsccl.YYYYMMDD.s.zip` on the reports page, one `.spn` in it | `BSERISKYYYYMMDD-FINAL.spn` and `.xml` on the member extranet |
| **Other names** | `nsccl.YYYYMMDD.i1` to `i5` for begin of day and the four intra-day files, read in all 338 stored files | not found |
| **Format** | CME SPAN XML, `fileFormat` 4.00; 51.9 MB unpacked, 2.28 million futures' and options' risk values and 247 underlyings on 2026-11-05 (239 to 248 over the stored days) | the same family: ICCL's 2021 circular moved to SPAN RM 4.5 and to `PHY`, `FUT` and `OOP` portfolio types |
| **When** | run shortly after prices at 11:00, 12:30, 14:00 and 15:30, and at end and beginning of day; end of day by 18:00 as standard | end of day by 19:00 as standard; intra-day times not found |
| **ELM, a separate file** | `F_AEL_OPT_CONTRACTS_DDMMYYYY.csv.gz`, the total % of every contract, futures included, with the expiry day's 2% in it; and `ael_DDMMYYYY.csv`, stocks only (symbol, instrument type `OTM` or `OTH`, normal %, additional % for the trade date, total %). The date is the trade date served | `ICCL_EDXELMDDMMYY`, which since 2024-11-20 already holds the expiry-day 2% |
| **History** | the reports page has an archives view, depth not stated. The page's Archives hold all six kinds back to 2026-09-01 at least (ANA-19's backfill), but no `F_AEL_OPT_CONTRACTS` for 2026-09-04 and 2026-09-07. Earlier than 2026-09-01 is *not settled* | a date picker whose years run from 1997; the crawled copy stops at 2025, so its real depth is not known |
| **Terms** | NSE's terms bar "systematic or automated data collection activities" without written consent, and limit the site to personal, non-commercial use (read on two NSE sites; the crawl of the main site's terms left that part out) | not read: BSE's site refused the fetch. Treat as NSE's until read |

**What StrategySpace needs is short:** the archive starts on 2026-07-23, about 75 sessions ago, so history before that buys nothing. Lot sizes and exchange tokens are not in the file, and it works in units of the underlying, which is how a trade's `quantity` is held.

**One file serves both exchanges:** every `nsccl` file holds `SENSEX`, `BANKEX` and `SENSEX50`, and NSE's contract ELM file their contracts. A SENSEX or BANKEX book takes NCL's figure, labelled NSE Clearing's (ANA-26): on 2026-11-05 `i1` holds 3,792 SENSEX and 1,010 BANKEX options, each with a 16-value risk array that is not all zero, and the contract ELM file their rates (4% and 5% on SENSEX's own expiry). ICCL's files are not read, and none is stored. [Four real books](../reports/2026-11-24/c2-span-files.md) are worked in the report's §16.

## 3. How the margin is worked out

For one underlying (the file's combined commodity, which ties its futures and options together), with `q` the signed quantity in units and `ra` a contract's 16-value risk array:

```
loss[j]  = Σ q × ra[j]                        j = 1..16, the same scenario across every contract held
scan     = max(0, max_j loss[j])
calendar = Σ spreads n × rate                 n from net composite delta per expiry, in the file's priority order
nov      = Σ over options q × price            the file's own price: the last settlement in `i1`, its own time's in `i2` to `i5`
span     = max(0, scan + calendar − nov)
elm      = Σ futures |q| × F × rate  +  Σ short options |q| × S × rate      F the file's future, S its underlying
```

- **As built** (`ssp-core::margin`, task 4): one contract's legs are netted before anything is charged, ELM included; `scan` and `nov` are exact paise, and `calendar` and `elm` are each rounded up to a paisa an underlying, against the trader. Over three NIFTY books on 14 real files every figure equals marginism's to the paisa ([report](../reports/2026-11-24/c2-span-files.md) §10).
- **Index and stock, futures and options, are one method:** the file's arrays differ, the arithmetic does not. A long option's array nets in the scan and it bears no ELM, so it needs only its premium. A short option's negative `nov` raises its margin by the premium. NCL's price scan range is 6σ scaled by √2, at least 9.3% of the price for index products, 17.7% for index options over 9 months and 14.2% for stocks, all already inside the arrays. ELM's rates (NCL's FAQ: index 2%, deep out-of-the-money 3%, long-dated 5%; stock 3.5%, deep out-of-the-money 5.25%) are read from each day's file, never from this table (rule 7).
- **The expiry day splits the book.** On the day a contract expires, the worst scenario is worked separately for the contracts expiring that day and for the rest, the two added, with no calendar spread between them (SEBI 2024/132 §5.2). **The file says so itself:** a commodity with a contract expiring on the file's date has two `scanTiers`, that date and the rest, and no spread names it, for indices and stocks alike on every stored expiry (indices from 2026-09-01, stocks from 2026-09-24). So the rule needs no dates; the reader refuses a file whose tiers are anything else, and NCL's own start dates are *not settled*. **The split is by the margin's own day, whichever file is in force:** §5.2 takes the benefit away on the day of expiry and names no file, so when the evening before's file stands in (ANA-16), whose rest tier still holds the contracts that expire today, they are scanned apart and no spread of that file crosses them.
- **A short option expiring today bears 2% more ELM** (SEBI 2024/132 §5.6), for index options by NCL's FAQ. NSE's contract file already includes it on every index expiry stored (4% and 5% where the day before reads 2% and 3%), as ICCL's is said to, so nothing is added.
- **`premium(s)`** is the net premium payable: the day's option buys less its sells up to *s*, at fill prices, across the client's book, floored at 0. It has been part of the upfront requirement since 2025-02 (SEBI: 2025-02-01; NCL: 2025-02-10). It is kept apart from `nov`, which values the book at the file's price. An expiry's settlement is no option bought or sold, so it is not in it.

**A hedged book against single legs.** Margin is the worst of 16 sums, so a leg that gains in the scenario where another loses lowers the worst sum: that is the whole of the benefit, and why a book must be margined as one and never leg by leg. An iron condor's wings cap `loss[j]` in the extreme scenarios and its `span` falls far below the sum of its legs. **ELM does not net that way:** it is charged on every short option and every future, so a hedged book's floor is its ELM. Hedges work only inside one underlying: the file's inter-commodity spreads are empty, so NIFTY against BANKNIFTY gets nothing here. Exiting a hedge first raises `M` at that fill, which `M_t` catches.

**What the exchange adds and what a broker adds.**

| | |
| --- | --- |
| The clearing corporation requires | SPAN and ELM up front, and the net premium payable. Beside them, outside this plan: delivery margin on stock derivatives near expiry, margin on consolidated obligations, and any ad hoc margin (NCL's FAQ Q8) |
| A broker | must collect at least that, and may add its own. Zerodha values ELM on the higher of the previous close and the underlying's LTP, and revises SPAN as the exchanges do. There is no public number to model and no broker credential here (rule 1), so `M_t` holds no broker add-on |

**Not modelled, and named in every report:** delivery margin, consolidated obligations, ad hoc margin, any broker's add-on, cross-margin between correlated indices, and the lower ELM on a futures calendar spread (charged gross here, so `M_t` reads high).

## 4. Reading the file, and whether to use a reader

**Each array is 16 per-unit values, losses positive and gains negative, in rupees,** in NCL's standard order: price unchanged, then ±1/3, ±2/3 and ±3/3 of the scan range, each with volatility up and down (14 rows), then the two extreme moves at double the range, at 35% of their loss, which is already in the value (the file's own `pointDef` says three times at 30%, which no array holds, so it is never read). Every amount is whole paise and every composite delta has 4 decimals, so the arithmetic is exact in integers. After the 16 comes the composite delta, which forms calendar spreads; the option's own delta does not. The file's structure, by the XSD published with the reader: `pointInTime` with `date` and `isSetl`, then `futPf > fut`, `oopPf > series > opt` and `phyPf`, then `ccDef` with its `pfLink`, `dSpread` and `somTiers`. `created` gives the file's creation date and time.

**The readers that exist** (GitHub searched 2026-11-05; none in Rust):

| Reader | Licence | What it is |
| --- | --- | --- |
| [marginism](https://github.com/marketcalls/marginism) | MIT | Python, standard library only, `.spn` XML for NSE, currency and MCX; v0.1.1, one day of commits (2026-05-31), its author says experimental. Reports one NIFTY future and one short call within 0.5% of a broker's calculator |
| [nse-span-risk-parser](https://github.com/lakshyaverma2414/nse-span-risk-parser) | MIT | one script, BANKNIFTY single legs to CSV; no portfolio |
| [span-java](https://github.com/bgithub1/span-java) | MIT | CME's `pa2` text format, not this XML; last pushed 2015 |

**Write our own, in `ssp-core`; use marginism only as a check.** MIT would allow it, but it is not fit to run, from reading `algorithm.py`, `exposure.py` and `parser.py`:

- It has no expiry-day split, so on expiry day it is wrong for any book holding the expiring contract beside another expiry.
- It hard-codes ELM rates and an index list (rule 7), and reads a missing number as 0 (rule 5).
- It skips a spread method it does not know, silently.
- The worker's child reads only the view Rust wrote and the few files its `job.json` names (B6; since Q154 a run's `equity.parquet`), never a market file, so the read belongs in Rust anyway, and the arithmetic is small: `algorithm.py` is 6 KB.

So it stays out of the product, and is the independent side of the tests (§10). `quick-xml` and `flate2` are new crates, the builder's choice.

**The reader refuses what it does not model** (rule 5): a file with a non-zero short option minimum, an inter-commodity spread, a spread method other than flat, a spread of other than two legs of its own commodity at 1 to 1, a `cvf` or a scaling factor other than 1, scan tiers other than one or the file's date apart, another `fileFormat`, a portfolio of another name, or a date or kind that disagrees with its name. None of the 338 stored files holds any. NSE's short option minimum went in 2020, so none is expected. If one appears, it is built then (rule 13).

## 5. Which file at which moment (rule 6)

| When on day D | What exists |
| --- | --- |
| before the open | D's begin-of-day file, built on D−1's close, and D−1's end-of-day file |
| the open to the first intra-day file | the same |
| from "shortly after" 11:00, 12:30, 14:00 and 15:30 | each intra-day file, on prices of that time; the release time is not stated, and `created` and the zip's time give the bound |
| the last minutes, or after the 15:40 close | the fifth, `i5`, finished at 15:33 to 15:35 up to 2026-09-09 and at 15:43 to 15:53 since: it then values only what is held past the close |
| from 16:06 to 17:34 | D's end-of-day file, **never usable for D** |

Two margins exist, and they are different numbers. **The latest file** is applied to live portfolios at each update (SEBI's master circular, *not settled*: read through a search summary, and no file can show it), which is what a broker's screen shows. **The begin-of-day file, fixed all day,** is what NCL's intra-day and end-of-day checks use, with the premium payable at the snapshot.

**This plan uses the latest file (ANA-15).** Each moment of D is valued on the latest of D's files that existed by then, so a day whose parameters move shows it. Nobody publishes a file's release second, so a file counts from the later of its `created` and the time on its `.spn` inside the published zip, the two bounds there are: on 2026-11-05 `i2` to `i5` read `created` 11:02, 12:32, 14:03 and 15:32 and zipped 11:05, 12:33, 14:04 and 15:43, so `created` alone can be 11 minutes early (21 on 2026-10-28). Nothing is added to that time: any lag would be invented (rule 7). **Both are written to the minute,** so a file surely existed only once that minute was over, and it counts from the next second (11:06:00 for 11:05, rule 6): the minute is the stamp's own width, not a lag (ANA-22). The margin then changes at a fill and at each of the day's four new files, so a day's `M` is still a short list of steps. No market day is opened: `scan`, `calendar`, `nov` and `elm` all read the file's own prices.

**No strategy reads margin.** `M_t` is reported after a run; no builder step or filter sees it, so no fill can depend on it. A later rule that sized by margin would be its own decision, and could read only a file that existed at its entry second.

## 6. Where the files come from and live

**The archive does not hold them, and tickvault is the operator's:** nothing here assumes it fetches them, and nothing is written to the archive (rule 4). **A daily script fetches them (ANA-14):** `tools/span-fetch/`, plain Playwright, in a visible browser on `beonedge`'s own screen at 21:00 IST from Monday to Friday, because NSE refused headless Chromium on 2026-11-05. It opens NSE's reports page once, uses the page's own multi-file download and keeps only the files needed. It has no stealth and no retries, and it stops and reports if blocked. `ssp-app` itself never touches the network for them. It runs after NSE has published the day: the end-of-day file was created at 17:00 and 16:53 on 2026-11-04 and 2026-11-05, the F&O bhavcopy at 19:20 and 17:58, and all 14 files were listed by 19:02 on 2026-11-05, so a day is normally complete in one run. A file still late leaves the day `<date>.partial`, and the next run finishes it from its own download.

```
/srv/data/STRATEGY_SPACE/span/        (ANA-20; mounted read-only into ssp-app at /data/span, SSP_SPAN_DIR)
  nse/<YYYY-MM-DD>/   manifest.json   nsccl.YYYYMMDD.<kind>.spn.zst   ael_DDMMYYYY.csv   F_AEL_OPT_CONTRACTS_DDMMYYYY.csv.gz
```

**The files are kept whole, and each is parsed once.** A `.spn` is stored as published, compressed with zstd, and the day's `manifest.json` gives its hash and its zip time, so every figure traces to one named file (rule 5). A held day can need six files of about 51 MB of XML, so each file is parsed once into a compact table, and analyses read that. The table is a derived form: it is rebuilt from the `.spn.zst`, and rule 9 applies to it. **Its shape** (task 2, [measured](../reports/2026-11-24/c2-span-files.md)): one file a SPAN file, `market/span/nse/<date>/nsccl.YYYYMMDD.<kind>.v1.span` under the app's own data folder (`SSP_APP_DATA_DIR`, since the SPAN folder is read-only to the app), holding every underlying: a magic, a CRC-checked JSON index (the source's SHA-256, `created` and each underlying's block) and one zstd block an underlying of `i64` columns, so one underlying is read without the rest. A table that cannot be kept (a full disk, a read-only folder) is said once in the log and the margin goes on from the parsed file, and a dead write's leftover is removed when its table is next written. A table of another version, of another source hash or damaged is made again from the `.spn.zst`, whose own hash is checked against the manifest first; a later shape takes a new version in its name, so an older release never reads it. About 3.7 MB a file, 0.8 s to make and 4 ms to read one underlying. Disk is about 49 MB a day (48,961,305 bytes on 2026-11-05), so about 12 GB a year. The folder is on the data disk, outside `/app/data` (ANA-20), so C2 adds one read-only mount, `span_root` in `paths.json`; compose sets `SSP_SPAN_DIR`, so no `.env` changes, and a deploy refuses to start while the folder is missing. Nothing deletes these files. `ssp-app check span --span <dir>` (task 6) reports each file's date, kind, `created`, zip time, the second it counts from, size and hash, each day's coverage, and any refusal, and with `--leg` a book's margin from each file, scenario by scenario.

## 7. How a run or a view gets its margin

As the attribution does (ANA-12's spirit): **calculated from stored data, kept by no run,** after every run since D41 (ANA-31) and whenever asked. `sim`, `backtest::run`, `spec`, `results` and the replay store do not change, every existing file stays byte-identical, and a sweep's trials pay nothing.

1. `POST /api/v1/analyses` with `kind: "margin"` writes the `analyses` row and queues the existing `market_read` job (`READS_MARKET` gains the kind). `analyses.kind` is free text, so no migration. Its folder is `runs/<run_id>/analysis/<adjustment_id|base>-margin/`. With `SSP_SPAN_DIR` unset it answers 422 `unconfigured` and writes no row, and everything else works. A sweep's and a comparison's are refused, as the attribution's are. **A finished run writes the same row by itself** (D41, `analysis::queue_margin`): the runner's end of a `builder_run`, in the transaction that queues its full analysis, for the base view, and each new adjustment for its own view, both while `SSP_SPAN_DIR` is set; `automatic` is true, the seed is derived as the route's and `parameters` are `{}`. A view that has a margin, asked for or not, is given no second, and a sweep's or a walk-forward's trial none (they never end as a `builder_run`). One the queue limits defer is queued as a `market_read` once they allow, as the full analysis is (`resume_full`). The row is written in a savepoint of its own: if it cannot be written, the app logs a warning and goes on, so the run still settles with its full analysis and the adjustment is still made, and the result offers **Work out the margin** for that view (D41, review-55). **Each run now costs two jobs against the user's admission limits** (`max_queued_jobs_per_user` and the 30 a minute), the full analysis and the margin, and an adjustment two as well; the full analysis is queued first, so a user near the limit has the margin deferred one run sooner.
2. The runner reads the view's `trades.parquet` and `daily.parquet`. A view's slippage percentage is a cost line of its own and moves no fill price, so the premium is at the run's fill prices. `exposure::holding` already turns a trade into a `Holding`: the signed quantity, the contract (`Option` with side, strike and expiry, or `Quoted`), the entry and the exit. A carried position is held across its days, and a day a view removed is gone from its trades. So **an adjustment gets its own margin with no rerun, and a run kept before this works as it is.**
3. For each held day, `ssp-core::margin::walk` (task 5) opens that day's files, NSE Clearing's for every underlying (ANA-26), and the stand-in of a day with none of its own follows NSE's sessions. A run has one underlying, so a view has one exchange (`exchange::exchange_of`, for its session hours): the walk refuses a view whose trades are of two, rather than use one's session for the other's. It reads the day from `<date>/` or else `<date>.partial/`, and walks the changes of the book: the opening book at the session's open, then each second with a fill, or with a new file in force while something is held. An option or future left open with no known exit is held to its expiry's close.
4. It writes `view/margin.parquet` (one row per held day: `date`, `span`, `elm`, `premium`, `m_t`, `peak_ts`, `files`, `prior_eod`, `partial`, `carries_long_option`, `excludes`, `unknown_reason`, `unknown_detail`, the last two joined when a day has several), `view/margin.json` (the view, the underlying and its exchange, the held, the unknown and the lost days, the files read with their hashes and how many days read each, whether its day was stored only in part, the decisions in force, ANA-14 to ANA-18, ANA-22 to ANA-24 and ANA-26 to ANA-29, and what is not modelled) and a copy of the view's three files, each with `ssp_schema` 1 and money in `i64` paise, rounded against the trader; beside them `ssp-app` writes `view/span_days.json`, the SPAN folder's first and last stored day (`stored_from`, `stored_to`, both null when it holds none or cannot be listed), so the report can say from which date files exist. All of them are written into the `.partial` folder and published by its one rename, so a failed write leaves no complete margin behind a failed job, and a crash never leaves a published margin without its stored days; a stale `.partial` is removed before the margin is written, and the margin's own is removed when a write fails.
5. It queues the ordinary `analysis` job. The worker's `margin` analysis writes the report, its daily table and figures from those files alone. Once that job is `done`, `view/` goes, as for attribution.

**A replay's margin (D55)** reads the same code at one second, with no job: `margin::walk`'s day is split so `on_day` builds the day's book once, and both the walk (to the day's peak) and `margin::at::margin_at` (the book at one second, with the next second a new file can move it) read it. The replay's book is `sim`'s closed trades so far and each position still open as a trade with no exit (`Sim::trades_so_far`, the same row `Carried::unclosed` gives); nothing after the second is read, and at a run's peak second the figure equals the run's day row. The answer keeps `prior_eod`, `partial` and `excludes`; `carries_long_option` cannot arise, since a replay opens each day with nothing held. [http-api](../../plans/next/http-api.md) §7 gives the route.

With the admin's market-hours hold on it is held while either exchange's session is open, like every job (PRJ-6, PRJ-8). Memory is `market_read`'s 384 MiB, with no day's columns open. A run whose book holds an equity leg still runs: that day is unknown (§9).

## 8. The new metrics and where they show

All in the `margin` report, each `{ "value", "n", "unit" }` as in [analytics-plan](analytics-plan.md) §2, `n` the held days, each key under `margin.`. One unknown held day leaves every figure `null` with `"needs": "every held day's margin"` and `n` the known days; the reason is said once, in `days_unknown`'s reading, by reason and in words, and `margin_days` keeps every day, known or not. With any net P&L they read unknown, the day after a gap a position was held across among them, the four returns are `null` with `"needs": "every day's net P&L"`, and the margins stay known; a gap day is in none of them. `P_t` is the view's daily net P&L, K the peak below.

| Key | Is | Note |
| --- | --- | --- |
| `peak_margin` | K = max `M_t`, with its date | the risk reference's constant base: one number to fund, comparable across strategies |
| `mean_margin` | mean `M_t` over held days | |
| `return_on_peak_margin`, `return_on_peak_margin_annualised` | Σ `P_t` / K over the view; the same × A / N, N the view's sessions | additive, never compounded (ANA-4's reasoning) |
| `mean_daily_return_on_margin` | mean `P_t / M_t` over held days | it cannot build an equity curve, and a small-margin day reads large (the risk reference's warning): shown with that note |
| `max_drawdown_on_peak_margin` | the rupee maximum drawdown / K | |
| `sharpe_on_peak_margin` | the annualised Sharpe of `P_t` / K, less the RBI repo rate in force each day in the admin's `risk_free_rates` (ENG-8) over the sessions per year, deducted only when every day has a row (`params.rate_deducted` says which), as the run's Sharpe is on its capital; with no rate deducted K cancels and it equals the Sharpe of P&L | the review of 2026-12-14; unknown with "the run has no sessions per year" or "the days do not vary". The Calmar on K, which equals the view's Calmar because K divides both its parts, is no longer written (L3); a stored report that holds `calmar_on_peak_margin` lists it under its key in the margin's report, and the Scorecard leaves it out |
| `peak_margin_share_of_capital` | K / the run's capital, `"needs": "capital"` without one | how much of the capital entered the peak took (ANA-31) |
| `days_margin_above_capital` | days with `M_t` above the run's capital, `"needs": "capital"` without one | says whether the capital entered (ANA-7) could have held the book at all |
| `peak_margin_known_days`, `peak_margin_share_of_capital_known_days`, `return_on_peak_margin_known_days` | the peak over the held days whose margin is known, its share of the capital (`"needs": "capital"` without a capital, or with one of 0) and the view's whole net P&L, Σ `P_t` over every day, over that peak, `n` the known days; only when a held day is unknown, never for a view whose every held day is known (ANA-32) | the peak and its share read "over 58 of 60 held days, leaving out …", the first ten dates left out named and the rest counted, kept as `held_days` and `left_out`; the gain reads "the view's whole net P&L over the peak margin of 58 of 60 held days, leaving out …; the days left out could only raise the peak, so the true gain is nearer zero", since P&L is known on every day and only the peak is partial; with no held day known they are `null`, "no held day has a margin" |
| `days_held`, `days_unknown` | counts, `days_unknown` by reason | always shown; `days_held`'s reading says how many more held days had no market data, whose P&L and margin are not shown (ANA-23); with a day of `no_file`, `days_unknown`'s reading adds "SPAN files are stored from <first> to <last>" from `span_days.json`, kept as `files_stored` |

The report's table `margin_days` is one row a held day (`date`, `span`, `elm`, `premium`, `margin`, `peak_ts`, `net_pnl`, `files`, `note`, the note in words: why it is unknown, the stand-in, the floor), and `margin_files` each file read with its hash and how many days read it. The figure `margin_stack` stacks SPAN, exposure (ELM) and the premium payable, for the known days only, with the label and what is not in it as its note; a view with no known day draws none.

**Where they show:** **the result's Overview** (D41, ANA-31) holds the view's newest margin as a group, **Margin used**: the peak margin used with its moment, its share of the capital entered, the days above that capital, the gain on capital (the view's net P&L over the capital, from its `metrics.json`) and the gain on the peak margin, each read from the report as the Statistics tab reads it, and each saying which days it covers: the peak, its share and the days above the capital over the view's held days (`days_held`, whether or not their figure is known), both gains the net P&L of the view's days (the Overview's metrics are the view's own, never the Trades tab's filter); "needs capital" without a capital; with a held day unknown, those figures stay unknown and one line says how many held days had no margin and why, with the stored dates; "Working out the margin" while it is queued or running; and **Work out the margin** for a view with none, as every run made before D41 has, or whose margin failed. With a held day unknown, a row beneath gives the peak, its share of the capital and the gain on the peak margin over the held days whose margin is known (ANA-32, the operator's answer to Q-81), the peak and its share reading "over 58 of 60 held days, leaving out …" and the gain "the view's whole net P&L over the peak margin of 58 of 60 held days …", nearer zero than the true gain could be; a view whose every held day is known shows only the figures over every held day. The Statistics tab lists the three as "Peak margin, known days only", its share, and "Whole net P&L over the known days' peak margin". **Another analysis** on the results page offers `margin`, and its report, a daily `M_t` bar with `span`, `elm` and `premium` stacked, and the table of files read, show as any analysis does ([dashboard](../../plans/next/dashboard.md)), in a section of its own, **Margin**. Each figure's label says "exchange margin, latest published parameters, no broker add-ons", and for a BSE index "; NSE Clearing's figure for a BSE index" after it (ANA-26). With no SPAN folder configured the form says so in the route's words.

**They stay out of `metrics.json`:** nothing rewrites a finished run's file, so none is a sweep objective or a compare column, and analytics-plan §1's line that nothing there is labelled "return on margin" stays true. Ratios on capital (ANA-4, ANA-7) do not change: this sits beside them.

## 9. What is unknown (rule 5)

| Case | Reads |
| --- | --- |
| a held day with no begin-of-day file | the previous session's end-of-day file stands in until the day's first file, marked `prior_eod` on the day (ANA-16). With no such file, `no_file`: the day is unknown, and no other day's file stands in. The previous session is the last earlier date whose folder is stored, past weekends and listed holidays only: a trading day with no folder ends the search |
| a held day missing an intra-day file | known: the file before it stays in force, and `files` shows the gap |
| a day, or the session whose file stands in, stored only as `<date>.partial` | known from what it holds, and the day, each file of it and the count of days held say the files were stored only in part |
| a folder or a file that cannot be read (its permissions, a disk error) | `unreadable`, naming the folder or the file and why, and never `no_file` |
| the file refused (§4), its hash not its manifest's, or the manifest refused | `file_refused`, with why, while that file would be the one in force |
| a held contract not in the file, such as a strike listed that day | `contract_missing`, naming it: never a nearby strike |
| no ELM file for the trade date, which it serves whole (ANA-29), or no row for a held contract | `no_elm`: `span` shows, `elm` and `m_t` do not. With no contract file, a stock's future takes its stock's `OTH` rate from `ael_`, which equals it on all 55 days that hold both; the two disagreeing refuses the day's ELM |
| a held equity leg (cash is VaR-margined, not SPAN) | `not_in_span` |
| a trade with no known price, where a premium needs one | `no_price`: `premium` is unknown |
| a stock derivative held into its delivery window, four sessions before its expiry to it (ANA-28), a stock's option as much as its future: a position is a stock's or an index's by the run's own strategy document (its `underlying` type in `run.json`, the replay's for a replay), never by the name, so a stock option is looked up in its own stock's SPAN contracts on the stock's exchange, and an index no exchange row classifies stays unknown, `no_file` (Q233, rule 5); a `run.json` naming no type fails the analysis and says so | known, and the day carries `excludes: ["delivery_margin"]`, a floor |
| no session row, or an amount past what paise hold | `no_session`, `too_large` |
| a day whose market data is lost (`no_data` or `axis_untrusted`), with a position held across it | no row: neither its margin nor its P&L is shown (ANA-23), and `days_held` says how many. The next day's P&L is unknown too, its previous mark being lost, so §8's four returns are |
| a held strategy's day lost to an exit with no price (ENG-18) | no row and counted as above; the kept days before it still read the position the view left out, to its lost day and no longer, and the next cycle's P&L is known |
| a long option carried into a day | known; its premium counts only on the day it was paid (ANA-27), and the day says so |
| a begin-of-day file finished after the open (none has been) | the moments before it read the previous session's end-of-day file, marked `prior_eod` (ANA-24). With no such file they are `no_file` |
| no position all day | `M_t` = 0, known, not a held day: no row |
| an unknown day's other columns | each known column shows its own highest; on a known day the three are the peak moment's and add to `M_t` |

**A figure over the view needs every held day:** with any held day unknown, §8's figures are `null` and name how many days and why, never worked over the survivors (as a sweep's figures are, analytics-plan §5). ANA-32 (2026-11-30) replaces "never worked over the survivors" for three figures only, the `…_known_days` ones: the peak, its share of the capital and the gain on the peak margin over the known held days, each labelled with its count and naming the days it leaves out, beside the figures over every held day, which stay `null`. The daily table still shows every known day. `days_held` and `days_unknown` always show.

## 10. Tests

Tests live in `tests/unit/core/margin/`, `tests/unit/core/span/`, `tests/python/` and `ui/tests/` (rule 12). **Fixtures are hand-written XML in the XSD's shape, with values worked by hand**, and each portfolio is worked again through marginism by `tests/fixtures/margin/marginism_check.py`, its output committed, so the check is independent of our code. Real exchange files are not committed (NSE's terms): their results reach `reports/` as numbers.

- **Reader:** arrays, delta, price and spreads read exactly; only the underlyings asked for are read from the compact table; the stored forms are read (`.spn.zst`, the contract ELM file's `.csv.gz`, the plain `ael_` CSV: no `.zip` or plain `.spn` is stored); each §4 refusal, and a truncated file, is refused, with a test each.
- **Arithmetic, by hand:** one short call, with `nov` raising `span`; one long call at 0 with no ELM; a short straddle; an iron condor below the sum of its legs, its ELM unchanged; a calendar spread by delta; a scenario tie.
- **Expiry day:** one book margined on the day before and on expiry: split, no spread across, the 2% on the expiring short; marginism disagrees on this one by design, and the test says so.
- **The day:** exiting a hedge first raises `M` at that fill; a held book's `M` changes at a new file with no fill; two legs in one second are margined once, after both (ANA-18); a carried position is valued on each day's own file; `premium` nets through the day and floors at 0; `M_t` is at or above `M` at every step.
- **Rule 6:** no moment of D reads a file before the later of its `created` and its zip time, and D's end-of-day file is never read for D, whatever the folder holds.
- **Rule 5:** each §9 row; no day's file stands in for another's but `prior_eod`, marked on the day; one unknown day nulls §8's figures and keeps the table.
- **Views:** an adjustment that drops a day drops its margin; a carried position across a removed day reads as `exposure`'s views test does; the base view and an adjustment give their own folders.
- **Nothing else moves:** a run's files are byte-identical with this built; `view/` goes after the job; `DELETE /runs/{id}` treats the kind as attribution; isolation and CSRF cover the new kind.
- **Worker and page:** the report's figures from a fixture `margin.parquet`, the share of capital and the stored days among them; the Overview's group in each state (done, queued, running, none, failed, unknown days, no capital, an older report, a BSE index); a Playwright journey reads the margin a run worked out by itself on the Overview and in Statistics, and one works it out again for a view whose margin was removed.
- **After every run** (D41, `tests/integration/app/margin_follow.rs`): a finished run gets one margin of its base view, an unconfigured server none, a sweep's trials none, a new adjustment its own, and a view that has a margin, asked for or not, no second; one the queue limits deferred is queued as a `market_read` (`limits/automatic/deferred.rs`).

## 11. Tasks

One commit each, in order. The list waits on nothing the operator owes: rows 53 to 57 are answered.

| # | Task | Delivers |
| --- | --- | --- |
| 1 | Read the real files | one full day of each exchange's files, from the operator: names against §2, what `created` holds, whether `nsccl` holds SENSEX and under what name, ICCL's `cc` names, whether NSE's ELM holds the expiry 2%, which trade date an ELM file serves, NCL's date for the stock split, size and disk. A report in `docs/engine/reports/<date>/`, every *unconfirmed* above settled, and this plan corrected (rule 20). **Done 2026-11-24** for NSE ([report](../reports/2026-11-24/c2-span-files.md)); no ICCL file exists |
| 2 | `ssp-core::span`, the file reader | §4's streaming read and refusals, and §6's compact table; parse time and peak memory on a real file, measured |
| 3 | The ELM readers | NSE's two files and ICCL's, per contract, keyed to their trade date |
| 4 | `ssp-core::margin`, the arithmetic | §3 for one book and one file: scan, calendar, the expiry split, `nov`, `elm` |
| 5 | The day walk | from `exposure::holding`: the opening book, each fill, each new file, `premium`, `M_t`, §9's reasons |
| 6 | `ssp-app check span` | §6's report, and one book's margin from a file, printed per scenario. **Built 2026-11-24** ([report](../reports/2026-11-24/c2-span-files.md) §13) |
| 7 | The `margin` job | `market_read`'s new kind, the route's kind, the folder, `view/margin.*`, the read-only mount. **Built 2026-11-24** |
| 8 | The worker's `margin` analysis | §8's keys, its tables and figure, from the view alone. **Built 2026-11-24** |
| 9 | The results page | **Another analysis**, the labels, the journey (`ui/tests/e2e/margin.spec.ts`, over a SPAN day `spanDays.mjs` writes by hand). **Built 2026-11-24** |
| 10 | Evidence | on `beonedge` while tickvault is idle: example A over the archive's days with files; held days, unknown days, peak, time and `VmHWM`. Three books (short straddle, iron condor, a future) against a broker's calculator on one day, the operator reading the calculator's figure, the gap stated and not tuned away |
| 11 | Close | one independent review, then the docs: data-model §3, http-api, analytics-plan §1 and §13, dashboard, architecture's module table and the classifier's readings, the manual; the risk reference's "unverified detail" line corrected from §3; ANA-7's status; [build-order](../../plans/next/build-order.md) C2; this plan moved to `completed/`. The gate is the operator's. **The review's points are fixed and the documents corrected, 2026-11-24**; ANA-7's status is a record, and this plan moves once task 10 is measured |

## 12. Questions for the operator

Each is a row in `docs/records/questions.json`. Rows 53 to 57 are answered; what the build met, Q-65 to Q-71, was answered on 2026-11-24 (in order ANA-26, ANA-22, ANA-23, ANA-24, ANA-28, ANA-29 and ANA-27), and none is open ([report](../reports/2026-11-24/c2-span-files.md) §12 and §15).

1. **Row 53, answered (ANA-14):** a daily Playwright script fetches the files (§6). The operator chose it knowing NSE's terms bar automated collection without written consent.
2. **Row 54, answered (ANA-15):** the latest file that existed at each moment (§5), in place of the begin-of-day file this plan first recommended.
3. **Row 55, answered (ANA-16):** a past day with no begin-of-day file uses the previous session's end-of-day file, marked `prior_eod`.
4. **Row 56, answered (ANA-17):** the net premium payable is inside `M_t`, as its own column, so a long-only book has a margin and SPAN plus exposure stays visible.
5. **Row 57, answered (ANA-18):** legs that fill in one second are margined once, after all of them.

## 13. Sources

All read on **2026-11-05**. Direct fetches of `nseindia.com` timed out and `bseindia.com` answered 403, so those pages were read as a search provider's crawled copies, whose own date is not known. Nothing was done to get past either. **No exchange file was downloaded and no archive URL was probed,** because of the terms, so no figure here is measured on a real file: task 1 does that.

| Source | URL | Read as |
| --- | --- | --- |
| NCL, NSCCL SPAN (page dated 2024-08-20) | https://www.nseclearing.in/risk-management/equity-derivatives/nsccl-span | crawl, whole: the 16 scenarios, composite delta, net option value |
| NCL, SPAN Risk Parameters (2025-06-20) | https://www.nseclearing.in/risk-management/equity-derivatives/span-risk-parameters | crawl, whole: scan ranges, calendar charges |
| NSE, SPAN Risk Parameter Files (2024-07-04) | https://www.nseindia.com/static/products-services/equity-derivatives-span-risk-parameter-files | crawl: same figures, older |
| NCL, client margin reporting (2025-11-19) | https://www.nseclearing.in/risk-management/equity-derivatives/client-margin-reporting | crawl, whole: snapshots, begin-of-day parameters, peak |
| NCL, risk management FAQ (2025-01) | https://www.nseclearing.in/sites/default/files/2025-01/NCL%20-%20FAQ%20RISK%20MANAGEMENT.pdf | excerpts: Q2 times, Q8 initial margin, Q12 ELM, Q55 premium, Q61 peak |
| NSE, All Reports | https://www.nseindia.com/all-reports-derivatives | crawl: the six files, the ELM files, the archives link |
| NCL/CMPT/61170, 2024-03-15 | https://nsearchives.nseindia.com/content/circulars/CMPT61170.pdf | crawl: 18:00, the `.s.spn.gz` name |
| NCL/CMPT/44391, 2020 | https://archives.nseindia.com/content/circulars/CMPT44391.pdf | excerpt: the ELM file formats |
| NCL/CMPT/66047, expiry-day calendar spread | https://nsearchives.nseindia.com/content/circulars/CMPT66047.pdf | **search summary only** (fetch timed out) |
| SEBI/HO/MRD/TPD-1/P/CIR/2024/132, 2024-10-01 | https://www.sebi.gov.in/sebi_data/attachdocs/oct-2024/1727786261636.pdf | excerpts: §5.1, §5.2, §5.6 and the dates |
| SEBI master circular, chapter 5 (2024-12) | https://www.sebi.gov.in/sebi_data/commondocs/dec-2024/RE_Chapter%205%20-%20Exchange%20Traded%20Derivatives%20FINAL_1_p.pdf | **search summary only**: latest values applied in real time; which edition is current was not checked |
| ICCL, Risk Parameter Files | https://www.icclindia.com/riskmgmt/RiskparameterNEW.aspx | crawl: the form, its rows and years |
| BSE notice 20240412-68 | https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20240412-68 | excerpt: file names, 19:00 |
| BSE notice 20241114-1 | https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20241114-1 | excerpt: `ICCL_EDXELMDDMMYY`, the 2% |
| BSE notice 20260422-6 | https://www.bseindia.com/downloads/UploadDocs/Notices/20260422-6/20260422-6.pdf | **search summary only** (403): stocks from 2026-05-04 |
| BSE, interoperability FAQ | https://www.bseindia.com/downloads1/FAQInteroperabilityFrameworkamongstClearingCorporations.pdf | excerpt: one file across exchanges |
| BSE circular 20210709-41 | https://noticeblue.com/circulars/5e7ee825-1be7-4ea4-863d-bd351f1eb412 | a third party's copy: SPAN RM 4.5, portfolio types |
| NSE terms of use | https://www.nseindia.com/static/nse-terms-of-use | crawl, with the clauses on use missing |
| NSE site disclaimer; NSE Data portal terms | https://eipo.nseindia.com/eipo/bids/disclaimer.html, https://dotexdata.nseindia.com/OOG/TermsAndConditions/TermsofUse.pdf | excerpts: the automated-collection clause |
| Zerodha support, SPAN and exposure; types of margin | https://support.zerodha.com/category/trading-and-markets/general-kite/funds/articles/what-is-span-and-exposure-margin, https://support.zerodha.com/category/trading-and-markets/margins/margin-leverage-and-product-and-order-types/articles/different-types-of-margin | excerpts: one broker's practice |
| Zerodha, history of F&O margins | https://zerodha.com/z-connect/general/history-of-fo-margin-requirements-in-india | excerpt: the short option minimum removed in 2020 |
| marginism, its notes and `spanrisk.xml` | https://github.com/marketcalls/marginism | its code through GitHub's API at `main`, and its notes: the file's shape, sizes and broker checks, all its author's |
| marketcalls, marginism tutorial (2026-09-18) | https://www.marketcalls.in/python/python-tutorial-on-span-margin-calculator-using-marginism.html | excerpt: file size, 239 underlyings, the author's |
| A third party's copy of an NSE circular of 2026-02-20 | https://rhnvrm.github.io/stock-market-circulars/circulars/nse/2026/nse-2026-02-20-2d986aef0a207209-calendar-spread-margin-benefit-for-single-stock-derivatives-on-expiry-day | **search summary only** (404 on fetch): `original.i01.spn`, SPAN 4.00 |
| TradeEntry, historical margin pipeline | https://docs.tradeentry.in/docs/developer/knowledge-base/kb-margin-pipeline | excerpt: the archive URL and "back to 2017", a third party's probe |

# E36 T6: old share prices on the scale the contracts were written on

**Status: approved as written on 2026-12-25; built, and live since 2026-12-26 in release 1.12.0 ([on real data](../../../engine/reports/2026-12-26/e36-stocks-from-2018.md)). The admin's rows for seven rights issues and demergers are on live too.** Decision ENG-28; ENG-23 is what stood before it. Task 6 of milestone E36, track `scale`.

## 1. The rule

On a stock's futures and options run on minute candles, for each day before a confirmed row:

1. **A contract that lived through the split is not traded.** If a contract the strategy trades or reads expires on or after the split's first day, the day is left out by name. This is the split's own contract month, as today.
2. **On every other day the share's prices are multiplied by the ratio the day itself shows.** The ratio is the front future's opening price over the share's, in the first minute in which both have one. It picks one of the confirmed products and is never used as a number itself.
3. **If no confirmed product fits, the day is left out by name.**

The candidates are 1, the ratio of the first split after the day, that ratio times the next one's, and so on. A product fits when it is within 3% of the measured ratio and at most half as far from it as any other candidate.

**Why the prices decide, and not the rows alone.** The row says that a split happened. It does not say whether our file was fetched before it or after it.

- BOSCHLTD's held prices are not adjusted for its split at all. PERSISTENT's are not up to July 2023. For both the right factor is 1.
- From now on each day's file is written that evening, as traded. After the next split those files will not be adjusted either. With the rows alone, every one of those days would be wrong without a word.

**Why the future, and not the option prices.** The two agree wherever both exist, and the future is there earlier.

| Measured on day files, 2026-12-25 | Result |
| --- | --- |
| 240 days drawn at random from the days before a split whose contracts had expired by it | 239 give the right product, none a wrong one, 1 none |
| 168 more, at least two for each of 60 stocks, 42 of them with a last ratio of 1.03 to 1.09 | 167 right, none wrong, 1 none |
| Days with a future's price in the share's first minute | 232 of the 240; the other 8 by 09:20 |
| The same days with an option pair in that minute | 108 of the 240 |
| The option pairs' own ratio on 7,828 earlier readings, against the same candidates | 24 fit none (0.3%) |

The one day without an answer in each set is a real discount of the future: CANBK 2022-05-27 at 3% under, ANGELONE 2025-02-28 at 5%.

**Close candidates.** ADANIENT's 1.03 stands beside 1. An opening ratio is within about 1% of the truth on 90% of days, so the half-distance rule separates them, and a day in between is left out. A ratio under 1.02 cannot be told from an ordinary premium, so the table refuses it.

**No look-ahead.** The ratio is known from the first price of the day, which is also the first price any rule can see. Where the future first trades later than the share, the scale is known only from then on. If the strategy may decide before that, the day is left out for that strategy. Its first decision is its earliest entry time, or its session's start when it holds over the close.

**The split's own contract month is the trap.** The earlier survey counts these days as explained, because it compares strikes with the share alone. The option prices tell another story. On 25 days before a row's date, 24 of them with a contract that lived through it, I compared how much call minus put falls for each rupee of strike. It should be 1.

| Contract | Strikes against the share | Call minus put, per rupee of strike |
| --- | --- | --- |
| RELIANCE 2024-10-25, TECHM 2026-11-25, ASHOKLEY 2025-07-08, BPCL 2024-06-12 | new scale | 2.0 |
| CANBK 2024-05-08, COFORGE 2025-06-03, DRREDDY 2024-10-14, NAUKRI 2025-05-02 | new scale | 5.0 |
| BAJFINANCE 2025-06-10 | new scale | 9.9 |
| BOSCHLTD, CONCOR, HINDPETRO, CANBK 2024-05-10 | both scales in one file | no single value |
| ASTRAL, GAIL, IOC, MOTHERSON, SIEMENS, VEDL, ADANIENT | old scale | 1.0 |

So a day can look right by its strikes and hold prices of 2 to 10 times its scale, beside a lot that is already the new one. Repairing them needs a second factor for the option prices, a third for the lot, and a merge of doubled strikes. Leaving them out needs one comparison of two dates.

## 2. What it brings back, and what it loses

The counts are chain days held, from the survey's own list of first and last days for each expiry.

| | Days |
| --- | --- |
| Left out today once all 62 splits are confirmed | 51,199 of 280,072 |
| The split's own contract month, still left out | 405 |
| No product fits (2 of 408 days checked) | about 250 |
| **Back, for a strategy that enters at 09:20 or later** | **about 50,500 (98.7%)** |
| The future trades after 09:15 (8 of 240 days), lost to a strategy that may act from 09:15 | about 1,700 more |

- A strategy on the next or the far future loses one or two more months for each split, by the same rule.
- The seven stocks with a rights issue or a demerger have 7,056 days before it. Today they run silently on two scales. With rows, about 6,900 are put right; 103 are of the contract that lived through it and stay out. TMPV gets none back: all its 48 days are of the contract that lived through its demerger.

## 3. Where the factor is applied

A stock's share prices enter a candle run in three functions, and nothing after them knows of a scale. The replay has a fourth of its own.

| Place | What changes |
| --- | --- |
| `candles/share_scale.rs` (new) | `ShareScale` holds the stock's confirmed rows and the candle root. `on(date, share)` reads the front future and answers the factor, or why there is none |
| `StockSource::equity` | the minutes of the EQUITY file |
| `PathSource::read`, before coarse bars are built | the share's candle in each frame of the chain file, never the VIX beside it |
| `StockPrices::equity_close` | the last share price behind NSE's tick rule (SIM-27) |
| `CandleReplayDay::open_stock` | a replay's share prices (§6) |

From there each of these reads the scaled price with no change of its own: the at-the-money and every strike rule, underlying stops, targets and trails, breakouts, `bar()`, VWAP, momentum, equity legs, the settlement proxy, IV and Greeks by our own model, and the day's opening and closing price in the results.

- **Not scaled:** futures, options, strikes, India VIX, and FYERS' own IV and delta. On RELIANCE 2024-09-20 FYERS' at-the-money IV is 15.9%, so it was worked out on the right scale.
- **Earlier sessions:** no stock candle run reads one from a file. Daily bars, earlier days' values and ranges over days are refused for a stock (SPEC-43 and `candle_refusals.rs`). What a run carries from day to day, such as an average, comes from days already scaled. It starts afresh after a day left out, as today.
- **Volume:** FYERS multiplies the share's volume by a split's or bonus's ratio (every minute's volume divides by it on the 6 whole-ratio days read), and not for a rights issue or a demerger. The factor divides it back for the first two only.
- **Rounding:** the held price is rounded to the paisa, so the price put back is within half the factor in paise: 1 paisa at 2, 5 paise at 10. RELIANCE's 1,488.53 becomes 2,977.06.
- **Only for a run that trades or reads the stock's futures or options** (`reads_derivatives`, as in ENG-23). A strategy of the shares alone keeps the held prices and gives the same bytes.
- **Cost:** one small futures file more on each day before a confirmed row, and nothing on any other day.

## 4. Lots, charges, margin and freeze quantities

**Nothing changes, because no contract that changed its lot is traded before the change.** A lot row belongs to an expiry. A contract that expired before the split has its own old lot there, and the one that lived through it is left out until the new lot is true.

- **Quantity:** the old lot at the old price.
- **Charges:** on the turnover as traded. The rate rows go by date.
- **Margin:** by the contract's key and the quantity. No share price is read.
- **Freeze quantities:** in force by date. For older dates none are entered, so brokerage stays marked "at least".
- **It needs the older lots** (SIM-42) entered. Where E36 T4 stands in a lot from the other side of a confirmed split, it must multiply by the ratio (SIM-41). That is T4's work; `StockSplit` gives it the ratio.

## 5. Positions, settlement, and the kinds of run

- **Over the split day:** left out whole and named, as today. `Splits::crossed` keeps its rule that the split's day always counts.
- **One correction there.** `crossed` also looks for the price step up to ten sessions before the split, by a fall near the ratio. For a ratio of 1.03 an ordinary night would match. It will look only for ratios of 1.1 and more, where the fall must be of nearly 5% at least.
- **Begun before the split's month and still held:** its days in that month are left out, and at the split it is left out whole.
- **Expiry:** a contract that expires before the split settles at the scaled share price. TECHM's November future settles near 1,785, not 892.50. Delivery and its tax follow that price.
- **Per second:** the archive is as traded, so no factor is ever applied. Today ENG-23 leaves out every such day before a split. With rule 1 alone only the split's contract month stays out, because the lot table holds the new lot for it. TECHM and BOSCHLTD get back 85 sessions each, from 2026-07-23 to 2026-11-23.
- **Hybrid:** each day by its own source: a candle day scaled, a seconds day not. Both are then as traded, so nothing steps between them. A candle day whose scale is unknown falls to the archive when minutes come first, as any unreadable candle day does.
- **Days after a split** read nothing from before it, as today (`unread_before`).

## 6. What the run says

| Where | What |
| --- | --- |
| run.json | `share_scales`, absent when empty: `{from, to, days, new_shares, old_shares, first_day}` for each stretch of days on one factor, 1 included |
| The run's labels, so the page, Compare and Claude's answers too | "RELIANCE's share prices are put back as traded on 1,480 days: × 2, before its 1:1 bonus of 2024-10-28" (the count is an example) |
| Days left out | the status `before_split`, which release 1.10.0 already knows |
| Attribution after a run | multiplies by the run's own recorded factor, so it can never use another |

The reasons for a day left out:

- "…before its 1:1 bonus of 2024-10-28; its shares, futures and options are on two price scales" (today's words, for the split's month)
- "…its future opened at 1.53 times its share, which no confirmed split explains"
- "…its future traded later than its share, so the scale is known from 09:21:15, after this strategy's first decision at 09:15:00"
- "…no future's price tells the scale of its share that day"

**Other places that show such a day:**

- **Replay and option simulator:** the shares are scaled by the same function, so chart, manual orders and an attached strategy match the run. A line says "Share prices are × 2 of the held ones, as traded before the 1:1 bonus of 2024-10-28". A replay with a strategy of the shares alone keeps the held prices, as its run does. A day with no factor shows the held prices and says so.
- **Market bars, and Claude's tool for them:** the held prices, unchanged, with a field naming each confirmed split after that day.
- **The market data API:** unchanged. Its manual already says what its prices are.
- **`runs_from` and the first date the setups suggest:** unchanged. They go by the chain, the lots and the charges, and those days now run.
- **The setups' note before Start:** "Before the 1:1 bonus of RELIANCE on 2024-10-28 its share prices are put back as traded. The contract month of the split is left out until that day." Per second: the second sentence alone.

## 7. The table

- **A new column `event`**, null, `rights` or `demerger`. Such a row keeps `kind = 'split'`. Release 1.10.0 refuses any kind it does not know, in the table and in a run's file, and would then build no catalogue. After a rollback it leaves those days out, which is safe.
- **The ratio** stays in `new_shares` and `old_shares`. For the two new events the form takes a decimal factor of at least 1.02 with up to six places: 1.0888 is stored as 1361 for 1250.
- **What the factor must be:** the as-traded price over the held one.
  - **Rights issue:** the adjustment factor in NSE's circular.
  - **Demerger:** NSE publishes none, because it ends the contracts instead. The factor is NSE's published close of the last day before it, over the held close of that day. Both numbers go in the note (question 1).
- **Migration 0030** adds the column and its check. The live release ignores a migration and a column it does not know.
- **Proposals:** as today, for splits and bonuses alone. A rights issue changes the lot by a rounded ratio, which is not the factor. A demerger changes no lot. These rows are entered by hand.

## 8. Which results change, and the proof

**Only new runs of a stock with a confirmed row that trade or read its futures or options, over days before that row.** Stored results never change.

- The golden and determinism tests are not touched.
- `split_days/unchanged.rs` stays, and gains a rights and a demerger row for another stock.
- A run wholly after the last split gives the same bytes but for the row's name in run.json.
- On the test stack: two index runs, a stock without a row, a strategy of shares alone and a sweep, run on 1.10.0 and on the new build, compared file by file.
- The `split_days` tests that expect TECHM's 2026-11-24 to be left out change, because ENG-28 brings it back: it runs on a November contract that expired before the split. The commit says so. I know of no other assertion that changes; one that does is named in its commit.

## 9. The tasks

One commit each. They land together, since the days come back in task 4 and the attribution follows in task 5.

| # | Task | The test that fails first | Files |
| --- | --- | --- | --- |
| 1 | Rights issues and demergers in the table | a VEDL demerger of 2.6634 is entered, confirmed and read back; a factor of 1.01 is refused; the row in run.json reads as a split to a reader without `event` | `migrations/0030_split_events.sql`, `ssp-core/src/splits.rs`, `ssp-app/src/db/stock_splits.rs`, `admin/stock_splits.rs` |
| 2 | The factor of one day | ×2; 1 for a file fetched before the split; ×4 before two splits; none at 1.53; 1.03 told from 1 at 1.005 and at 1.036, none at 1.015; none without a future; a cell's four prices and volume | `ssp-core/src/candles/share_scale.rs` |
| 3 | A stock's candle day opens on its contracts' scale | a day written with the share at half: spot, equity leg, 5-minute bars, tick price and settlement proxy at the traded price, VIX as held; without rows the opened day is equal to today's | `stock_source.rs`, `stock_open.rs`, `path_source.rs`, `stock_price.rs`, `clock/sources.rs`, `candle_stock.rs`, `candle_sources.rs`, `candle_replay.rs` |
| 4 | Days left out by contract, not by date, in every kind of run | a RELIANCE-like day at 1,488.53 sells the 2,980 strike and not 2,440; the split's month, a far future and a late first price are each left out by name; a per-second November day runs; a position over the split is left out whole; VEDL's days run once its demerger is confirmed; a 3% night before a rights issue is no step | `backtest/splits.rs`, `backtest/split_day.rs` (new), `runner.rs`, `walk.rs`, `days.rs`, `candle_walk.rs`, `hybrid_walk.rs` |
| 5 | The run names its factor, and attribution uses it | run.json's stretches and the label; the attribution of a scaled day adds up to its gross profit; a run.json without the field still reads | `backtest/record.rs`, `finish.rs`, `run.rs`, `adjust/view.rs`, `exposure/stored.rs`, `exposure/minutes.rs`, `exposure/minute_quotes.rs` |
| 6 | Replay, simulator and market bars | a replay's fills equal its one-day run's; the simulator's shares stand at the future's scale; market bars name the later split | `candles/replay_day.rs`, `replay_day/build.rs`, `http/replays/candle_open.rs`, `replay/attach.rs`, `replay/attach_candles.rs`, `http/candle_bars.rs`, `mcp/market.rs` |
| 7 | The pages | the form sends an event and a factor; the setup's note; the replay's line | `StockSplitForm.tsx`, `AdminStockSplitsPage.tsx`, `splitNotes.ts`, `format/splits.ts`, the replay's header |
| 8 | Real data on the test stack, the report and the manual | RELIANCE, HDFCBANK, BOSCHLTD, PERSISTENT and VEDL across their rows, §8's comparisons, the measurements of §1 | `docs/engine/reports/`, `docs/manual/` |

`runner.rs` (391 lines) and `attach.rs` (396) are at the limit, so the new code goes into files of its own.

**Size, estimated:** about 850 lines of source and 1,000 of tests, one migration, no change to any stored Parquet table.

**Left out, and why:**

- **Repairing the split's own contract month.** It would win back 405 days, for three factors and a merge of strikes.
- **Rows under 1.02.** RELIANCE's rights issue of 2020 leaves its price 0.9% low before it, and HINDUNILVR's demerger 1.4%: at most a strike or two.
- **The archive's own lot for a contract that lived through a split.** About 20 days for each new split.
- **Finding a missing row from prices.** A stock without any row runs as today, right or wrong.

**Found while building:**

- **A strategy of futures alone reads no share price,** so it needs no factor on a day but the one its contract expires on, where it settles. If that day's scale is unknown its settlement is unknown, as it is on a day with no cash candle.
- **The simulator takes no order for shares,** only for futures and options, so task 6's test orders the future beside them.
- **The first `rights` and `demerger` factors were checked against the held prices.** Putting a held price back must land on the 5-paise steps it traded in, and over 1,400 prices or more one factor alone does that. It is 1.08911 for BHARTIARTL and 1.031476 for ADANIENT, which are the exchange's factors, and 1.042488 for UPL, where NSE's gives 1.042199.
- **For a demerger the published close over the held close is up to 0.5% off:** 2.0210 for SIEMENS where the held prices carry 2.0115, 1.6419 for TMPV where they carry 1.65, 2.6652 for VEDL where they carry 2.67. NSE's close is the average of the last half hour, and ours is the last minute's price. The published close over the opening price of the special session is nearer: 2.0115, 1.6519 and 2.6722.

**After the independent review (2026-12-26):**

- **Small factors.** With *f* = 1.02 a day whose future opened 1.4% over its share took the factor, although 1 was true. What the future costs to carry is now taken off first, and a factor must be closer than a third of the step to the next one. More days of ADANIENT (1.031476) and UPL (1.042488) are left out by it; task 8 counts them.
- **A row dated too early** is measured on its first ten sessions and named in the reason.
- **No rate, no scale:** a day with no risk-free rate in force is left out by name. So is one of a split's first ten sessions whose future fits no scale, or whose futures file is refused.
- **The tick rule's last close** stepped back past a day whose scale was unknown to a close of weeks before, on the old scale. It is now put on the sale's day's scale, or is unknown with its cause. It is unknown as well where the factors stand too close together for the sessions between.
- **Two events of one stock on one day** are refused in those words.
- **A demerger's factor** is the one found in the held prices, since the row undoes what was done to them: 2.01151 for SIEMENS, 1.65 for TMPV, 2.67 for VEDL. The published prices and the factor they give stand in the row's note as the check.
- **A sweep's trials** cannot differ in what they trade or read, so one scale for all of them is right; a test holds it.

## 10. The two questions, answered on 2026-12-25

1. **A demerger has no published factor. May it be NSE's published close over the held close, with both in the note?** Yes. The admin confirms each row.
2. **A strategy of the shares alone keeps FYERS' adjusted prices. Is that right?** Yes, as ENG-23 has it. The same share then reads 1,488.53 in such a run and 2,977.06 in a run with futures or options, and the labels say why.

**Order on live:** a row may be confirmed before this is released. The days it leaves out are refused on live today for want of lot sizes, so it takes nothing away.

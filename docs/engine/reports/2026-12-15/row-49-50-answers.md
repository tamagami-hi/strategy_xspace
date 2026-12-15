# Answers to rows 49 and 50's questions (rows 276 to 306)

The answers to the questions the cloud's build of board rows 49 and 50 met ([row-49-50-questions.md](row-49-50-questions.md), rows 276 to 304), and to rows 305 and 306, which the local review of that build raised. They come from the operator with the local session on 2026-12-15.
- **The operator answered every row,** in five batches, each "Yes, as picked".
- **New rules:** SPEC-32, SPEC-33, SPEC-34, SPEC-35, SIM-34, SIM-35, SIM-36, SIM-37 and PRJ-21. Every other row keeps its "meanwhile" as built, which is now the answer.
- **The work** is the board's row 51 (tally E8 T6 to T15). The operator asked the local session to build it ("you complete the rest of the jobs and no need to wait on the cloud agent").
- **The next question row is 307.**

## Facts checked before the picks

- **The archive's strike axes are wide.** On SENSEX 2026-11-04 the chain held 101 strikes 100 points apart, about ±6.5% of the spot; NIFTY's 101 strikes at 50 points reach further still. A real day never puts the spot off its axis (rows 280 to 282).
- **NSE's F&O contract file names each contract's tick.** The file of 2026-12-14 on `beonedge` (`/srv/data/STRATEGY_SPACE/span/nse/2026-12-14/NSE_FO_contract_14122026.csv.gz`) carries it in `BidIntrvl`, in paise:
  - index options 5;
  - index futures 5, 10 or 20 by index;
  - stock futures 1 to 500 by stock;
  - stock options 1 or 5 by stock.
  
  It holds 242 underlyings, not about 450 (row 291).
- **A result table must match its columns exactly** (`results/table.rs`), so the previous release cannot read a fills or trades table that carries a new column or reason (rows 283 and 295).
- **`1d` is a timeframe the language accepts** (`spec/series.rs`), so a crossing on daily bars is reachable today and never fires (row 278).

## Row 49

- **Row 276: entered holiday years.** As built: a year counts as entered when it holds a holiday row. NSE and BSE never go a year without a weekday holiday.
- **Row 277: signals 6 and 11.** As built, both read as the memory limit. The message also gives the child's last line of standard error when there is one.
- **Row 278: crossings on daily bars (SPEC-32, new).** A crossing on daily or longer bars compares one bar with the next across sessions. The same-session guard (SPEC-28) applies to intraday timeframes only.
- **Row 279: a key hidden by a seek back.** As built: it answers `ahead_of_replay` until the replay reaches its fill, and is not listed in `refused`.

## SPEC-29: ATM off the axis

- **Rows 280, 281 and 282.** As built: a one-strike chain, an off-axis entry that settles at once, and the stored market rows kept. None of them happens on the archive's axes.

## SPEC-30: untraded contracts and cancelled entries

- **Row 283: rule 9 and `entry_cancelled` (SPEC-34, new).**
  - Rule 9 holds: a cancelled entry's exits are stored with the reason `signal`, as the previous release reads them.
  - The result shows them as "entry cancelled" from the run's `entry_cancelled` event, which every such run already writes.
  - The reader keeps accepting `entry_cancelled`, so a later release can store the reason itself.
- **Rows 284 and 285: every untraded contract (SPEC-33, new).** SPEC-30 covers every contract a strategy reads, not options only. A future's or a stock's LTP is unknown while its day volume is 0. So are `straddle()`, straddle bars and spike's minute rows while either leg's day volume is 0. This changes only the first seconds of a day, before both legs trade.

## SPEC-31: session DTE

- **Row 286: one session calendar (SPEC-35, new).** A full weekend session counts wherever sessions are counted:
  - the market-hours hold;
  - `is_trading_day`;
  - margin's session counts;
  - SPEC-23's annualisation;
  - lot coverage;
  - the test stack's copy of the admin tables.
- **Row 287: the worker's DTE charts (SPEC-35).** DTE × weekday and the conditional `mean_dte` follow the run's `dte_basis`, labelled "Session DTE" on a session run, as the Days table is.

## SIM-30: freeze quantities

- **Rows 288 to 291.** As built:
  - the latest dated row wins, by hand or imported;
  - contracts that disagree are listed and the earlier row stands;
  - imported rows are verified;
  - every underlying in the file is imported (242 on 2026-12-14).

## SIM-31 and SIM-32

- **Row 292: SIM-32 was already true.** Accepted. Q261's meanwhile, "not valued", was wrong; the cloud's two tests pin what is built.
- **Rows 293 and 294: India VIX and candle runs (SIM-34, new).**
  - A decision that reads India VIX waits on a VIX frame older than 5 s, as on a stale chain or index frame. On today's archive every file stops at the same seconds, so it changes no result.
  - Candle runs leave `held_decisions` out, since the check does not run there; an empty list would say it had.

## SIM-33: the candle path and the tick

- **Rows 295, 300 and 301: each fill's tick from NSE (SIM-35, new).**
  - The lot import reads `BidIntrvl` day by day, as it reads `MaxTradQty`, giving each F&O underlying and kind its tick in force. Contracts that disagree are listed and the earlier row stands, as row 289 says.
  - The tick replaces the fixed 5-paise and 1-paisa fallbacks wherever a fill lands on its tick. An equity leg stays unrounded until a cash-market source is wired.
  - Per-second runs write `sale_floors.json` too, so both data types round the same way. A run made before this, with a percentage set, may move by one tick's rounding when read again.
  - The view carries each fill's tick, in a file the previous release does not read (rule 9). The worker's `cost_sensitivity` reads it, and stops reporting its levels unknown.
- **Rows 296, 297, 298 and 302.** As built:
  - what no leg holds walks low first under `adverse`, recorded in the run;
  - `low_first` and `high_first` stay;
  - a stored `colour` runs as `adverse` and a new request naming it is refused;
  - each fill records its tick and source, not the rounded amount.
- **Row 299: minute VWAP on candles (SIM-36, new).** A candle minute's price in the minute VWAP is the candle's close, as the per-second VWAP takes the minute's last price, never the extreme frame at *s* + 45.

## Not run in the cloud

- **Row 303: the journeys.** The local session runs the whole suite every round, and fixes what fails before landing.
- **Row 304: the first freeze import.** It is checked on the test stack once this round lands.

## Raised by the local review of rows 49 and 50

- **Row 305: an entry at an extreme frame (SIM-37, new).**
  - Under `adverse`, an entry filled at a bar's extreme frame met the good extreme: a sale at the high, a buy at the low.
  - Now an entry walks its own bar the way that hurts it: a sale meets the low and then the high, a buy the high and then the low. After that bar the leg walks as SIM-33 says.
  - Entries at the open frame and those filled where a condition crossed are unchanged.
- **Row 306: an exit order after a seek back (PRJ-21, new).**
  - The case: a leg placed at 10:00 with an exit booked at 10:30, and the replay sought back to 10:15. An opposite order there opened a new leg, because the book counted the 10:30 exit.
  - Now such an order is refused, naming the later exit. Closing the leg again at 10:15 would close more lots than it holds.

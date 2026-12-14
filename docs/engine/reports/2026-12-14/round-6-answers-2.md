# Answers to round 6's second questions (rows 215 to 225)

The answers to the questions of `round-6-questions.md`: rows 215 to 220, sent while round 6 was building, and rows 221 to 225, from its H1 and H3, from the local session with the operator on 2026-12-14. Each names the rule it applies or changes.
- **The operator's own answer:** Q215.
- **The local session's answers:** Q216 to Q225. They are settled from tally's decisions, the repo's records, the code on `main` (`264879b`), beonedge's candle folders, and for Q216 the public record of NSE's STT rule.
- **Rules:**
  - ENG-13 is new (Q215).
  - SIM-6 is restated (Q216).
  - ANA-39 is restated again (Q221, Q222).
  - Q217 to Q220 and Q223 to Q225 change no rule. They apply SIM-8, SPEC-25, UI-9, round 5's Q187, the strategy spec's VIX `origin`, VAL-2, VAL-3, VAL-7 and rule 20.
- **The work:** the fixes J1 to J10 at the end, and the board's row 44.

## The rows

- **Q215: hold the rows (the operator; ENG-13, new; rule 9).**
  - **Why:** the live release (`bf7394333`, 0.1.1-dev.1281; first written here as `626e890cd`) reads `lot_sizes`, `charges` and `brokerage_plans` through `InstrumentKind::from_name`, which knows six kinds and not `stock_option`.
    - Any `stock_option` row makes its whole tables read fail (`db/tables.rs`, `TablesError::Unknown`), so no run could be priced.
    - A deploy whose health gate fails rolls back automatically, and the database is never rolled back (release_manager's README).
  - **So:**
    - Migration 0018 writes no `stock_option` row.
    - The stock-option lot and charge rows are entered only after the deploy has passed its health gate, as ENG-11's rows are. Round 5's Q186 already said so.
    - From then on, Dhan's daily import adds the lots.
    - The test stack takes them the same way, after its own deploy.
  - **The rollback note:** the deploy doc says that a rollback below this release first deletes the `stock_option` rows. They come back from the kept Dhan files and the seed when the release is deployed again.
- **Q216: no; a stock option is settled by delivery (SIM-6 restated).**
  - **The rule:** STT on the physical delivery of shares in the equity-derivatives segment is the equity delivery rate, 0.1%, charged on the settlement price.
    - NSE set it in July 2018.
    - The CBDT told the Bombay High Court that it applies to every transaction involving physical delivery, and the court upheld NSE's levy.
    - Sources: Business Standard, [2018-08-28](https://www.business-standard.com/amp/article/pti-stories/physical-settlement-in-f-o-to-attract-0-10-stt-cbdt-tells-hc-118082800601_1.html) and [2018-08-29](https://business-standard.com/article/markets/hc-upholds-nse-s-move-to-levy-higher-stt-on-physically-settled-contracts-118082900032_1.html); a broker's FAQ on NSE's physically settled equity derivatives ([PhillipCapital](https://m.phillipcapital.in/uploads/pdf/regulatory/FAQs%20-%20Physcially%20settled%20Equity%20Derivatives.pdf)).
  - **What SIM-6 charges:** the index options' exercise rate (0.125%, then 0.15% from 2026-04-01, on intrinsic value, the long side only) stays as it is for index options, which settle in cash.
  - **A stock option in the money at expiry** is a delivery of shares:
    - Each side of the delivery pays STT at 0.1% of settlement price × quantity. A long option exercised and a short option assigned both pay.
    - The purchaser of the shares pays stamp duty at 0.015%, as for equity delivery (costs reference §1 and the stamp duty table).
    - It pays no exercise STT on intrinsic value.
  - **The rows:** seeded as unverified rows that name these sources. The costs reference gains them, with the open point that no exchange text read so far says whether the exercise STT is also charged on top of the delivery rate.
  - **Before the live deploy,** the local session reads NSE's own circular and corrects the rows if it differs.
- **Q217: yes, both NSE imports take stock options (SIM-8; no rule changes).**
  - **SIM-8** matches NSE's own contract file against Dhan's for every contract of the underlyings StrategySpace holds. It gives the lot where Dhan has none, which is every day before Dhan's first download.
    - `jobs/lot_nse.rs` reads `OPTIDX`, `FUTIDX` and `FUTSTK`; add `OPTSTK` (rule 17).
  - **`fo_mktlots`** gives one lot per stock and contract month. That lot stands for the stock's options as for its futures: NSE sets one lot per underlying, and round 5 found every option lot equal to its future's in all 1,296 stock-and-expiry pairs of Dhan's file.
  - Both write their stock-option rows only after the health gate (Q215).
- **Q218: yes, the stock's own minute volume (SPEC-25, UI-9, Q187; no rule changes).**
  - A stock's spot is the stock. On candles its VWAP is the stock's own, so `vwap(bar(spot))` reads the stock's EQUITY minute bars:
    - each minute's close, weighed by that minute's traded volume (ANA-38's formula);
    - as the replay's stock VWAP and round 5's Q187 do.
  - The chain file's spot frame has no volume, so it is never the VWAP's source.
  - A minute the EQUITY file doesn't hold for the stock is unknown, and says why (rule 5).
- **Q219: yes, allow it (Q187 and the spec's `origin`; no rule changes).**
  - **What `origin` is:** it only chooses which per-second chain file India VIX is read from (strategy-spec, the `vix` filter).
  - **On candles** India VIX has its own file: `1MIN/INDEX/NSE/INDIAVIX` on beonedge, 2,225 day files from 2017. Every origin therefore reads the same series.
  - **So** an `ohlc` or hybrid candle day reads India VIX from that file whatever the origin names, for an index and a stock strategy alike. Remove both refusals in `backtest/candle_refusals.rs`:
    - "reads India VIX from its own chain file's candles, not another's";
    - "India VIX is read from an option chain's candles, which a stock strategy … does not read".
  - A minute the VIX file lacks is unknown, as now.
- **Q220: correct the doc (rule 20; VAL-2, VAL-3, VAL-7).**
  - **What the decisions cover:** the purge belongs to walk-forward and cross-validation splits.
    - VAL-2 and VAL-8: an in-sample trade spanning a split.
    - VAL-7: a tested trade still open at a window's end.
    - No decision purges a hold-out's spend.
  - **Why the spend has nothing to purge:** it is one run of a final configuration over the hold-out (VAL-3), the most recent part of the family's range, so nothing follows it for a held trade to leak into.
  - **So** the code stands. A position open at the spend's end is reported as any run's is (`holding_unclosed`), not dropped, and no `trades_dropped` is written for it.
  - Correct `docs/plans/next/http-api.md` §4 (the `ohlc` paragraph): only a walk-forward window purges a trade held past its end.

### Attribution (H1)
- **Q221: the cloud's meanwhile is right; keep the base view's residual (ANA-39 restated).**
  - Attribution explains the gross P&L.
  - An adjustment's slippage percentage is a deduction after the run (SIM-3): `adjust` moves only the net. So it stays below the gross beside the charges, as the cloud built it.
  - Q208's words "in the part the Greeks don't explain" were wrong. ANA-39 now says so.
- **Q222: yes, read its own minute file (ANA-39 restated; rule 5).**
  - A future leg on a candle day reads its `1MIN/FUTURES` file, and an equity leg its `EQUITY` file.
  - Each is all delta, at 1 per unit, as per second.
  - The files are there (on beonedge `1MIN/FUTURES` holds 205 NSE and 17 BSE underlyings, and `EQUITY` every stock's cash candles). So `not_in_chain_file` stays only for an option strike the day's chain file doesn't list.

### The candle-day replay (H3, SIM-28)
- **Q223: yes, build it (SIM-28; no rule changes).**
  - SIM-28 covers every strategy a minutes-only run takes, and a stock strategy runs on candles (Q187).
  - With the stock walker now shared, the replay follows it by that day's minutes run's rules, labelled as minute data.
- **Q224: the day's source follows the run's daily `data_source` (SIM-28, B4; no rule changes).**
  - A replay opened from a run equals that day of the run, so it opens the day from the source that day ran on.
  - That source is the run's own daily row, not `candles.prefer` worked out again.
  - It needs no new browser read, so `readsOnce.spec.ts` stays at 32. The result page already holds the run's days, or the server reads the row as it opens the replay from the run.
  - The day then takes the run's fill model for a per-second day, and its candle settings for a candle day.
- **Q225: yes, show it (SPEC-6, B4; no rule changes).**
  - The event is SPEC-6's `filter_not_applied`: a DTE filter on an equity strategy, which has no expiry.
  - A replay of such a strategy says the same as its run, once at the day's start, per second and on candles.

## Fixes

Tests first, each with its failing control (rule 12).

- **J1 (Q215).** Migration 0018 writes no `stock_option` row.
  - **What the local review found on `round6`:**
    - Migration 0018 inserts 13 `stock_option` charge rows (`migrations/0018_stock_option_kind.sql:11-33`).
    - The lot refresh writes stock-option lots from Dhan's OPTSTK rows on its first run after a deploy (`jobs/lot_master.rs:24-30, 99`, `jobs/lot_keep.rs:70-85`).
  - **What stays:** the widened CHECK constraints are harmless and stay.
  - **What moves:**
    - The 13 charge rows move to a one-off seed step that the deploy doc names. The local session runs it after the health gate, on the test stack and in the live deploy window.
    - The lot refresh, and NSE's imports (J3), write `stock_option` rows only once that step has run. Mark it with an admin setting that the step sets.
    - A master with no OPTSTK row stays refused, as one missing any other whole instrument is: Dhan's real master always lists stock options. The journeys' master (`ui/tests/e2e/lotMaster.mjs`) gained one in the landing, since its missing row failed every refresh and put the failure on every page.
  - **The rollback:** the deploy doc's rollback section says to delete the `stock_option` rows and the setting first.
  - **The docs:** `docs/manual/containers-and-deployment.md` (which says 0018 seeds the rows) and `docs/plans/next/data-model.md` (the 0018 rows) say so too.
  - **Tests:**
    - The database after all migrations holds no `stock_option` row.
    - A refresh before the setting writes none.
- **J2 (Q216).** A stock option settled at expiry in the money is charged as a delivery: STT 0.1% of settlement price × quantity on each side, stamp duty 0.015% on the purchaser of the shares, and no exercise STT.
  - The rows are seeded unverified, naming the sources, and the costs reference gains them.
  - Index options are unchanged.
  - 0018's `stt_on_exercise` rows for `stock_option` (0.125% and 0.15% on intrinsic value) are the rows Q216 corrects. They move to J1's seed step with the delivery rates. `docs/engine/next/simulator.md` (the lot and charge kinds) says so.
  - **Tests:** a long call, a short put assigned and a worthless option, each on a 1-paisa and a 5-paisa contract.
- **J3 (Q217).** `lot_nse` reads `OPTSTK`, and `fo_mktlots`' stock lot stands for the stock's options. Rows are written only after the gate (J1).
- **J4 (Q218).** On candles, a stock's `vwap(bar(spot))` reads its EQUITY minute bars.
- **J5 (Q219).** Both VIX refusals go. On candles every origin reads `INDIAVIX`'s own 1MIN file.
- **J6 (Q220).** http-api.md §4 is corrected. The local session checks NSE's STT circular for J2 before the live deploy.
- **J7 (Q221).** Keep the residual as built; only the docs follow ANA-39's words.
- **J8 (Q222).** A future or equity leg's attribution on a candle day reads its own 1MIN file. Tests: a future leg and an equity leg on a candle day, each explained as delta.
- **J9 (Q223, Q224).**
  - The candle-day replay follows a stock strategy.
  - A day opened from a hybrid run opens from that day's `data_source`.
  - Tests: a stock strategy's candle-day replay equals its minutes run; a hybrid run's candle day opens on candles. `readsOnce` stays at 32.
- **J10 (Q225).** The replay shows SPEC-6's `filter_not_applied` event as its run does.

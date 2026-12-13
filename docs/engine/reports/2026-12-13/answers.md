# Answers to the open questions of 2026-12-13

The answers to `open-questions.md` (on `claude/strategy-space-work`, `8aca27f`), from the local session with the operator on 2026-12-13.
- **The operator's own answers:** rows 160 and 161, Q-117, and the seven rows of the last section (171, Q125, Q128, Q136, Q149, Q155 and Q158), all as recommended.
- **The local session's answers:** every other row. The operator asked it to settle what it could from the records.
- **Recording:** the new decision ids below go into tally when round 3 lands.
- **Build order:** the cloud builds the remaining plan from this file. The fixes at the end come first.

## The new rules

- **PRJ-17 (the operator): a strategy runs on the data that exists.**
  - **The choice:** after preparing a strategy, the user picks the data it runs on:
    - seconds (1 s);
    - minutes (1m, or a coarser timeframe such as 3m or 5m);
    - both, side by side for comparison.
  - **What is offered:** run setup offers only what the underlying, the instruments the strategy needs and the range actually hold. Where only one kind exists, it is the only choice.
  - **A missing day:** a day without the chosen data runs on the data it holds, and names its source (ENG-12).
  - **Both:** a seconds run and a minutes run of the same document over the same range, opened together in Compare. Each run uses only its own data, and the days only one source holds are named.
  - **Instruments follow the strategy:** a stock strategy that trades options reads the stock's option candles.
- **ENG-12 replaces ENG-4 (the operator): the hybrid mode is one range across both sources.**
  - Each day runs on the finest data it holds: per second where the archive has the day, minute candles before it. Each day names its source.
  - A position carries across the boundary (E1 T4).
  - The data choice of PRJ-17 sets the preference.
- **SID-5:** a stock option has a key, `OPT:NFO:<STOCK>:<expiry>:<strike>:<CE|PE>`. It is spelled like the index options' keys in security-id-plan §2, and appended as SID-3 says.
- **SID-6:** `registry_check` also runs once a day after the candle root changes: after the minute save, and after a backfill stage's conversion. It is not only at start and after an archive change.
- **SID-7:** an ohlc run names its instruments by the registry's ids, so a candle fill and a per-second fill of one contract carry one id. Old runs keep their files (rule 9).
- **BAR-8:** a run's 3m to 60m bars come from the timeframe's own FYERS file where one exists; otherwise they are built from the 1-minute candles. Built bars:
  - are aligned to 09:15 IST and labelled derived;
  - are exact for open, high, low, close and volume when every minute is there;
  - are flagged partial, never hidden, when a minute is missing;
  - include a short last bar (15:15 to 15:30 on 60m), flagged short.
- **SIM-25:** on candles, the expiry settlement proxy is the mean of the 30 one-minute closes from 15:00 to 15:30, rounded as SIM-7 says and flagged approximate. The settlement event counts minutes captured out of 30 expected, not seconds.
- **SIM-26:** a view's slippage percentage stops at the same floor as the fill (SIM-23): no view shows a sale below the exchange's minimum.
- **SIM-27:** on candles every option sale floors at 5 paise: index and stock, NSE and BSE. That is the exchanges' minimum option price. Futures and equity have no floor, since no slippage percentage takes them near zero.
- **SPEC-26:** in an ohlc run, `bar()` is allowed when its timeframe is a whole number of the run's bars.
  - The bar is built from the candles by BAR-8's code, and seen from its closing frame.
  - `vwap(bar(…))` then works on candles, as SPEC-25 meant.
- **PRJ-18:** an alert on delta or on the underlying is added with its direction, "crosses above" or "crosses below", chosen by the user.
- **UI-17:**
  - Run setup, sweep setup and the hold-out form offer PRJ-17's choice: Seconds, Minutes with the timeframe, or Both, where the data holds them.
  - The candle fields have no default (rule 7): `bar_timeframe`, `candles.path`, `candles.slippage_paise`, `candles.iv`.
- **UI-18 (the operator):** the Fibonacci ladder line is drawn at a factor the user sets on the chart, ×1.00 until one is entered.

## The rows

- **160: B, widened by PRJ-17 (the operator).**
  - A stock strategy on candles trades what its document names, each from the minute data that holds it: the stock's equity (EQUITY), its futures (FUTURES) and its options (CHAIN, key SID-5).
  - A leg the data does not hold on a day is refused for that day, naming why. The 14 BSE stocks' options are refused by name (SRC-12).
  - Stock-option lots come from the lot table. A contract with no lot row is unknown and named (rule 7).
  - The floor is SIM-27.
- **161: A, with PRJ-17 (the operator).** ENG-12 replaces ENG-4.
- **162: A.** spike() and VWAP stay refused by name at 3m to 60m. Run setup still offers 1m for such a strategy and says why the coarser timeframes are not offered.
- **163: A.**
- **164: keep 09:15; accept a short last bar (BAR-8).**
  - Checked on beonedge: FYERS's own coarse candles sit on the 09:15 grid (a 5-minute candle at 12:40, a 30-minute at 12:15, a 60-minute at 09:15).
  - FYERS's coarse folders hold only one-candle answers at the edge of the finer data, and the converted `30MIN/` and `60MIN/` folders are empty. So coarse runs get their bars from the 1-minute candles (Q-116).
  - Stamp a short bar's frames inside the session. Today the 15:15 bar's quarter frames fall after 15:30 and are cut.
- **165: B with C (SIM-25).**
- **166: A.**
- **167: A.**
- **168: B (PRJ-18).** The one read of the day's quotes is accepted. Read it once per session, though: today every add or edit reads it again.
- **169: A.**
  - The local session runs `ssp-app check register --candles` on the test stack before the live deploy, measuring its time, peak memory and log size, and writes it up.
  - If the log passes about 50 MiB, the feed re-reads only the appended tail.
  - Fix F1 first.
- **170: B (SID-6).**
- **171: A (the operator).** Accept it, and name it in the rollback notes of `docs/manual/containers-and-deployment.md`.
- **172: B (SID-7).**
- **173: A** (SRC-13; no new rule). Fixed by F7.
- **174: A, before the live deploy, as UI-17.**
- **Q-116: B (BAR-8).** The real files leave no other way: without it no coarse run reaches any recent day.
- **Q-117: C (UI-18, the operator).**
- **Q-118: A (SIM-26).**
- **Q-119: C (SIM-27).**
  - Not A: a floor read from contract data would be unknown wherever the data gives no tick, and an unknown floor makes the fill unknown.
  - Every option on NSE and BSE has the same 5-paise minimum.
- **Q-159: B (SPEC-26).** PRJ-17 lets any strategy run on minutes. SPEC-25's `vwap()` needs a bar series, which is refused on candles today: `vwap(bar(option(…),"1m"))` is refused at run creation.

## Round 4's Q121 to Q158 (`round-4-questions.md`)

### The simulator page
- **Q121: yes.**
- **Q122: yes,** but the figure says "since 09:15", not a bare "change". Later, the previous session's last spot where the archive holds that day.
- **Q123: no.** Since E4 T6 a candle replay reads the day's `1MIN/FUTURES` file and charts it. So the chain's future row shows the minute close at the replay's second, as the chart does. `UnderlyingFacts.tsx:66` still says "priced when ordered".
- **Q124: yes,** one tab per expiry the day holds.
- **Q125: B (UI-19, the operator).** Unticked, the Greeks per unit; ticked, the whole position (lots × lot size).
- **Q126: yes.**
- **Q127:** list refused orders too, with the refusal's words and second.

### The Fibonacci ladder
- **Q128: B (UI-20, the operator).** Graded in one hue, darkest for the 89-bar EMA and lightest for the 8; the EMAs dotted, the ladder solid.
- **Q129:** the ×1.00 note gives way to UI-18's factor field, which shows the factor in use.
- **Q130:** no axis label; D32's steady axis wins.

### CI
- **Q131: acceptable.**
- **Q132: acceptable.**
- **Q133: yes.**
- **Q134: no refusal.** `tools/ci/local.sh` runs on the operator's machine, not on beonedge, and PRJ-6 lets work run during the session.
- **Q135: yes.**
- **Q136: A (REL-2 as replaced, the operator).** CI runs on a push to `main` and on pull requests, each job only for what changed; DEP-9's local run stays the gate.

### The analyses dropped
- **Q137: yes.** Drop `hmmlearn` and `ruptures` from `pyproject.toml` and `uv.lock`. Keep `statsmodels` for CUSUM.
- **Q138: yes.**
- **Q139: yes.**
- **Q140: yes.**
- **Q141: yes.** Add `conditioning` to the `regimes` kind.
- **Q142: acceptable.** Stored reports keep their numbers (rule 9). Name the change in the build log.
- **Q143: yes.** `ssp-app` copies `metrics.json` into the job folder, and the worker reads the headline figures from it.

### The analyses fixed
- **Q144: yes.** A debit or zero credit leaves the share unknown, naming why.
- **Q145: yes.**
- **Q146: yes.**
- **Q147: yes.**
- **Q148: no.** Cluster the intervals by day, by resampling whole days or one figure per day. The review's point was that losing days cluster.
- **Q149: A (ANA-39, the operator).** An `attribution` job queued like `queue_margin`, so every run carries it, built after the board's rows.

### The analyses added
- **Q150: yes.**
- **Q151: yes.**
- **Q152: yes.**
- **Q153:** keep the view's charges, labelled "charges as run".
- **Q154: yes.** The child may read the run's `equity.parquet`, checked against data-model §3's columns.
- **Q155: B (ANA-40, the operator).** An admin table of event days (budget, RBI policy, results days, elections), filled by the admin, each row naming its source. P&L by event day reads it, and stays unknown for a day the table does not cover (rule 7). The review asked for P&L by event day, so the table is wanted.
- **Q156: yes.**
- **Q157: yes.**
- **Q158: B (the operator).** Keep P&L by IV percentile; drop the rank table. Stored reports keep their labels (rule 9).

## Fixes the local review of round 3 found (build these first)

Two read-only reviews of `c99fe38..6d8526d` found them. Each was checked in the code. File:line refers to `6d8526d`.

### Market data and engine
- **F1.** `registry/candle_keys.rs:267-276`: `stock_keys` drops a whole EQUITY file at any symbol that is not `-EQ`.
  - On beonedge the 2026-12-02 EQUITY header lists 653 BE, SM and ST symbols beside 2,417 `-EQ`, so no stock gets an id from the candle files.
  - Skip those symbols by name, as `equity_stocks` does.
- **F2.** `candles/calendar.rs:64-79`: `stock_days` reads EQUITY and CHAIN but never the stock's `FUTURES/` folder, which answer 8 named. The 17 `FUTURES/BSE/` stocks are never reached.
- **F3.** `spec/entries.rs:58`, with `ENTRY_AT_MAX_DELAY = 60`, assumes 15-second frames, so an entry at a time is missed on 10m to 60m runs.
  - Example: on a 15m run with an entry at 09:20, the first frame is 150 s late, so the run trades nothing.
  - Fire at the first frame at or after the time, within one frame of the run.
- **F4.** `backtest/candle.rs:73`: a day held only at an intermediate timeframe is in neither set and is missing from the days left out. Every day left out must be named.
- **F5.** `candle_open.rs:66-80`: `heap_bytes` counts the futures file, but nothing checks it against the day's memory budget. Refuse over budget, naming it, as a per-second day does.
- **F6.** The minute straddle rule (ATM, CE + PE, the smaller volume) is written twice: `candles/minutes.rs:97-112` and `replay/candle_lines.rs:54-91`. Keep one (rule 17).
- **F7.** `ui/src/replay/DayBar.tsx:20-21,72`: `canReplay` and the home calendar's `chainNames` drop `minutes_only` entries. Offer them, marked "minutes only" (row 173), with the Vitest test and the journey that E4 T2's plan asked for.

### The simulator page
- **F8.** `PayoffTab.tsx:89` shows a bare "POP". Show the basis the server sends (`basis.pop`) under it, as PRJ-15 says.
- **F9.** "Risk/reward" (`PayoffTab.tsx:57-59,90`) shows profit ÷ loss. Show |max loss| ÷ max profit under that label.
- **F10.** `PayoffTab.tsx:82`: the "MTM now" marker plots the whole book against the included legs' curves. Plot the included legs' MTM.

### The worker
- **F11.** Build the corrected IV-minus-RV bucket the review asked for. c8220802 put the variance premium on one basis, so the reason in `decisions/filters.py:44-47` is stale.
- **F12.** Two copies:
  - `tail.return_on_margin` repeats `margin.mean_daily_return_on_margin` (D41). Drop the tail's.
  - Two charts of mean P&L per position by entry time: keep the 5-minute `entry_time` (Q150) and drop `charts_time_of_day_mean`. Stored reports keep their labels (rule 9).
- **F13.** Units:
  - `dependence_follows`'s `low` and `high` print as decimals beside a percentage share; print both as percentages.
  - `mae_pct_of_credit` prints without its % sign.
  - `tail.py:138` puts "positions in a bucket" on a count of days.
- **F14.** `hold_variance.py:106` takes the implied side from the IV at the session's open. Use the IV at the entry second.
  - A missing exit-day row (`realised_over`, `:62-65`) must leave that position's premium unknown, not drop the day's variance. The reviewer suspected this and could not confirm it; check it.
- **F15.** Two ways of matching legs to positions: `excursions.py:43-51` and `decisions/held.py:78-131`.
  - With per-side books that overlap in time, `holds` marks a position unmatched.
  - Keep one (rule 17).
- **F16.** `AnalysisTables.tsx:36-37` adds interval columns for `regimes_markov_conditional` and `regimes_hmm_conditional`, which bc2f7b41 stopped writing. Drop the new entries. Keep what older stored reports need to render.
- **F17.** The Monte Carlo's ruin stays against capital × the strategy's ruin level (ANA-8, a recorded decision), not margin. No change.

### Rules
- **F18.** Files over 400 lines: `ui/src/components/icons.tsx` (405) and `tests/python/ssp_worker/analyses/test_walk_forward.py` (493).
- **F19.** `ui/tests/e2e/charts.spec.ts:46` and `traces.spec.ts:27` still wait for "MAE against MFE", which 3c9967c4 renamed. The local session fixes this in round 3 if CI fails on it.

## The seven rows the operator answered (2026-12-13: all as recommended)

The choices as they were put, kept for the record. Each answer is the recommended choice and is also given in its row above.

- **171. A rollback past this release.**
  - **What happens:** the previous release reads the registry log, but its rebuild check stops at the first candle batch. It reports `reproduced: false`, and `ssp-app check register` exits refused, until the newer release is back. Its feed's first and last dates can also be wrong, since it counts the candle dates.
  - **A:** accept it, named in the rollback notes of `docs/manual/containers-and-deployment.md`.
  - **B:** register candle ids on live only from a later release, once a rollback past this one is no longer expected.
  - **Recommended:** A. A rollback past this release is unlikely, and the report says why the check stops.
- **Q125. The simulator's Greeks.**
  - **Built:** per lot, unless the lot-size switch is ticked.
  - **A:** as built.
  - **B:** unticked, per unit; ticked, the whole position (lots × lot size).
  - **Recommended:** B. A per-unit figure and a whole-position figure are the two readings a trader checks; per lot is neither.
- **Q128. The ladder's colours.**
  - **Built:** all seven lines share one colour, the EMAs dotted and the ladder solid.
  - **A:** as built.
  - **B:** graded in one hue: darkest for the 89-bar EMA, lightest for the 8.
  - **Recommended:** B, so the lines can be told apart without a legend.
- **Q136. REL-2's record.** REL-2 still says CI runs on every push. Since `24f548b9`, CI runs on a push to `main` and on pull requests, each job only for what changed.
  - **A:** REL-2 becomes that, with DEP-9's local run still the gate.
  - **B:** CI runs on every push again (revert the trigger change).
  - **Recommended:** A. GitHub's minutes ran out, and DEP-9 already makes the local run the gate.
- **Q149. Greek attribution in every run.**
  - **Built:** attribution runs only when asked for. Running it in every run needs an `attribution` job in `ssp-app`, queued like `queue_margin`.
  - **A:** build it after the board's rows, before or after the live deploy as the operator says.
  - **B:** build it now, before the live deploy.
  - **C:** keep it asked-for.
  - **Recommended:** A. The review calls theta against gamma the core of this edge, but nothing on the board waits for it.
- **Q155. Where event days come from.**
  - **Built:** no file marks event days, so P&L by event day reads unknown.
  - **A:** leave it unknown.
  - **B:** an admin table of event days (budget, RBI policy, results days, elections), filled by the admin, each row naming its source.
  - **C:** a list kept in the repository.
  - **Recommended:** B if P&L by event day is wanted, else A.
- **Q158. IV percentile against volatility rank.**
  - **Built:** both tables, which overlap.
  - **A:** keep both.
  - **B:** keep P&L by IV percentile and drop the rank table.
  - **C:** keep the rank table and drop the percentile.
  - **Recommended:** B. The review asked for the percentile table.

# Answers to round 5's questions (rows 175 to 206), and the local review of round 5

The answers to `round-5-questions.md`, from the local session with the operator on 2026-12-13.
- **The operator's own answers:** Q178 and Q198.
- **The local session's answers:** every other row, settled from the records as the operator asked.
- **Fixes:** the local review of round 5 (`4106864..85f1d48`) found the fixes G1 to G13 at the end. Build them first.
- **SIM-27 restated (G13):** the checks on beonedge's data found that a stock option's minimum price can be 1 paisa.
- **Next:** then row 36 (E6 T5, ANA-39) and row 37 (E5 T2 and the closes' docs).

## The rows

### The fix round
- **Q175: yes.** A 1m candle entry waits for the bar (60 s), so every 1m result stays as it was; a coarser run waits one bar.
- **Q176: no; fix the server's figure.** `ssp-core`'s payoff gives `risk_reward` as the max loss over the max profit, and the page reads it. Drop the page's own sum: one figure, worked once.
- **Q177: yes.** Total MTM is the whole book's; the payoff's marker is the included legs'.
- **Q178: yes, write it (the operator, ANA-41).** The engine writes each position's ATM IV at its entry second, as an optional column; old runs read it as unknown. The worker takes the implied side from it. Meanwhile, not the smile's ATM IV: that IV is from another moment.

### Bars and settlement
- **Q179: yes.** SIM-26 says no view shows a sale below the minimum: a per-second view's slippage percentage stops at the same floor.
- **Q180: yes.** Settlement reads the day's 1-minute closes wherever the 1MIN file holds the day, so every timeframe settles alike. Only where no 1MIN file exists does it take the bars' closes, counting them and flagged approximate.
- **Q181: build from 1m.** Wherever the 1MIN file holds the day, a coarser run builds its bars from it. A timeframe's own file is used only where no 1MIN file exists. On beonedge FYERS's coarse folders hold one-candle answers at the edges of the finer data, so an own file there is a single bar. BAR-8 is restated so.
- **Q182: yes for the warm-up; no for volume.** No warm-up from the per-second archive: each source warms up on its own. A bar's `.volume` on candles reads the minute volumes the candles hold, as SPEC-25's VWAP does: open the volume column when a document reads it, rather than refusing it.
- **Q183: no; fix it (SIM-20).** A condition already true at the first frame cannot be placed by the crossing walk, so it fills at the next frame if it still holds there. `spot > 0` enters at the second frame on candles. That it never enters is a bug.

### Stocks on candles
- **Q184: meanwhile refused by name.** A stock whose tradingsymbol is not capital letters and digits stays `no_key`, and its option legs are refused, naming why. The local session will propose a key form after reading how the registry keys those stocks' futures.
  - On beonedge, Dhan's file of 2026-12-11 names exactly four NSE F&O stocks so: BAJAJ-AUTO, GVT&D, M&M and NAM-INDIA.
- **Q185: yes, register them (SID-4).** See G2.
- **Q186: yes.** The lot import takes Dhan's OPTSTK rows (SIM-8), and `InstrumentKind::StockOption` joins `ALL` so its lots can be entered. The charges seed adds stock-option rows from the costs reference, as unverified rows naming their source. Live gets them in the deploy window, as ENG-11's rows do.
  - **Checked on beonedge:** the test stack's Dhan file of 2026-12-11 holds 108,783 OPTSTK rows (73,887 NSE, 34,896 BSE) over 434 stock-and-exchange pairs. In all 1,296 stock-and-expiry pairs, a stock's option lot equals its future lot.
  - **Charges (costs reference §2):**
    - NSE: stock options pay NSE's equity-options rate, ₹3,553/cr of premium with IPFT, as index options do.
    - BSE: stock options pay ₹500/cr of premium; BSE stock futures pay nothing.
    - STT is as for index options.
  - **The floor:** see G13: a stock option's minimum price is not always 5 paise.
- **Q187: as an index.** Every timeframe BAR-8 builds, VWAP from the minute volume (UI-9 lists the stock's), and India VIX from its own candle file.
- **Q188: yes.** A stock option leg holds overnight on candles as an index option does (E1 T4), settled at expiry by SIM-25.
- **Q189: yes, write it.** A stock run's `candle_fills` is written as an index run's is (rule 15).
- **Q190: yes, refuse it by name.** The archive holds no stock options. See G3.
- **Q191: no.** At most once a day, as SID-6 says. See G4.
- **Q192: done locally.** `4bfa7fb` regenerated the candle fixtures with Python 3.14 and tickvault.

### The simulator page
- **Q193: weight each leg by its lots.** With the switch off, the total is the whole position's Greeks over the lot size, so a 2-lot leg weighs twice a 1-lot leg. With it on, the whole position. See G5.
- **Q194: yes.** The 89-bar line is the strongest on either theme: darkest on light, lightest on dark (UI-20's intent).
- **Q195: yes.** An alert fires only on a crossing. When the value is already past its level as the alert is set, the page says so.
- **Q196: yes.** One source for the headline figures; a null there reads unknown (rule 5).

### The data choice
- **Q197: already built.** `SpendHoldout.tsx` reads the catalogue for the hold-out's dates (`de951c3a`).
- **Q198: runs only (the operator).** Both stays a run-setup choice; sweep setup and the hold-out form take Seconds or Minutes. A hold-out is spent once (VAL-3). UI-17 is restated so.

### Hybrid
- **Q199: no separate hybrid choice; the chosen type wins (PRJ-17, ENG-12).**
  - **Seconds:** each day runs on seconds where the archive holds it, and on minutes on the days only the candles hold.
  - **Minutes:** each day runs on minutes where the candles hold it, and on seconds on the days only the archive holds.
  - **Both:** the two runs, each on its own data only, opened in Compare, which names the days only one holds.
  - Each day names its source. See G6.
- **Q200: restart at a change of source.** An expression with memory carries nothing across a change of source: it restarts its warm-up on the first day of the new source, as at a run's start, and that day says so. Nothing is refused for it.
- **Q201: yes, build them.** A stock strategy, and a hybrid sweep, walk-forward and hold-out, as the ohlc ones (E1 T1). After G1 to G12.
- **Q202: yes.** An archive day a per-second run leaves out runs on candles where they hold it, naming its source and why the archive's day was not used.
- **Q203: yes.** Each day fills by its own source's model; the run names both.
- **Q204: yes, locally.** The local session makes a candle fixture next to an archive day, so the carry across a change of source is tested on adjacent days. See G7.
  - **The real seam, on beonedge:** NIFTY's first archive day is 2026-07-23, a schema-1 day. The FYERS chain files hold every day up to it (2026-07-22 the last before) and overlap the archive to 2026-12-01.
  - So a Seconds run moves from minutes to seconds between 07-22 and 07-23, and (Q202) the untrusted schema-1 days run on minutes too.
  - The fixture copies that: a candle day on the trading day just before the journeys' first archive day, 2026-10-19.
  - **Who does what:** the cloud writes its day spec in `tests/fixtures/candles/generate.py`: a `hybrid_days.py` whose chain matches the archive day's expiry (2026-10-20) and strikes. It also writes the tests that read it, and pushes them failing on the missing files. The local session then runs the generator with Python 3.14 and tickvault and commits the files and the manifest, as for Q192.
- **Q205: yes, with an underlying.** A results day belongs to its stock (or index), not to every underlying. See G8.
- **Q206: yes.** The test stack's copy scripts copy `market_event_spans` when the dump holds it.

## Fixes the local review of round 5 found (build these first)

Two read-only reviews of `4106864..85f1d48`. File:line refers to `85f1d48`.

- **G1.** `catalogue/sources.rs:39-44`, `:55`: `run_reads(Stock)` is always `["equity"]`, so run setup refuses Minutes for a stock strategy with futures or option legs, though `7df64b6b` and `e24cc11c` run them on candles.
  - Example: a RELIANCE strategy selling a CE reads "an ohlc run reads only the equity…".
  - Offer what the candles hold for the stock's futures and options.
- **G2.** `registry/candle_keys.rs:188` refuses every `FUTURES/BSE/<stock>` batch as unclassified, so the 17 BSE stocks' futures never run on candles.
  - The leave-out reason ("registry_check registers the candle files") and the refusal at `candle_refusals.rs:89` ("its futures can") are both untrue for them.
  - Register them (Q185), keyed and charged by their own exchange, not as `FUT:NFO` with NSE's rows.
- **G3.** `spec/validate.rs` no longer refuses `E_STOCK_OPTION`, and `replay/attach.rs:88` never calls `check_run`. A stock option strategy now attaches to a per-second stock replay and fails leg by leg. Refuse it there, naming why (Q190).
- **G4.** SID-6 is half built. Only `tools/fyers` frames writes `candles.changed.json`, and the daily minute save (tickvault, another repository) writes nothing. With SID-7, every newly saved day is left out of ohlc and hybrid runs until a restart.
  - `ssp-app` checks the candle root itself, once a day after the session, for files newer than the last registration; the mark stays a trigger too.
  - Q191: at most once a day.
- **G5.** `ui/src/simulator/greeks.ts:40-50`: the per-unit total adds each leg's per-unit figure regardless of quantity.
  - Example: sell 2 lots of the 26000 CE (delta 0.40) and buy 1 lot of the 25800 CE (0.55). Unticked the total reads +0.15 (long); ticked, short. The sign flips.
  - Weight by lots (Q193), and label the unticked total "per unit of the lot size".
- **G6.** `hybrid_days.rs:54-66` always prefers seconds, and Seconds, Minutes and Both do not apply PRJ-17's missing-day rule: a Seconds run still leaves out the days only candles hold. Build Q199.
- **G7.** `backtest/candle_run.rs:158` calls `fill_candles` on every fill of a hybrid run, and `candle_fills.rs:37-50` has no filter on the day's source. A per-second fill stamped at :00, :15, :30 or :45 on a day FYERS also holds gets candle marks in `candle_fills.json`.
  - Keep only fills on the candle days.
  - The carry test (`hybrid.rs:221-266`) ends `expiry_session_missing` over a gap of weeks; add one where a candle-opened position exits at a per-second price on the next day, with the local fixture (Q204).
- **G8.** `python/ssp_worker/event_days.py:6`: `market_events` has no underlying column, so one TCS results day marks every NIFTY position that day as an event.
  - Add an optional underlying to an event (additive migration; absent means every underlying, as for budget or RBI days).
  - P&L by event day matches the position's underlying.
- **G9.** `analyses/decisions/exits_path.py:107-137`: each minute averages only the positions still open, so late minutes show the survivors, and the title and axis don't say so; say it.
  - A per-side book's sides (D60) overlap, so `alone()` (`:42`) leaves most positions unknown. Work the path per book, the sides summed, when they open together.
- **G10.** Q181 and Q180: `path_source.rs:205` builds bars from 1MIN only when the coarse file is missing, and `settle.rs:151` settles a coarse run on its bars' closes. Build and settle from 1MIN wherever it holds the day.
- **G11.** Q182 and Q183: a bar's `.volume` on candles reads the minute volume, and a condition already true at the first frame enters at the next (SIM-20).
- **G13. SIM-27 restated: an option sale on candles floors at its own contract's tick, not always 5 paise.**
  - **The evidence:** on beonedge, Dhan's file of 2026-12-11 gives TICK_SIZE 5 paise for every index option (NSE and BSE) and every BSE stock option. For NSE stock options it gives 5 paise on 63,388 contracts and 1 paisa on 10,499. The costs reference (§ tick sizes) says the same: an NSE stock option's tick is ₹0.01 below an underlying of ₹250 and ₹0.05 from it.
  - **The floor:** Dhan's TICK_SIZE where its file lists the contract that day. On a day before Dhan's files, NSE's rule by the underlying's last known price, flagged in the fill as "NSE's rule, its start date not known".
  - `2d084b8a` floors every option at 5 paise, which stops a 1-paisa stock option's sale too high. Fix it, tests first.
- **G12.** Rules and small things:
  - Files over 400 lines: `registry/key.rs` 420, `candle_keys.rs` 423, `jobs/runner.rs` 401, `ui/src/api/types.ts` 406.
  - An unregistered candle day's status reads `no_data`; name it `unregistered`.
  - `quotes_kept` is set even when `alerts_asked` refused before storing the quotes.
  - The ladder line takes the 89-bar EMA's shade; give it its own.
  - `charts_leg_mean`'s title says "with its 95% interval"; say it is clustered by day.

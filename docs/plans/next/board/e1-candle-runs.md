# E1: every run kind on candles (C1's later tasks)

**Milestone:** E1, group engine, in tally's ledger. **Who:** cloud for T1 to T5, plus the docs of T6; local for T6's records and the real-data checks.

**Changed by [the answers of 2026-12-13](../../../engine/reports/2026-12-13/answers.md):** T3 now covers a stock strategy's options too, from the stock's `CHAIN/` candles (row 160, PRJ-17, SID-5, SIM-27); T5 is ENG-12's one range across both sources, not ENG-4's (row 161). New: T7 bars from 1-minute candles (BAR-8), T8 `bar()` on candles (SPEC-26), T9 settlement and floors (SIM-25 to SIM-27), T10 the data choice in the setups (PRJ-17, UI-17): the README's rows 29 to 32. The answers' fixes F3 and F4 apply to T2.

## What exists (C1, built and live on the test stack)

- **An ohlc run** (`data_mode: "ohlc"`, with `candles: {path, slippage_paise, iv}` and `bar_timeframe: "1m"`) runs a builder strategy on FYERS's 1-minute candles. The method, SIM-24, as built:
  - Each 1-minute candle is walked as four frames stamped s+15, 30, 45 and 60: the open, the two extremes (ordered by the spot candle's colour, or by a fixed `low_first` or `high_first`), and the close. Each option follows the spot's path by its side.
  - Entries are judged at close frames and fill with the time exit at the next frame. Condition and risk exits fill at their own frame.
  - EMAs are fed by every frame at length × 4. The held IV score is read at the close, and IV is worked at closes only.
  - The cautious result is each day's worse of `low_first` and `high_first`.
  - See `docs/engine/next/simulator.md` §2 ("An OHLC run").
- **Weekly-option strategies** run on candles only from 2022-04-08, the first day whose nearest expiry FYERS holds is a weekly (SIM-17). Margin before the first SPAN day stays unknown and named (VAL-10).
- **The refusals that E1 lifts** are all in `crates/ssp-app/src/http/run_ohlc.rs`, called from `run_setup.rs`:

| Line | Refusal today | Task |
| --- | --- | --- |
| `run_ohlc.rs:45` `whole_runs_only` | "an ohlc sweep / walk-forward / hold-out spend … until then only a single run reads candles" | T1 |
| `run_ohlc.rs:98` | "an ohlc run reads 1m candles; bar_timeframe … " | T2 |
| `run_ohlc.rs:104` | "a stock strategy (…) on candles …" | T3 |
| `run_ohlc.rs:109` | "an ohlc run is intraday; a BTST or positional strategy …" | T4 |
| `run_setup.rs:288` | "a hybrid run waits on C1's later tasks" | T5 |

- **The single run's candle path:** `crates/ssp-core/src/backtest/candle_run.rs` (entry), the candle catalogue `ssp_core::catalogue::candles::candle_catalogue` (used by `crates/ssp-app/src/catalogue.rs` and `run_ohlc.rs:117`), and the job side `crates/ssp-app/src/jobs/builder_work.rs:91`. The candle files' layout and reader rules are in `docs/market_data/next/candles-plan.md` (§ "D73 reads three folders of 1MIN/", the stamp rule: a candle is visible from its close, start + 60 s).
- **Fixtures:** `tests/fixtures/candles/` (`OHLC/1MIN/…`, `generate.py`, `days.py`, `path_days.py`, `cas_days.py`, `RUN/`). Find the ohlc tests to copy with `grep -rl "ohlc" tests/integration tests/unit`.

## T1: ohlc sweeps, walk-forwards and hold-outs

**Landed** as `d176a13` on Fri 11 (round 1). `backtest::candle_trials` runs every trial on candles and checks them all before writing any. `jobs::sweep_source` picks the candle or per-second path from the sweep's row, and the candle settings are stored in `runs.candles` (migration 0013's column). A trial held past its window's end is refused, naming E1 T4, which must lift that refusal.

**What:** lift `whole_runs_only`, so that a sweep trial, a walk-forward window and a hold-out spend run through the same candle path as a single ohlc run.

**Where:** `run_ohlc.rs:45` and `run_setup.rs:263`, the sweep, walk-forward and hold-out handlers and their jobs (`crates/ssp-app/src/jobs/`). `crates/ssp-app/src/db/sweeps.rs:148` stores `data_mode` and `bar_timeframe` but no `candles` settings. If a sweep or walk-forward needs them stored, add an optional column in a new migration that the previous release ignores (rule 9), and wire it through (rule 15).

**Tests first:**
1. An ohlc sweep's trial gives results byte for byte equal to the same single ohlc run (control: before the change the sweep is refused with the `whole_runs_only` message).
2. A walk-forward window on candles equals the single ohlc run over that window.
3. A hold-out spend on candles reads candles and is charged to the hold-out as a per-second spend is.
4. A per-second sweep is unchanged.

**Done when:** all three kinds run on candles, the trial ledger counts ohlc trials as it counts per-second ones, and `docs/plans/next/http-api.md` and `docs/engine/next/analytics-plan.md` say so.

## T2: candle timeframes beyond 1m

**What:** `bar_timeframe` other than `1m` (`BarTimeframe` in `crates/ssp-core/src/spec/series.rs:37`: 3m, 5m, 10m, 15m, 30m …) reads FYERS's matching folder. Each bar is walked as its four frames, SIM-24's method applied to the bar. Spreading them evenly (for a 5m bar: s+75, 150, 225 and 300) is the builder's choice; record it in the commit body and the simulator doc.

**The data's shape (read this before building):** FYERS's files follow a timeframe ladder (`docs/market_data/reference/fyers-historical-data.md`, "The timeframe ladder"). A coarser timeframe is kept only for the time before the finer one's first candle. So `5MIN/` holds a day only where `1MIN/` does not, and the recent years exist only as `1MIN/`.

**Open question, sent to tally as Q-116:** may a 5m run build its bars from 1-minute candles on days that hold only `1MIN/` (labelled as derived, as BAR-3 labels bars derived from seconds)? Until the operator answers, the meanwhile applies: a day without the asked timeframe's file is left out of the run and named in its days-left-out list, never resampled (rule 7).

**Where:** `run_ohlc.rs:98`, the candle reader and catalogue in `ssp-core`, and `backtest/candle_run.rs` (frames per bar). SPEC-24 (E2 T2, landing in round 2) makes a duration count the run's own samples. Check that `89m` counts 5m-bar frames correctly in a 5m run (each frame is 75 s, so 89m is not a whole number of frames and must be refused, naming the length). If E2 T2 is not yet on `main` when you start, build on `main` and note the interplay in your report.

**Tests first:**
1. A 5m ohlc run over a fixture day that holds `5MIN/` reads it, and its fills fall on that bar's frames (control: before the change, refused at `run_ohlc.rs:98`). Add a `5MIN/` fixture day through `tests/fixtures/candles/generate.py`.
2. A day with only `1MIN/` in a 5m run is left out and named.
3. 1m runs are unchanged.

## T3: stock strategies on candles

**What:** a stock strategy (equity, stock futures or stock options) runs on FYERS's stock candles.

**Where:** `run_ohlc.rs:104`. Stock candle files: a stock's `CHAIN/` files (BAR-7: its options, with its own cash candle as the spot), `EQUITY/` and `FUTURES/` under `1MIN/` (candles-plan, "D73 reads three folders"). The 14 BSE-listed stock F&O underlyings have no option chain on candles (SRC-12): a stock-option strategy on one of them is refused, naming SRC-12. Their futures still run.

**The floor:** SIM-23's 5-paise floor is for index options only. There is no minimum price for stock contracts in the records, so don't invent one (rule 7). Q-119 asks the operator. Meanwhile a stock contract's candle sale fills at the price less the slippage, as before E2 T9.

**Tests first:**
1. A stock strategy's ohlc run on a fixture stock day is accepted and fills on the stock's candles (control: refused before).
2. A stock-option strategy on a BSE-listed underlying is refused, naming SRC-12.

## T4: BTST and positional holds on candles

**What:** a position held overnight carries across candle days, with expiry settlement as SIM-6 (exercise STT on the intrinsic value) and SIM-7 (a settlement proxy between paise rounds to the nearest paisa, ties away from zero, flagged approximate).

**Where:** `run_ohlc.rs:109`. Model it on the per-second hold code in `crates/ssp-core/src/backtest/` (search `StrategyType::Btst` and `Positional`) and its tests.

**Tests first:**
1. A BTST ohlc run exits on the next candle day as its per-second run does on the same fixture days (control: refused before).
2. A positional run held to expiry settles with SIM-6's STT and SIM-7's rounding, worked by hand in the test.
3. Intraday ohlc runs are unchanged.

## T5: the hybrid mode

**What:** a range that spans both sources runs per second where tickvault's archive has the day and on candles before it. Each day names its source in the results.

**Where:** `run_setup.rs:288` (the refusal) and `run_setup.rs:190` (the catalogue arm for per-second and hybrid). The run needs the `candles` settings for its candle days. The results' per-day source is `data_source` in `run.json` (see `docs/plans/next/data-model.md`).

**Tests first:**
1. A hybrid run over fixture days that span both sources equals the per-second run on the per-second days and the ohlc run on the candle days, day by day (control: refused before).
2. Each day's results name its source.
3. A position open at the boundary between the two sources: if T4 has landed, it carries across. If not, a hybrid run of a non-intraday strategy is refused, naming T4.

## T6: close

**Cloud:**
- `docs/engine/next/simulator.md` §2: ohlc runs of other timeframes, holds and hybrid, as built.
- `docs/manual/strategies.md`: the `data_mode` row.
- `docs/plans/next/http-api.md`.
- `docs/market_data/next/candles-plan.md`: C1's later part.

Every line must describe the code.

**Local:** the build log record, the checks record and the stage E report, through tally; a real-data run of each kind on the test stack.

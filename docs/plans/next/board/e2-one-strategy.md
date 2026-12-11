# E2: one strategy on both data types, and the latest engine live

**Milestone:** E2, group engine, in tally's ledger. **Who:** most of it is local, because it needs the test stack, live or the operator's strategies. The cloud builds T4.

## Built locally, landed in round 2

They landed on `main` in round 2 as `24935a8` (T2), `bef4044` (T9) and `6ca6fb2` (T1).

- **T2, SPEC-24** (`8ad6a2aa`):
  - A length of `sma`, `ema`, `wma`, `rsi`, `macd` or `bollinger` may be a duration, counted in the run's own samples. `ema(straddle("atm"), 89m)` is 5,340 samples per second and 356 frames on candles.
  - A duration that is not a whole number of 15 s frames is refused, naming the length and the frame. Over a bar series a duration length is refused, because bars count bars.
  - In an ohlc run, a window under 15 s of `lowest`, `highest`, `ago`, `last_when`, `at_lowest` or `at_highest` reads the previous frame. The windows of `spike()` and `realised_vol()` still need whole frames.
  - A run compiles its expressions in its own mode (`Expressions::of_run`, from `walk`). The replay keeps per-second compilation (`of()`).
- **T9, SIM-23** (`8cfa25ca`):
  - A candle sale of an index option never fills below 5 paise, and never above the frame's own price.
  - A floored sale writes the event `sale_floored` and a `floored` flag in `candle_fills.json`. The flag is omitted when false, so other files keep their bytes. `fills.parquet` is unchanged.
- **T1, the docs** (`b3dbf703`): SPEC-24 in `docs/manual/expressions.md` and `docs/engine/next/strategy-spec.md`, SIM-23 in `docs/engine/next/simulator.md` §4, and C1's stale lines fixed.

Two questions from that work are on tally's board:
- **Q-118:** should a view's slippage percentage (`adjust::slippage`) also stop at 5 paise? Meanwhile it applies as before.
- **Q-119:** what minimum price applies to futures and stock contracts on candles? Meanwhile there is no floor for them; nothing runs them on candles until E1 T3.

**Until T2 lands,** code that depends on SPEC-24 builds on `main` as it is and says so in the report.

## T10: `vwap()` and `straddle_vwap()` in ohlc runs (cloud)

**SPEC-25** (the operator's answer to Q-120, 2026-12-11): a strategy run on candles accepts `vwap()` and `straddle_vwap()`, worked from the minute bars with the formula ANA-38 gave the replay. That formula is UI-9's one-minute VWAP: the minute's close weighed by its traded volume. For a straddle, it is CE plus PE at the close, weighed by the smaller of their volumes.

**Where:**
- the refusal in `crates/ssp-core/src/expr/check/ohlc.rs` (`OnCandles::Vwap`, line 27) and its use in `expr/check/named.rs`;
- the shared VWAP code that round 2 put in `crates/ssp-core/src/view/vwap.rs` (`Running`, `bar_stamps`): feed it from the candle frames, never write the formula twice;
- the candle run's frames, in `backtest/candle_run.rs`.

**Rules:**
- A minute's VWAP is seen only from that minute's closing frame (s+60). The s+15, s+30 and s+45 frames see the previous minute's value (rule 6).
- Each candle run's basis says its VWAP was worked from minute candles.
- `docs/manual/expressions.md`, "In an OHLC run": the VWAP line now says how it is worked.

**Tests first:**
1. An ohlc run's `straddle_vwap("atm")` on a candle fixture day equals the minute VWAP worked by hand (control: before, refused).
2. Across one minute's four frames, the VWAP changes only at the closing frame.
3. `vwap()` of a future or an option on candles equals its hand-worked minute VWAP.
4. Per-second runs give the same results as before.

## T11: the VWAP gap report (local, after T10)

On the days both the per-second archive and the FYERS candles hold, the local session reports two things:
- the gap between the candle VWAP and the per-second VWAP: median and worst, in rupees and as a percent of the straddle;
- the operator's straddle-jump strategy run both ways over those days, trade by trade.

The report goes in `docs/engine/reports/`. It tells the operator how far to trust a candle result from earlier years.

## T3: the three strategies written once (local)

The operator's held3, lock 50 and trail 50/75 strategies live in the local `.temp/strategies/spike-held3/`. Each is written once in the one form: EMA lengths `89m` to `8m`, `last_when(…, 1s)`, `premium[1]`.

On the test stack:
- each per-second run must equal its `.per-second.json` run, trade for trade, from Sep to Dec 2026;
- each ohlc run must equal its `.candles.json` run, trade for trade, over 2022–2025 and 2026.

This needs T2 on `main` and the test stack redeployed with it (`ssp_test.sh up`).

## T4: the live candle mount (cloud)

**What:** the live stack mounts the FYERS candle files read-only, as the test stack does since D73.

**Where:**
- `release_manager/stacks/strategy_space/paths.json:47`: `candles_root` is `null` today. It becomes `/srv/data/DATA_DOWNLOADER/OHLC`.
- `release_manager/stacks/strategy_space/compose.strategy_space.yml`: bind it read-only at `/data/candles` in the `ssp-app` service only, with `SSP_CANDLES_DIR=/data/candles`. Remove the line-20 note that says candles have no reader before C1.
- `release_manager/stacks/strategy_space/.env.example:47-49` and `APP_GUIDE.md:35`: describe the mount.
- The live gate: model it on `release_manager/stacks/strategy_space_test/gate.jq:16` and `:80` (`candles_target`, the `SSP_CANDLES_DIR` check). The deploy refuses a missing, unreadable or writable candle root. A rollback never checks it, so an older release still rolls back.
- `release_manager/lib/ops_operate.sh:144`: the "not configured" message becomes a check.
- `release_manager/README.md:89` and `docs/manual/containers-and-deployment.md`: say live mounts candles.
- DEP-17 holds: no live cap, job limit or setting changes with this task.

**Tests first,** in `tests/release/`. Model them on `tests/release/candle_mount.sh`, which checks the test stack's mount and its refusals.
1. The live config binds the candle root read-only at `/data/candles` in the app alone, with `SSP_CANDLES_DIR` naming it (control: before, there is no mount).
2. The live gate refuses a writable mount, a missing root, a mount in the worker, and an `SSP_CANDLES_DIR` that is not the mount, each seen refused.
3. The live caps and settings are unchanged (compare with `tests/release/test_stack_profile.sh`'s approach).

## T5: the 2022 rows on live (local)

ENG-11 applies here. In the deploy window, after the pre-deploy dump, live gets the test stack's 2022+ admin rows as unverified rows that name their source:
- NIFTY's lots as NSE set them by expiry (50, 25 from the 2024-05-02 expiry, 75, then 65);
- NSE F&O sessions, 09:15–15:30 from 2022;
- RBI's repo rates;
- today's charges and brokerage applied back to 2022.

No row live already holds is changed.

## T6: full local CI, the records commit and the push (local)

Rust, Python, Vitest and every journey run on the release commit, niced, one run at a time. Then tally's records commit and the push.

## T7: the live deploy (local)

The one live deploy goes out after every task on the board has landed (the operator, 2026-12-11), so it carries E1, E3, E4 and E5 too.

1. Deploy `main` to live: migrations 0012 to 0014 and the candle mount, with the slow uplink's timeout of 7,200 s.
2. Check health, then walk the live site in the browser (DEP-9).
3. Run one short per-second run and one ohlc run in the admin's account.

## T8: save the strategies and close (local)

1. Save the three one-form strategies in the operator's account, one version each, valid on live.
2. Write the build log record, the checks record and the evidence through tally.

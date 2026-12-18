# E23: straddle and IV candles on candle days

The operator's decision of 2026-12-18: BAR-9 (`docs/records/decisions.json`). Track `candleohlc` builds task 1.

## Why

On a candle day the replay's spot, VIX and option legs answered FYERS' own open, high, low and close, but the ATM straddle, a fixed-strike straddle and the three IV lines answered the close alone. The chart drew each minute with open, high and low at its close, so those lines showed as dots.

## Task 1 (`candleohlc`): straddle and IV candles on candle days

**As built:**
- **The points:** `ssp-core::candles::replay_day::path` gives `CandleReplayDay::path_columns(order)`, the day's minutes walked at four points each through `path_day::walked_minutes`, the walk an `ohlc` run uses (`walked_columns` now feeds the same function). A test checks that the replay's walk equals the run's, frame for frame, on the PATH week.
- **The bars:** `ssp-app::replay::candle_bars` works the lines on that walk (`PathOrder::LowFirst`):
  - each straddle point is `straddle_by` at that point, the ATM from that point's spot;
  - each IV point is Black-76 at that point (`iv_of`, moved here from `candle_lines`).
- **The answers:** `candle_series` (both straddles) and `candle_lines::candle_iv_view` (the IV lines) answer `open`, `high` and `low` beside `value`. `value`, `unknown` and `strike` are the closes', and tests show them unchanged byte for byte from the frame-by-frame answers.
- **Per-second days** are unchanged. The dashboard already drew `open`, `high` and `low` when present; a Vitest test pins a straddle candle.
- **Decided:** a bar needs its open and close points; with either unknown, `open`, `high` and `low` are null while `value` keeps the close, `unknown` names the close's cause only, and the high and low come from the points that are known.

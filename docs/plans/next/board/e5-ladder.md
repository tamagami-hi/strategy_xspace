# E5: the Fibonacci ladder on every chart

**Milestone:** E5, group plans, in tally's ledger. **Who:** cloud for T1 and T2's docs; local for T2's records.

**Changed by [the answers of 2026-12-13](../../../engine/reports/2026-12-13/answers.md):** T1 landed in round 3. The ladder's factor (UI-18) and colours (UI-20) are E3 T10's, the README's row 34.

**The decision, UI-15** (the operator, 2026-12-11): "for the fibo ladder indicator, i would like to apply it on every chart, i.e. an option to use it on every chart, they should give the results according the timeframe the chart is set to display." Recorded as: the Fibonacci ladder is an indicator every chart offers, off until turned on, and worked on the chart's own timeframe, so its EMAs count that chart's bars.

## What the ladder is today (D48)

The ladder is an exit line in the operator's strategies, written in the expression language:

`1.02 * first_known(ema(straddle("atm"), 5340), ema(…, 3300), ema(…, 2040), ema(…, 1260), ema(…, 780), ema(…, 480))`

- The lengths are per-second samples: 89, 55, 34, 21, 13 and 8 minutes.
- `first_known` takes the longest EMA that is known yet, so the line steps to each longer EMA as it becomes known.
- See `docs/completed/chart-levels/chart-levels.md` (around line 155) and `docs/engine/next/strategy-spec.md` (`first_known`).
- The replay draws a strategy's ladder as one trailing line, named "Fibonacci rungs" (`ui/src/replay/charts/strategyLines.ts`, `Ladder` and `rungsTitle`). That line is the strategy's own, and only on charts of a replay with that strategy attached.

## T1: the ladder on every chart

**What:** every price chart offers **Fibonacci ladder** in its indicator menu, off until turned on. That covers the replay's charts, the simulator's charts (E3 T5, if it has landed; otherwise the simulator takes it when its Charts tab is built) and any price chart in the results. Turned on, it draws:
- the six EMAs of 8, 13, 21, 34, 55 and 89 bars, worked on the bars the chart shows. A 1m chart counts minutes, a 5m chart five-minute bars, and a candle-day chart its minute bars.
- the ladder line: at each bar, the longest of those EMAs that is known (`first_known`'s rule). It is unknown until the 8-bar EMA is known, and no value is invented before then (rule 5).

**Open question, sent to tally as Q-117:** should the indicator's ladder line carry the operator's exit offset (×1.02 in the saved put exit), or a factor the user sets? Until the operator answers, the meanwhile applies: the line is drawn at ×1.00, with the EMAs as they are, and the menu says so.

**Where:**
- The indicator menu is `ui/src/replay/charts/IndicatorPicker.tsx`, used by `ChartPane.tsx`.
- `LineChoices.tsx` and `StrategyLayers.tsx` hold the strategy lines (D51: a strategy's lines are indicators, off until turned on).
- Find how the existing chart EMAs and VWAP are worked on the chart's bars, and how a chart's timeframe switch redraws them (`grep -rn "timeframe" ui/src/replay/charts`). Work the ladder the same way, on the chart's bars and never on raw seconds, so a timeframe switch redraws it.
- An EMA's start: use the same seeding as the chart's existing EMA indicator, so the two agree on the same bars.
- The colours come from the one checked chart palette (D9), in both themes.

**Tests first (Vitest, `ui/tests/`):**
1. Switching a chart from 1m to 5m redraws the ladder from 5m bars: the 8-bar EMA at a bar equals the value worked by hand from the 5m closes.
2. The ladder line equals the longest known EMA at each bar, stepping up as each longer EMA becomes known.
3. The ladder is off until turned on, and its menu entry is in every price chart's indicator menu.
4. A strategy's own "Fibonacci rungs" line is unchanged.

## T2: close

**Cloud:** the docs:
- `docs/plans/next/dashboard.md`: the indicator menu;
- the user manual's chart section (find it under `docs/manual/`).

**Local:** the build log record through tally.

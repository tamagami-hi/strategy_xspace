# The algo's levels on the replay chart: a plan

**Status: planned 2026-11-30 (D43 task 1, `67ae3d5`); built 2026-11-30 on the `chartlevels` track, tasks 2 to 11, `f18255e` to `91e1425` and task 9's close (§11). Corrected to the code as built (rule 20): the keys and the stream as §6 and §7 now give them, a `first_known` ladder's rungs (§4, task 11), the first draw's least price span (§9, task 10), spent edges muted, determinism held on a day's outcome (§10), and Q-80 answered as UI-13 (§8, §12).** It is written for D42's `condition_sides` entry (`aae4d58`) and `straddle_vwap(ref)` (`510b61c`), both on `main` before task 2 started, since both this plan and D42 change `ssp-core::expr` and the entries of `ssp-core::spec`. It was read against `main` at `016374c`. Where it and the code differ, the code wins and this plan is corrected (rule 20). The operator asked on 2026-11-30:

> about the tailing, i would like to see them in the chart like after when the trade enters, with proper lines and which one is to be taken as trailing. basically i would like to see in the chart everything that is happening in the backend, with long/short position drawing tool (but i would like it to be automatically drawn and adjusted on the chart according to how our algo takes decisions and targets the profits) Risk/Reward (R:R) tool as well.

The exits they mean are the trailing lines of [the 2026-11-30 tests](../../engine/reports/2026-11-30/one-book-and-exits.md), `straddle("atm") crosses_above 1.02 * ema(straddle("atm"), param("n"))` (the 55-minute line, n = 3,300 s, did best), and the leg and overall stops, targets, trails and locks of [strategies.md](../../manual/strategies.md). It rests on [dashboard](../../plans/next/dashboard.md) §2 rule 1 and §9 (nothing renders per frame; ENG-5's three updates a second; UI-1, UI-3, UI-6, UI-10, UI-11), [the simulator](../../engine/next/simulator.md) §7 (a replay is a one-day run through `DayRun`, the run's own day loop) and [strategy-spec](../../engine/next/strategy-spec.md) §1 and §5 to §8.

**The shape, in five lines.**
- The engine already holds every level it judges. The replay's day loop copies them out after each second it steps, reading only what the step kept, so a replay's levels are its one-day run's, and recording changes no fill.
- Each comparison or crossing in an entry or exit expression is read as two series, its operands, from the evaluator's own slots, and drawn on the chart whose units they share.
- The replay sends what changed since its last send as one new stream event, `levels`, before each `state`, and the whole record so far as the first event of every stream connection. Nothing in it is later than the replay's second.
- The chart draws a long or short box from each entry fill, its stop and target zones stepping when the engine moves them and closing at the exit with its reason, and reads its R:R. The lines an exit compares are labelled, the one in force named, and the second it fired marked.
- Nothing is stored. A run writes no new file (rule 9); the operator kept it so on 2026-11-30 (UI-13, Q-80's answer, §12).

## 1. What exists, and what is missing

**What the replay sends now** ([http-api](../../plans/next/http-api.md) §7): each `state` carries the open positions (average price, LTP, P&L), the closed trades and the P&L lines, and every `fill`, `event` and `gap` goes out ahead of it. The charts draw UI-6's fill marks and an open position's average price as a dashed price line (`paneChart.setAverages`).

**What never leaves `ssp-core`:**
- **A leg's stop** is `Guard.stop` (`spec/guard.rs`), an `i128` in parts per billion of a paisa, set from the entry fill and tightened by trailing, the lock and breakeven. Its first value is kept as `Guard.initial`.
- **A leg's target** is never held: `Guard::judge` works it out from the entry fill each second (`levels::scaled_level`), and nothing moves it.
- **The overall stop and target** are worked out each second by `OverallGuard` (`spec/overall.rs`) from its `base`, its best MTM `best` and the hybrid stop's `hard` and `lowest`.
- **A range stop** is `LegDay.range_stop` (`spec/breakout.rs`, a `RangeLevel` on the breakout's source).
- **An armed re-entry** is `LegDay.armed`, its level the leg's `first_fill`; a momentum's noted price is `LegDay.noted`.
- **A condition's operands** sit in `Evaluator.values` (`expr/evaluator.rs`) for one second and are overwritten at the next.

The `event` messages name some moves (`trail_to_breakeven`, `square_off`, `exit_condition`, `overall_trail`, `hybrid_stop`, `daily_limit`), but never a level's value. So the chart cannot draw a stop, a target or a trailing line today.

## 2. What is drawn, rule by rule

The charts named below:
- **the leg's chart:** any replay chart whose source is the leg's contract (its CE or PE at its strike, a future, a stock), as the panel's "show its chart" opens it;
- **Strategy MTM:** a new chart source, the strategy's MTM in rupees as the overall rules judge it (§3);
- **the anchor's chart** and **the condition's chart:** §4.

Every level is in the unit of the chart it is drawn on, and every price is drawn in rupees from paise.

**A leg's risk** (strategy-spec §5), on the leg's chart, in the leg's premium in rupees a unit:

| Rule | What is drawn |
| --- | --- |
| `stop_loss` `pct`, `points`, `premium` | the box's stop edge from the entry fill: entry × (1 ± pct), entry ± points, or the level itself; above the entry for a sold leg, below for a bought one |
| `stop_loss` `expr_at_entry` | the stop edge at the distance fixed at the entry decision (the leg's resolved `points`). The expression itself is not a line: its value is a distance (an ATR), not a price. The readout names it and the value it fixed |
| `target`, of each type | the box's target edge. The engine never moves a target, so it never steps |
| `trailing` | the stop edge stepping by Y at each whole X of the leg's best move, at the second the engine moved it; the readout counts the steps |
| `timed_trailing` | no level of its own. Until its wait has passed the stop holds, the readout says when trailing starts, and a tick marks that second once the replay reaches it |
| `lock_and_trail` | the stop edge appearing at the lock (a lock needs no stop), then stepping by `trail_by` |
| `check_on` `ltp` | nothing more: the chart draws the price the levels are judged on |
| `check_on` `touch` | a thin line of the price judged (the ask for a sold leg, the bid for a bought one) at each second the engine judged it, so a stop that fires on the ask before the LTP reaches it can be seen |
| `check_on` `candle_close` | the judged bar close as a stepped line, at each bar's end |
| `leg_settings.trail_to_breakeven` | on each other leg's chart, its stop edge stepping to its entry fill at that second, marked as breakeven |
| `leg_settings.square_off` `complete` | no level: every box closes at its exit with the reason |
| `reentry` `re_cost`, `re_cost_reverse` | the leg's first fill of the day as a dashed level, from the exit that armed it until it re-enters, gives up or reaches `no_reentry_after` |
| `reentry` `re_momentum`, `re_momentum_reverse` | the price noted at the first flat second and the momentum's trigger, as momentum is drawn |
| `reentry` `re_asap`, `re_asap_reverse` | not drawn: they wait for nothing |
| `momentum` | the noted price and its trigger (noted ± points, noted × (1 ± pct)), from the range's start to the entry or the range's end |
| a lazy leg | its own box once it fills, and its momentum as a leg's |

**The overall risk** (strategy-spec §6), on Strategy MTM, in rupees of MTM:

| Rule | What is drawn |
| --- | --- |
| `stop_loss` `mtm` | the book's box's stop edge at the cycle's base plus the value |
| `stop_loss` `premium_pct` | the stop edge at the base less the percentage of the combined premium at the first fills, from the second those fills are in |
| `target` `mtm`, `premium_pct` | the target edge, the same way |
| `trailing`, `lock_and_trail` | the stop edge stepping or appearing, as on a leg, on the MTM |
| `daily_limits` | two lines at −`max_loss` and +`max_profit` from the day's first entry fill, outside the box: they read the day's whole MTM, not the cycle's |
| `hybrid_stop_loss` | each of its stops in force (`protect_profit`'s base and, once latched, hard; `cut_loss`'s hard stop and, while the rise is past the activation, its scaled stop; the trail above the lowest premium), mapped from the combined premium to the MTM exactly (§6) |
| `check_on` | nothing more: the MTM line is the one the overall rules judge |
| `overall_reentry` | the legs' re-entry levels on their charts, as a leg re-entry's |

**The entries** (strategy-spec §3, §7, §8):

| Entry | What is drawn |
| --- | --- |
| `at_time` | not drawn: nothing is compared; the entry is its fill marks |
| `condition` | each comparison and crossing in its expression as two lines (§4), the rising edge that entered marked, and an edge spent while a leg was open marked in the theme's muted colour |
| `condition_sides` (D42) | each side as a condition of its own ("Entry, side 2"); the side that entered marked with the legs it opened; an edge spent marked muted with why (a leg open, `max_entries` reached, outside the range, or a leg outside the side armed, Q-77's meanwhile) |
| `overall_momentum` | on its condition's chart ("Entry: overall momentum"), in rupees a unit, the legs' combined premium sold less bought as the engine judged it from the range's start, and its trigger, the noted premium ± `value_paise` |
| `range_breakout` | on the source's chart (the spot, the future, or the leg's contract): the range forming (its high and low over the captured seconds from `range_start` to the replay's second) until `range_end`, then its high, its low and the buffered triggers from the first second at or after `range_end`; the breakout's second marked. A `btst` or `positional` range is known at the day's start and drawn from it |
| `stop_loss_at_range: opposite_end` | on the source's chart, each opened leg's stop at the range's other end, from its entry to its exit; its box on the leg's chart says its stop is on the source |

**The exits:**

| Exit | What is drawn |
| --- | --- |
| `exit_conditions` | each comparison and crossing in each expression as two lines (§4), the exit's line labelled and the one in force named; the second it fired marked |
| `exit_time`, the session's end, a holding strategy's exit day | not drawn: they are times, and nothing is drawn past the replay's second; the readout says them |
| expiry settlement | not drawn: a fill and an event, as now |

**Filters, timing and settings, not drawn:**
- **The filters** (`dte`, `weekdays`, `vix`, `regimes`, `excluded_dates`): an intraday strategy's act after the run, and a replay trades the day as its run does before them (D30), so a VIX line would suggest a decision the replay does not make. The day's end names them already. A held strategy's filters are read once, at the day's start or its first entry decision, not watched through the day.
- **The entry's range, `no_reentry_after`, the session:** times, said in the readout, never drawn ahead of the second.
- **The slippage percentage** moves no decision (SIM-3), and **the ruin level** is measured after a run.

## 3. The position box

**What a box is.** As a charting tool's long or short position: from the entry fill, a line at the entry price, a stop zone between it and the stop, and a target zone between it and the target, the zones tinted in the chart pair of UI-3 (loss for the stop, gain for the target). It is drawn from the entry fill's second to the replay's second while open, and to the exit fill's second once closed.

**Where boxes are drawn:**
- **A leg's box** is drawn on the leg's chart, once for each position the leg opens: a re-entry opens a new box, as it opens a new position (simulator §9). Every position gets one; a leg with no leg-level rule has a box with no zones, its entry line from the fill to the exit and its exit's reason. On that chart it takes the place of the position's dashed average price line.
- **The book's box** is drawn on Strategy MTM: one for each cycle of the strategy, from the cycle's first entry fill to its last exit fill, an overall re-entry starting a new one.

**Strategy MTM.** The chart draws the MTM the overall rules judge at each second the engine stepped: the day's realised and unrealised gross P&L of every leg on the overall `check_on` prices, since the entry for a holding strategy (strategies.md, "Overall risk"). A strategy with no `overall_risk` draws its MTM on the LTPs, as `mtm` in an expression reads it. It is gross, before charges, and its title says so, beside the panel's "Net so far". An unknown MTM is a gap (rule 5). The MTM rises with profit for every book, sold or bought, so the book's box is always a long box: its base at the cycle's MTM base (0 on the first cycle, the realised P&L at an overall re-entry, `OverallGuard.base`), its stop below, its target above. Every overall level is exact in rupees here, whatever the legs' quantities, which a premium chart cannot give: one premium level exists only when every leg has one quantity.

**A sold leg** is a short box: its stop zone above the entry and its target zone below, as the short position tool draws it, since a sold option's premium falling is its profit. A bought leg is a long box.

**How it moves.** Each level is drawn as the engine holds it, stepping at the second the engine changed it: a trailing step, a lock, a breakeven move, an `expr_at_entry` distance fixed at the entry decision. A stop moved at step 3 of second *s* is drawn from *s*, and the engine judges it from *s* + 1 (strategy-spec §5); the readout says so. A level that has not been set yet is not drawn: a `premium_pct` stop before the first fills, a lock before its trigger.

**How it closes.** At the exit fill's second, with the fill's reason (`stop_loss`, `trail`, `target`, `signal`, `overall_sl`, `time_exit`, `expiry`), its decision second marked by a tick on the level that fired. A closed box keeps its last levels, drawn fainter; its exit is also UI-6's fill mark.

**The R:R readout.** Reward over risk from the entry, as a position tool reads it:
- **A sold leg:** risk = stop − entry, reward = entry − target. **A bought leg:** the reverse. **The book:** risk = base − stop, reward = target − base, in rupees of MTM.
- **At entry:** with the levels as they were set at the entry fill (for the book, at the cycle's first fills). **Now:** with the levels in force at the replay's second. So a trail that tightens the stop raises it.
- **Readings without a ratio:** once the stop has passed the entry (a lock, breakeven) the readout says "no risk left: the stop keeps ₹X a unit"; with no target "no target"; with no stop "no stop". No reward or risk is invented to fill one in (rule 7).
- **Where it reads:** an open box carries "R:R 0.80" at its right edge, and its stop and target are labelled on the price axis. Pointing at a box shows the rest: the leg, side, quantity and instrument, entry, stop and target in rupees a unit and in rupees for the quantity, how the stop came to be where it is ("trailed 1 step from ₹131.40"), the R:R at entry and now, and how far the latest close at the replay's second is from the target and from the stop. The panel's open positions say the stop, the target and the R:R now in words, so a keyboard or a screen reader has them, as the fills table has the fills (UI-6).

**Several legs.** Take the put credit the operator tests: sell the ATM PE and buy the OTM4 PE, one lot each, an overall stop at 50% of the premium taken in, and the 55-minute trailing exit.
- Its two legs have no leg stop. Each leg's chart draws a box with no zones, labelled as exiting with the book.
- The book's box sits on Strategy MTM: its base 0 at the first fills, its stop at −50% of the combined premium at those fills (|sold − bought| × quantity), and "no target".
- The trailing line sits on the ATM straddle (§4). When it fires, both legs' boxes and the book's close at the exit fills with `signal`.

## 4. The condition lines

**A comparison as two series.** The checker compiles each `Compare` and `Crosses` op with its two operands' slots (`expr/check/mod.rs`, `comparison` and `crosses`). A new `Program::comparisons()` lists them, each with:
- its kind (`<`, `<=`, `>`, `>=`, `==`, `!=`, crosses above or below);
- its two operands, each with its slot, its text, its clock (the second, a bar feed, a constant) and its anchor;
- the logic above it, so its part in the whole can be judged.

The text is cut from the expression by the parser's offsets, which gain an end beside their start (`Expr.offset`, `ast.rs`), so it reads as the user wrote it. `Evaluator::value(slot)` reads a slot after a step. Nothing in what is compiled or evaluated changes.

**Anchors.** An operand's anchor is the replay chart whose units its value has, worked out at compile.

| Read | Its chart |
| --- | --- |
| `spot` | the spot (a stock's last price on a stock's day) |
| `vix` | India VIX, the number the chart draws (15.25: it divides the series' VIX × 100) |
| `vix("BANKNIFTY")` | none: the replay draws one VIX |
| `straddle("atm")` | the ATM straddle (SPEC-9: it is that line) |
| `straddle("strike:25000")` | the straddle at 25,000 |
| `straddle("atm+N")`, `straddle("min")` | none: no chart follows them |
| `straddle_vwap("atm")`, `straddle_vwap("strike:X")` (D42) | the ATM straddle, the straddle at X: it is that chart's VWAP line (SPEC-8, UI-9) |
| `option("strike:X", side)` with `.ltp`, `.bid`, `.ask`, `.mid` | that CE or PE |
| `option("strike:X", side).iv` | that CE's or PE's IV, × 100 to the chart's percent |
| `option("atm…", side)` | none: no chart follows the ATM CE or PE alone |
| `atm_iv` | the ATM IV, × 100 |
| `future(slot)` | the future of that slot's expiry on the day (D19) |
| `leg("id").premium` | the leg's chart, while the leg is open |
| `mtm` | Strategy MTM |
| `combined_premium`, `leg("id").pnl` and every other read | none |

**What keeps an anchor:**
- **Keeps it:** a constant or `param()` times or divided into an anchored operand (`1.02 * ema(…)`); a sum or difference of two operands of one anchor, or of one and a constant; and an indicator whose value is in its input's units: `sma`, `ema`, `wma`, `vwap`, `straddle_vwap`, `lowest`, `highest`, `ago`, `x[n]`, `bollinger`'s bands, `donchian`, `supertrend`'s line, `opening_range`, `pivot` and a bar's open, high, low and close.
- **`first_known(…)`** (D48) keeps it when its arguments are all of one anchor or constants, as a sum's are, so the Fibonacci ladder `1.02 * first_known(ema(straddle("atm"), 5340), …, ema(straddle("atm"), 480))` is one trailing line on the ATM straddle chart that steps to each longer line as it becomes known; arguments of two anchors, or one that has none, drop it.
- **Drops it:** every other indicator (`atr` is a distance, not a level; `rsi`, `macd`, `adx`, `stoch`, `realised_vol`, `spike`, `pcr`, `oi_change`, `iv_rank`), and every other combination.
- **A constant** has no anchor and joins either side as a level.

**Where a comparison is drawn:**
- **One anchor:** when both operands share an anchor, or one is anchored and the other a constant, both are drawn on that anchor's chart. An operand that is the anchor's own read (`straddle("atm")` itself) is not drawn again, since the chart draws it; a constant is a level line.
- **Otherwise** (no anchor, or two different ones: `rsi(spot, 14) < 30`, `option("atm", "CE") > option("atm", "PE")`) the comparison is a chart source of its own, **the condition's chart** ("Exit 1: rsi(spot, 14) < 30"), offered in the source picker under the strategy's group beside Strategy MTM. It draws both operands as lines on one scale at the second, its timeframe buttons off with that reason.
- **Not drawn as lines:** a comparison of times, durations, text or booleans (`time > 10:00:00`, `weekday == "tue"`). It is listed in its condition's readout with its truth at the second.
- **On bar charts:** on a chart of minute candles each line reads, at each candle, its value at the candle's last second at or before the replay's second, as the VWAP stamps do (dashboard §9).

**Roles and labels.** In an exit condition, an operand drawn on the anchor's chart beside the anchor's own series is **the trailing line** when it is an indicator over that series (scaled or offset), and a **level** when it is a constant; in an entry it is the **entry line**. Its legend row and price-axis label read its role and its text ("trailing line 1.02 * ema(straddle(\"atm\"), 3300) 216.20"). Two drawn lines are each labelled by their text. The legend's rows for the strategy are known from the document at the open and keep their slots all day, so the legend keeps one height (D33).

**Which line is in force.** A part of an expression is **live** at a second when it alone could make the whole true then: every `and` above it has its other side true, and every `or` above it has its other side not true (unknown counting as not true). The condition itself must count too: an exit while a leg is open, an entry while its legs are flat inside its range with entries left. A live part's lines are drawn in their colour and the others in the theme's muted colour. The legend says "in force" or what it waits for.

Take the tier exit of the 2026-11-30 tests, the 55-minute line or the 13-minute line once `mtm >= param("lock")`: until the MTM reaches the lock only the 55-minute line is live; from then both are, and the nearer one fires first. That answers "which one is to be taken as trailing".

**The moment it fired.** At the decision second the engine fired the condition (the exit's `exit_condition` event, the entry's rising edge, a side's entry) a circle is drawn on the live line, in the accent colour, with no words, as UI-6's marks have none. Pointing at it lists what fired ("Exit 1 fired at 13:59:59: straddle("atm") crossed above its trailing line, 228.06 against 216.20"). The fills follow at their own second, as UI-6's arrows.

**The 55-minute line, drawn.** `straddle("atm") crosses_above 1.02 * ema(straddle("atm"), 3300)` is one crossing.
- Its left operand is the ATM straddle's own series, which that chart already draws. Its right is anchored to it, since `ema` and `1.02 ×` keep the anchor, and is on the second clock.
- So the ATM straddle chart gets one line, the trailing line, in rupees, muted while no leg is open, and the circle where it fired.
- The line is a gap until the EMA is known: the 89-minute line of the same tests is unknown until 10:44 (the report's §2, point 4), and the chart shows it so.

**A `first_known` ladder** (task 11, the operator's ask of 2026-11-30). When a drawn operand is `first_known(…)` over arguments, scaled by a constant or not, each argument is a **rung**: `Program::comparisons()` lists it with its slot, its text and a label of its length (`ema(S, 3300)` on seconds is "55 min", one with no length its text), and keeps the operand's factor (`1.02`, or ½ for `/ 2`); an offset or any other combination lists none. The record keeps each rung as a line of its own, `exit:<n>:<part>:right:rung:<i>` (role `rung`, clock `changes`), the factor applied so the trailing line sits on its rung, only at the seconds where it moved by its unit's step (a paisa, 0.01, or 0.0001 of a fraction), and steps which rung is chosen, the first known (`…:right:chosen`, its index). The page draws each rung muted, labelled with its length on the axis, from the second it is known, and colours the trailing line by the rung it reads, so its step to a longer rung, and back when one starts again after a gap, shows. A ladder over `combined_premium` has no anchor and goes on the condition's own chart. Over the fixture, `1.02 * first_known(ema(straddle("atm"), 5), ema(straddle("atm"), 3))` reads the 3-second rung from 09:20:01 and steps onto the 5-second one at 09:24:13, when it becomes known.

## 5. No look-ahead (rule 6)

**The chart at second *t* shows only what the engine knew at *t*:**
- **The record.** It is written after the engine's step at each second *s* the strategy stepped, from what that step kept. The replay's day loop steps no second past the replay's (`Stepper::step_to`), so the record holds no second after *t*, and neither does any message built from it. The page also cuts what it draws at the second it shows, as it cuts fills (`stream.ts`, `reached`).
- **A moved level** is drawn from the second the engine moved it. A condition's operands are drawn at the samples the engine read: a bar-clock operand at its bar's end, when the bar became visible (strategy-spec §8), never inside the forming bar.
- **A crossing** is marked at the decision second, and its fills at their later second.
- **What waits on a later moment** is not drawn until it comes: a `premium_pct` level until its first fills, a breakout's triggers until `range_end`, a timed trailing's start until it is reached. Times still to come (an exit time, an entry range's end) are said in words. The day frame's empty slots (UI-11) hold nothing but whitespace.

**Scrubbing back.** A seek back already re-runs the day from its start to the target at full speed (simulator §7). The record is rebuilt by that re-run, so it ends at the target, and the next `levels` event says so (§7), so the page cuts its copy there too. Since the re-run is deterministic, the record after a seek back to *s* equals the record of a fresh replay stepped to *s*, and a test holds it (§10). A seek forward steps through every second between, recording each.

**One engine, so a replay equals its run.** The record reads the `DayRun` a run uses, and reads only: it calls nothing that advances a guard, a bar watch or a cursor. Where a value is judged but not kept today (a leg's judged price under `touch` or `candle_close`, the overall MTM and the open legs' premium judged), the step keeps the value it judged in its guard, and the record reads that. So the levels are the run's, and a test holds a day's outcome (its fills, events and figures, `DayOutcome`) equal with the record on and off, for a trailed leg, momentum, an overall trailed stop and a condition's day.

## 6. What the engine records

**`ssp-core::spec::in_force`** (new) reads, after a step, everything §2 draws, from `Strategy`:
- **Each open leg:** its contract, side, entry fill, stop (`Guard.stop`, and `Guard.initial` for "at entry"), target (`levels::scaled_level` over the resolved leg), range stop, armed re-entry level, noted momentum and trigger, and its judged price when `check_on` is not `ltp`.
- As built, `spec::in_force` holds the legs' and the book's levels and `spec::in_force_lines` the comparisons, the breakout and the marks; `backtest::level_defs` names the keys from the document at the open, `level_parts` adds a condition's, and `level_reads` reads each after a step.
- **The book:** its base, the MTM judged, and its stop, target, daily limits and hybrid stops in rupees of MTM.
- **The breakout:** the range forming or drawn, and its triggers.
- **Each comparison:** its operands' values, its truth, whether it is live, and whether its condition counts.

**`ssp-core::backtest::level_book`** (new) holds the day's record, filled by `DayRun` when it is opened with recording on (`DayRun::record_levels`, off for every run and sweep) and taken like `take_new` (`DayRun::take_levels`). It holds:
- **steps**, on change only: a key, the second and the value. A level is kept as the engine holds it, in parts per billion of a paisa, and written as paise to 4 decimal places.
- **lines** at their own clock's samples: every second the strategy stepped for a second-clock operand, a bar's end for a bar-clock one, once for a constant; unknown as `null`.
- **marks:** the second, what fired (an entry, an entry's side and the legs it opened, an exit by its index, a breakout's side) and a spent edge with why.
- **definitions**, from the document and its programs at the open: each key's role, unit, chart, label and, for a comparison, its condition, part and text.

**The keys:**
- for leg *n* (its index over `legs` then `lazy_legs`, as fills name it): `leg:<n>:stop`, `leg:<n>:target`, `leg:<n>:judged`, `leg:<n>:range_stop`, `leg:<n>:reentry`, `leg:<n>:noted` (momentum's noted price) and `leg:<n>:momentum` (its trigger);
- for the book: `book:mtm` (the line), `book:base`, `book:stop`, `book:target`, `book:max_loss`, `book:max_profit` and `book:hybrid:<stop>`, the stop `base` (`protect_profit`'s base, or `cut_loss`'s scaled stop while past its activation), `hard` and `trail`;
- for a breakout: `range:high`, `range:low`, `range:high_trigger` and `range:low_trigger`;
- for a comparison: `entry:<side>:<part>:left`, `…:right`, `…:holds` and `…:live`, likewise `exit:<n>:<part>:…`, a ladder's `…:right:rung:<i>` and `…:right:chosen` (§4), and `entry:momentum:combined` and `…:trigger`.

**The hybrid stop on the MTM.** With P the open legs' premium sold less bought times quantity at the judged prices, P₀ the same at their entry fills and R the realised gross P&L the MTM reads, the MTM is R + P₀ − P for any quantities. A hybrid stop compares |P| with a level L, so on the MTM it is the level R + P₀ − s·L, with s the sign of P₀, exact in paise. `cut_loss`'s scaled stop is linear in the premium, so it too is one level while the rise is past the activation, solved exactly from its formula; task 3 works it by hand.

**Memory:** the record of a full day of 23,100 seconds with k second-clock lines is about 23,100 × (4 + 8k) bytes, some 0.65 MB for k = 3, so six sessions are about 4 MB beside the 160 MiB day budget each holds. Measured (task 5, [the report](../../engine/reports/2026-11-30/d43-levels.md)): one replay of NIFTY 2026-11-05 with two lines, after a seek to the day's end, held 183.4 MB of resident memory with the record and 177.0 MB without it, a debug build.

## 7. The stream

**A new event, `levels`,** sent with each publish that has news, ahead of the `state`, like `fill` and `event`, so coalescing loses nothing: the page appends every `levels` event and keeps only the latest `state`.

| Event | When | `data` |
| --- | --- | --- |
| `levels` | before a `state` when the record has grown since the last send; after a seek back; and first on every stream connection, after the opening `state` | `{"from_start": bool, "rewound_to_ts"?: ms, "defs"?: [{"key","role","unit","chart","label","condition","part","clock"}], "from_ts", "after": [seconds…], "lines": {"<key>": [value…]}, "changes": {"<key>": [[index, value]…]}, "steps": [{"ts","key","value"}], "marks": [{"ts","kind","index"?,"side"?,"legs"?,"spent"?}]}` |

- **The lines' shape** is the series route's: `from_ts` is the first second's, `after` holds each later second as the seconds since the previous one, shared by every line, each line an array of one value per second, `null` where it has none. A ladder's rungs (clock `changes`) come under `changes` instead, only where they moved, each `[index into the event's seconds, value]`, whole paise as integers.
- **The fills** carry `decision_ts`, the second the engine decided them, so a box's exit tick is drawn at its decision second.
- **The first event of a connection** has `from_start: true`, the definitions and the whole record to the replay's second. A page that opens a replay, comes back to one (D21) or reconnects after the stream dropped (the browser does it by itself) has everything at once, with no new request: from sign-in to Play the session still sends at most 32 requests (`readsOnce.spec.ts`). The relay (`http/replays.rs`) subscribes before it reads the record, so an event the record already holds is dropped by the page, which appends only what follows its last second and adds a step or mark once.
- **After a seek back** the event has `rewound_to_ts`, the target, and the page cuts its copy there before appending.
- **Only on change:** steps and marks come when they happen, a line at its clock's samples. At 60x one send covers about 20 seconds, so with three second-clock lines about 20 × (2 + 3 × 9) bytes, some 600 bytes, three times a second; a full day's first event is about 23,100 × 29 bytes, some 0.7 MB. Measured on NIFTY 2026-11-05 ([the report](../../engine/reports/2026-11-30/d43-levels.md)): with a trailed leg and the 55-minute exit (two lines), the first event at the day's end 406,571 bytes and an event at 60x 545 bytes on average, 577 at most; with the operator's six-rung ladder exit (eight lines), 1,021,664 bytes and 885 on average, 1,215 at most, above the estimate.
- **An older page** registers no listener for `levels` and reads the stream as before.

The session's thread shares its record with the stream's handlers through the replay's handle (`replay.rs`), one writer under a lock, appended at each publish and replaced at a restart. A replay without a strategy has no record and sends no `levels`.

## 8. A stored run (rule 9)

**No run stores levels, and the results page draws no box** (UI-13). Its Overview equity is over days, with no premium axis, and its Days tab already opens a day in the replay with the run's strategy, delay and plan attached, where every level of this plan is drawn.

For an intraday strategy that is the run's own day, since its days are independent and a replay is its one-day run. For a BTST or positional strategy it is not: the replay starts the day flat, while the run may have carried a position into it. So the levels' readout says, for a held strategy, that the replay starts the day flat.

Drawing a held run's day as the run traded it would need each day's record kept with the run: a new, optional file beside the run's others, written by the same `level_book`, read only when present, which a previous release does not read. Adding it changes what is stored for good, so it was the operator's (rule 10), Q-80. They answered on 2026-11-30 (UI-13): a run stores no chart levels for now, since their strategies are intraday; revisit when a BTST or positional strategy is in use.

## 9. The drawing

**On lightweight-charts 5.2** (`paneChart.ts`), three layers, each in a module of its own:
- **The boxes:** one series primitive on the main series (`charts/positionBoxes.ts`) draws the zones, the entry line, the stepping stop and target edges, the exit tick and the open box's R:R label, beneath the candles. Its `autoscaleInfo` holds the drawn levels, so Fit (UI-11) keeps them in view, and its price-axis views label the stop and the target. Its model (`charts/boxes.ts`, pure) is built from the fills, the steps and the replay's second, and holds no chart.
- **The free levels:** re-entry, momentum, range, range stop, daily limits and judged prices are line series stepped at their changes (`LineType.WithSteps`), each ending at the replay's second. A price line spans the chart's width, the day still to come included, so none is used for them.
- **The condition lines:** line series (`charts/conditionLayer.ts`, from `charts/conditionLines.ts`, wired by `charts/useStrategyDrawing.ts`), coloured point by point, muted where not live, titled by their text. The trailing line's last value is labelled on the axis. A line appends the seconds played (`series.update`) and is set whole only after a seek back or a change of source or timeframe. The marks of what fired join the fill marks in the markers plugin, the circle on the line's value, and pointing at them uses FillTip's tooltip.
- **The first draw** (task 10, the operator's report of 2026-11-30 that a chart stretched vertically when first drawn): measured at 1280 by 800 and by 1200, no pane changed height and no range moved between first paint and two seconds later; the stretch was the autoscale fitting a few flat bars (after a seek to 09:24:14 the spot's axis spanned 36 points). The main series keeps a least price span (`charts/priceFloor.ts`): half a percent of the price on the spot, a future or a stock, five points on VIX, ten on a straddle, an option or an IV, none on Strategy MTM or a condition's chart, widened about the middle, so the first draw is the settled shape and nothing past the replay's second is read for it.

**The legend's Strategy menu** sits beside Indicators, a dropdown of checkboxes: **Boxes**, **Levels** and **Lines**, each on while a strategy is attached and kept per chart with its bars (`strategyspace.replay.charts`). A layer turned off leaves the price scale too.

**Both themes and UI-3's colours:**
- The stop zone is the chart loss and the target zone the chart gain (dark `#1DE38F` / `#F83C5C`, light `#43957B` / `#B42318`), as tints the candles show through, their alpha worked out in the page from the token.
- The entry line is the text colour, dashed. The lines come from the categorical palette after the slots the indicators use (`SLOTS`), and a mark of what fired is the accent.
- Every colour is read from the tokens when the layer draws, and everything redraws on a theme switch (`setTheme`).

**No `px` (UI-1):** a label's size is a rem of the root font measured from the page (`rootFontPixels`), and widths are lightweight-charts' own line widths, as the indicators give them.

**Nothing per frame** (§2 rule 1, ENG-5):
- No component subscribes to a second. The layers' data changes only in the coalesced apply (at most three a second, 334 ms apart), which hands each layer what arrived, and each asks the chart to repaint once.
- The chart repaints the primitive itself on its own paints (a scroll, a zoom), and no React state changes then.

**At each speed:**
- At 1x an apply adds a second or none. At 60x it adds about 20 seconds: an open box's right edge moves on by that much at once, and every step inside those seconds is kept, since steps are appended, not replaced.
- A pause, a step and a seek forward append. A seek back redraws each layer whole from the cut record, as a change of source, style or timeframe redraws the chart (dashboard §9).
- A chart that cannot draw a layer says so in its place, as a chart that fails does (D25), and the others stay.

**What does not change:** the fill marks (UI-6), the crosshair (UI-10), Measure (it measures over the boxes), the steady price axis (D32: an axis label may widen it once, and it never narrows), the market series and their routes.

## 10. Tests

Written first and seen failing on their assertion (rule 12), over the examples fixture's 2026-10-26 (`tests/fixtures/examples`, example A's straddle with stops and re-entries cleared, as `tests/unit/core/backtest/leg_risk.rs`'s `bare` gives it). Its figures are worked by hand from the fixture's frames (`manifest.json`), not from the code.

**A level series, by hand** (`tests/unit/core/backtest/level_book.rs`). Leg 1 (index 0), the sold 25,000 CE, gets a stop of 3,000 points, a target of 2,000 points and trailing that moves the stop 500 paise for every 900 of its best move:
- **The entry:** sold at 09:20:01 at ₹101.40 (the bid). So `leg:0:stop` is ₹131.40 and `leg:0:target` ₹81.40 from 09:20:01.
- **The step:** at 09:24:12 the LTP is ₹91.54, a best move of 986 paise, one whole step, so the stop steps to ₹126.40 at 09:24:12. The best moves of 990 and 1,000 paise at 09:24:13 and 09:24:14 add no step.
- **The exit:** at 11:42:16 the LTP, ₹126.74, is at or above it. The exit is decided then and fills at 11:42:17 at the ask, ₹126.90, as `trail`: the fill the existing trailing test holds, so the target changes nothing.

**The box's steps at a trail** (`ui/tests/replay/charts/boxes.test.ts`), from that record and its fills:
- **The box:** short, its stop zone from ₹101.40 up to ₹131.40, then from 09:24:12 to ₹126.40, and its target zone down to ₹81.40.
- **The R:R:** 0.67 at entry (₹20.00 over ₹30.00) and 0.80 now (₹20.00 over ₹25.00). At 09:24:14 it is ₹10.00 a unit from the target and ₹35.00 from the stop.
- **The close:** at 11:42:17 with `trail`, its decision tick at 11:42:16.
- **The words:** a lock that takes the stop past the entry reads "no risk left", and a leg with no target "no target".

**The exit marker at the crossing second** (`tests/unit/core/backtest/level_lines.rs`, and `ui/tests/replay/charts/conditionLines.test.ts` for its drawing). The same document with no leg risk and the exit `straddle("atm") crosses_above 1.02 * ema(straddle("atm"), 3)`:
- **The straddle** at the day's 24 captured seconds is the ATM CE plus PE (the fixture's other strikes move both legs by one step, so the sum holds whatever strike is ATM).
- **The EMA** is seeded at 09:20:01 with 19,923.3333 paise, the mean of 20,050, 19,880 and 19,840.
- **Before:** at 13:05:45 the straddle, 19,550, is at or below the line, 19,977.7552.
- **The crossing:** at 13:59:59 the straddle, 22,806, is above the line, 1.02 × 21,196.0173 = 21,619.9376. So the exit fires at 13:59:59. Both legs are bought back at 14:00:00 at the asks, ₹105.10 and ₹121.15, and the mark is at 13:59:59: on the one-second line at that second, on one-minute candles on the 13:59 candle (BAR-3: it holds 13:59:01 to 14:00:00).
- **The line's role:** `exit:0:0:right` is the trailing line, `null` before 09:20:01, live from 09:20:01 (the legs' fill) to 13:59:59, and muted from 14:00:00, when the exit fills and no leg is open.

**The engine** (`tests/unit/core/expr/compared.rs`, `tests/unit/core/backtest/level_book.rs`, `level_lines.rs`):
- **Comparisons:** each read and each op of §4's tables gives its anchor; the texts are cut as written; `straddle_vwap("atm")` sits on the ATM straddle; `rsi(spot, 14) < 30` is a condition's own chart; `time > 10:00:00` is listed and not drawn.
- **Live:** in the tier exit, the 13-minute part is live only once `mtm` reaches the lock.
- **The levels:** a lock with no stop sets the stop at its trigger; breakeven steps the other leg's stop to its entry; a `re_cost` level lasts from the exit to the re-entry; momentum's noted price and trigger.
- **The book:** an overall stop, its trailing and the daily limits on the MTM, each worked by hand; a hybrid stop's level on the MTM equal to its premium level by §6's identity.
- **The rest:** a breakout's forming range, its triggers from `range_end` and its range stop; a `condition_sides` day's marks, the side and its legs, and a spent edge with why.
- **Determinism:** a day's `DayOutcome` (its fills, events and figures) equal with the record on and off, and a bar-clock operand only at its bars' ends.

**The replay** (`tests/integration/app/replays/levels.rs`):
- **Equal to the run:** the levels a replay sends equal the record of its one-day run.
- **Nothing ahead:** nothing is past the replay's second at 1x, at 60x, by step and by seek. After a seek back the record equals a fresh replay's at that second.
- **Reconnecting:** a stream's first event equals the events before it put together.
- **Older pages:** a page with no `levels` listener reads as before.
- **Measured once, with the command, machine and day named:** the first event's size at the day's end, an event's size at 60x, and a seek back to the day's end with the record on and off.

**The page** (`ui/tests/replay/levelBook.test.ts`, `stream.test.ts`, `PositionList.test.tsx`, `charts/positionBoxes.test.ts`, `charts/conditionLayer.test.ts`, `charts/Legend.test.tsx`):
- **The record:** appended in order; a repeated second or step dropped; cut at `rewound_to_ts`; replaced by a `from_start` event; nothing past the shown second drawn.
- **The drawing:** the zones in the chart pair in both themes; the layers' toggles and their price scale; the legend keeping one height.
- **The panel** states each open position's stop, target and R:R in words.

**Journeys** (`ui/tests/e2e/levels.spec.ts`), on the fixture through the real app and worker:
- **A trailed leg:** a strategy whose leg trails, watched at 60x: its box steps and closes as `trail`, and pointing at it lists the levels.
- **The trailing line:** the crossing exit's line on the ATM straddle, the circle at 13:59:59 and its tooltip.
- **The book:** an overall stop's box on Strategy MTM.
- **A seek back:** the boxes and lines cut at the target.
- **The look:** both themes at 1280, read from the chart's pixels as `look-chartfix.spec.ts` reads the equity, with screenshots under `.temp/e2e/chartlevels/shots/`.
- **Still within the suite:** `readsOnce.spec.ts` and `steady.spec.ts` pass unchanged.

## 11. Tasks

One commit each, in order, on the `chartlevels` track. Tasks 2 to 4 wait for D42 to land; the later ones follow them.

| # | Task | Its files | What it shows |
| --- | --- | --- | --- |
| 2 | A comparison's operands as series | `crates/ssp-core/src/expr/`: `ast.rs`, `parser.rs`, `check/mod.rs`, `check/anchor.rs` (new), `program.rs`, `evaluator.rs`, `mod.rs`; `tests/unit/core/expr/compared.rs` | `Program::comparisons()` and `Evaluator::value`; §4's anchor tables, the texts, the logic above each part and `straddle_vwap`; every existing `expr` test unchanged |
| 3 | The leg and book levels, recorded | `crates/ssp-core/src/spec/`: `guard.rs`, `overall.rs`, `in_force.rs` (new), `mod.rs`; `crates/ssp-core/src/backtest/`: `day.rs`, `level_book.rs` (new), `mod.rs`; `tests/unit/core/backtest/level_book.rs` | §10's level series by hand; the lock, breakeven, re-entry, momentum, overall, daily-limit and hybrid levels; a run's files unchanged with the record on |
| 4 | The conditions' lines, the breakout and the marks | `crates/ssp-core/src/spec/`: `conditions.rs`, `expressions.rs`, `breakout.rs`, `entries.rs`, `reentry.rs`, `in_force.rs`; `crates/ssp-core/src/backtest/level_book.rs`; `tests/unit/core/backtest/level_lines.rs` | §10's crossing at 13:59:59; lines at their clocks; live parts; a breakout's range and triggers; `condition_sides`' marks and spent edges |
| 5 | The replay sends them | `crates/ssp-app/src/replay.rs`, `replay/session.rs`, `replay/attached.rs`, `replay/levels.rs` (new), `http/replays.rs`; `tests/integration/app/replays/levels.rs` | §7's event, the first event of a connection and the cut after a seek back; §10's replay tests and its three measurements |
| 6 | The page holds them | `ui/src/api/types/replay.ts`, `ui/src/replay/levelBook.ts` (new), `stream.ts`, `replayStore.ts`; `ui/tests/replay/levelBook.test.ts`, `stream.test.ts` | the record appended, deduplicated, cut and replaced, nothing past the shown second |
| 7 | The position boxes and Strategy MTM | `ui/src/replay/charts/`: `boxes.ts`, `positionBoxes.ts` (new), `paneChart.ts`, `ChartPane.tsx`, `ChartGrid.tsx`, `source.ts`, `SourcePicker.tsx`, `StrategyLayers.tsx` (new); `ui/src/replay/PositionList.tsx`; `ui/src/styles/replayCharts.module.css`; `ui/tests/replay/charts/boxes.test.ts`, `positionBoxes.test.ts`, `ui/tests/replay/PositionList.test.tsx`, and the chart mock `ui/tests/replay/lightweightCharts.ts` | §10's box at a trail, its R:R and words; the short and the long box; the book's box; the free levels; the toggles; both themes |
| 8 | The condition lines and the marks | `ui/src/replay/charts/`: `conditionLines.ts`, `conditionLayer.ts` (new), `paneChart.ts`, `ChartPane.tsx`, `Legend.tsx`, `source.ts`, `SourcePicker.tsx`; `ui/tests/replay/charts/conditionLines.test.ts`, `conditionLayer.test.ts`, `Legend.test.tsx` | the lines on their anchor's chart and on a condition's own; live and muted; the trailing line's label; the mark at 13:59:59 on a line and on a candle; the legend at one height |
| 10 | The first draw settled (added 2026-11-30) | `ui/src/replay/charts/priceFloor.ts` (new), `paneChart.ts`, `ChartPane.tsx`; `ui/tests/e2e/firstDraw.spec.ts`, `levelsMade.ts`, `ui/tests/replay/charts/priceFloor.test.ts` | §9's first draw: each pane's height and axis unchanged from first paint to two seconds later, in both themes at 1280 by 800 and by 1200, and three flat bars spanning the floor |
| 11 | A `first_known` ladder's rungs (added 2026-11-30) | `crates/ssp-core/src/expr/check/rungs.rs` (new), `first_known.rs`, `check/mod.rs`; `crates/ssp-core/src/backtest/level_reads.rs`, `level_book.rs`; `crates/ssp-app/src/replay/levels.rs`; `ui/src/replay/charts/conditionLines.ts`, `conditionLayer.ts`; `tests/unit/core/expr/rungs.rs`, `tests/unit/core/backtest/level_rungs.rs` | §4's ladder: the step from the 3- to the 5-second rung at 09:24:13, a rung kept only when it moved, the spread's ladder on its own chart |
| 9 | Journeys, review and close | `ui/tests/e2e/levels.spec.ts`; the docs below | §10's journeys; one independent review and its fixes; the sweep once; then [dashboard](../../plans/next/dashboard.md) §9 and §12, [http-api](../../plans/next/http-api.md) §7, [the simulator](../../engine/next/simulator.md) §7, [architecture](../../plans/next/architecture.md)'s module table, [strategies.md](../../manual/strategies.md) and [expressions.md](../../manual/expressions.md) (a paragraph each on what the replay draws), [docs/README.md](../../README.md), this plan moved to `docs/completed/chart-levels/`, the build log's record and CLAUDE.md's line |

A file that passes 400 lines in a task splits in that task (rule 14). As built, the splits and new files were: task 2's `expr/compared.rs` and `check/relations.rs` (the comparisons and crossings, out of `check/mod.rs`); task 3's `spec/in_force.rs`; task 4's `spec/in_force_lines.rs` and `backtest/level_defs.rs`, `level_parts.rs` and `level_reads.rs`; task 5's `replay/drive.rs` (out of `session.rs`); task 7's `charts/freeLevels.ts`, `paneLevels.ts`, `StrategyLayers.tsx` and `useOpenMenu.ts`; task 8's `charts/useStrategyDrawing.ts`; and task 9's `charts/sorted.ts`, the rows-in-time-order search the review asked for.

## 12. Questions for the operator

| Row | Question | Built meanwhile |
| --- | --- | --- |
| Q-80, answered as UI-13 on 2026-11-30: no, not for now | Should a run keep each day's levels (the stops, targets and condition lines the replay draws) in a new file beside its others, so a BTST or positional run's day can be drawn as the run traded it, with the position it carried in? A replay of a day is a one-day run that starts flat, so it shows an intraday run's day exactly but can differ from a held run's day. The file would be optional and read only where present, so a previous release still reads every run (rule 9), and it adds a little to every run and none to a sweep's trial. | No run stores levels and the results page draws no box. A day opened from a run's Days tab shows the replay's one-day run with its levels, and for a held strategy the levels' readout says the replay starts the day flat. |

## 13. Decided here (the builder's choices, rule 10)

- The levels come from the engine's own state, read after each step, never worked out again in the page.
- The book's box is on Strategy MTM in rupees, where every overall rule is exact. A premium chart has one level only when every leg has one quantity.
- Every position has a box; a leg with no leg-level rule has one with no zones.
- R:R is read from the entry, as a position tool reads it, at entry and now. Its readings without a ratio are words, and no reward or risk is invented (rule 7).
- A comparison is drawn on the chart its operands' units match (§4's anchors), and on a chart of its own otherwise.
- A part is in force (live) when it alone could make its expression true.
- The record travels on the stream: a new event, and the whole record first on every connection, so no new request is made.
- No future time is drawn; the readouts say the times to come.

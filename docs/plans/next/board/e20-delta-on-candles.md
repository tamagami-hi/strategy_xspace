# E20: delta strategies on candles, and a premium floor that waits

The operator's decisions of 2026-12-18: SRC-16 (as replaced), SPEC-38 and SPEC-39 (`docs/records/decisions.json`). SPEC-40 followed the same day. **SRC-16 was replaced again on 2026-12-29: the chain view shows our own IV and delta on every candle day ([E37](e37-own-iv.md)); a run's `candles.delta` stays as task 1 and SRC-20 have it.** Track `candledelta` builds task 1, and track `deltafloor` builds tasks 2 and 4. Task 3 is the main session's.

## Why

The operator wants to test a delta strategy on NIFTY's candles to 31 Aug 2026, then on the seconds days. The strategy is in `.temp/strategies/delta-sell/`:
- sell the CE and the PE nearest delta 0.3 at 09:20, 3 lots each;
- stop when a leg's |delta| reaches 0.4, target when it falls to 0.1;
- re-enter the next 0.3 delta after either, at most 10 entries a leg a day;
- never sell one priced under ₹30;
- out at 15:14.

Three things block it today:
- **Strike by delta:** an `ohlc` run refuses a delta strike rule (`spec/ohlc.rs`, `E_SERIES_FOR_MODE`).
- **Delta levels:** on candles, a leg's delta reads unknown (`spec/candle_iv.rs` gives IV only), so a delta stop or target never fires.
- **The floor:** a delta strike rule has no premium floor.

## Task 1 (`candledelta`): candle runs read an option's delta (SRC-16, SPEC-38)

**The delta of an option candle:**
- FYERS' own (`Cell::delta()`) where the minute's candle carries it, and then nothing is computed;
- else Black-76 from the candle's close, the future and the repo rate in force (`PriceBasis::Close`, as `candles::close_greeks` does).

That is `candles::close_greeks::side_greeks`, without its `COMPUTED_FROM` date limit. SRC-16 now computes the gaps on any date, so the chain view's `greeks_source` is `fyers_or_computed` on every candle day. Remove the limit there too, and update `http-api.md`, the replay's chain header text and the E17 T2 tests that pinned the date.

**Read at the candle's close only.** A delta exists only at the frame where the candle closes, never at its open or extreme frames (rule 6).

**In a run:**
- `RunMarket::greek(_, Greek::Delta)` on candles (`spec/candle_iv.rs`) gives that delta at close frames and `None` elsewhere. It needs no `candles.iv`, which stays the setting for IV and `atm_iv` alone.
  - With no rate in force where a gap needs computing, it reports the day's `no_risk_free_rate` once, as a per-second delta rule does.
- **Strike rules:** `closest_delta` and `delta_range` read each strike's delta this way on candles (`spec/strike.rs::deltas` takes them from the candle source instead of mids).
  - Take the refusal out of `spec/ohlc.rs` and its tests.
  - A strike with no delta is left out of the rule, as today.
- **Delta levels:** a leg's `delta` stop and target (`spec/leg_reading.rs`) judge at closes through the same read. Unknown never judges.
- **When decisions happen:** a strategy that reads delta (a delta strike rule on any leg, lazy legs included) decides its entries and its re-entries only at close frames on candles. Its at-entry window is then a whole bar, as `Strategy::judges_entries` and `entry_window` already do for `candles.iv` `fyers`/`black76`.
  - For re-entries, guard `Strategy::reentries` (`spec/reentry.rs`): on candles, a leg whose strike rule reads delta is not tried at a non-close frame. Then `re_resolve` never gives up on a mere `delta_unknown` between closes.
  - Do not touch `re_resolve`, `enter` or `entries.rs::start`; task 2 owns them.
- **A replay** of a candle day (SIM-28) follows the same path, so a candle replay of such a strategy trades as its run does.
- **A per-second run is unchanged:** every per-second golden and test stays green.

**Tests,** each with a failing control:
- a candle carrying FYERS' delta: the rule and the stop read exactly it;
- a candle without one: Black-76 from its close, on a date before 2026-09-01 too;
- no rate in force: unknown, with `no_risk_free_rate` reported once;
- an `ohlc` run with a `closest_delta` leg sells the strike nearest the target at the 09:20 close and fills at the next bar's open;
- a delta stop and a delta target each fire at the first close that reaches them, and not at an extreme frame between closes;
- a delta-strike re-entry on candles waits for the next close instead of giving up;
- the minute replay of such a day equals its run's day.

**Docs:** strategy-spec §4 and the E16 T2 "As built" note, the simulator's §8 and its `ohlc` refusals list, `docs/manual/expressions.md` if it names the refusal, and http-api's `greeks_source`.

## Task 2 (`deltafloor`): a premium floor on any option leg, that waits (SPEC-39)

**The field:** every option strike rule takes an optional `min_premium_paise` (an integer ≥ 1, or a `{"param"}` like the other paise fields). The operator widened it on 2026-12-18: "the floor filter should be available for all strategies but must have a none option".
- Absent, or `null`, is None: the rule behaves exactly as before the change, and every golden is unchanged. Rule 9: documents saved before it still read.
- A future or equity leg has no strike rule, so no floor.
- Parse it (`spec/read_strike.rs`), validate it (`spec/validate.rs`), resolve parameters (`spec/resolve.rs`), add it to the JSON Schema of `GET /strategies/schema` (`spec/schema.rs`) and to the sweep checks.

**The rule:** the strike chosen by the leg's rule, as today, then its price at `selection_price`. Under the floor, the rule answers a new `Unresolved` reason, `under_min_premium`. Exactly at the floor sells.

**Waiting, not giving up:**
- **The first entry:** a leg left `under_min_premium` at the strategy's entry (`at_time`, a range, a condition, a side) is not sold. It is not `skip_day` and not `skip_leg`, whatever `on_unresolved_leg` says. The other legs enter as normal.
  - The leg then waits: it is armed to open alone, uncounted (a new kind beside `ArmedBy::Leg`, `Overall` and `Lazy` in `spec/reentry.rs`).
  - It is tried again at each later decision until its strike qualifies, then opens with `FillReason::Entry`. Past `no_reentry_after`, or the exit if that is null, the wait ends.
- **A re-entry:** `re_resolve` keeps the re-entry armed on `under_min_premium` instead of clearing it. It does not count against `max_count` until it opens (`enter` already counts only on open).
- **One position at a time:** a leg never opens while it holds a position or a pending order. Re-entries already check this; the waiting first entry must too.
- **Events:** the day's events record `under_min_premium` once per wait, when it starts (`{"strike_paise","price_paise","min_premium_paise"}`), and the open when it ends. No event at every frame.

**The builder** (`ui/src/builder`): every option leg gets a "Minimum premium" control, whatever its strike rule:
- a choice of None (the default) or ₹, with an amount box shown for ₹;
- saved as paise, like the other premium inputs, or `null` for None, and read back when a strategy loads.

Add Vitest tests for None and an amount through a save and a load, under several strike rules.

**Tests** (Rust, each with a failing control):
- under the floor at 09:20, the leg opens at the first later second whose delta strike is at or above it, and the other leg opens at 09:20;
- a re-entry under the floor stays armed, opens later, and is counted once;
- 10 entries in a day at most, with `max_count` 9;
- never two positions on one leg;
- the wait ends at `no_reentry_after`;
- no floor: results byte-identical to today's goldens.

**Docs:**
- strategy-spec §4's table and its "As built" note, with the new `unresolved_leg` reason;
- §7's re-entry "As built", the new waiting rule;
- `docs/manual` for the builder's field.

## Task 4 (`deltafloor`, after task 2): one position at a time across the legs, the richer premium chosen (SPEC-40)

The operator wants a second variant of the study: one position in total, not one per side.

**The field:** an optional top-level `one_at_a_time`: `{"pick":"highest_premium","max_entries":N}`.
- `pick` has one value today, `highest_premium`, read as an enum.
- `max_entries` is an integer ≥ 1, or a `{"param"}`.
- Absent, or `null`, nothing changes (rule 9).

It is `E_TYPE` with:
- a leg's `reentry` that is not null;
- any lazy leg;
- an entry other than `at_time` or a range;
- an `overall_reentry`.

**The rule:**
- **One position at all:** while any leg holds a position or a pending order, no leg opens.
- **When flat, choose the richer premium:** whenever the strategy is flat, at its entry and after each stop or target of a leg, every leg is resolved by its own strike rule and floor (SPEC-39). Among those that qualify, the one whose chosen strike has the highest price at `selection_price` opens. A tie takes the first listed. A first open has `FillReason::Entry`, a later one `ReEntry`.
- **None qualifying:** the strategy keeps checking at each later decision until `no_reentry_after`, or the exit if that is null. On candles, decisions are at closes when a leg reads delta, as task 1 sets.
- **The cap:** `max_entries` counts the day's opens across all legs, and the checking stops when it is reached.
- **What does not re-open:** a time exit, an overall exit or a daily limit opens nothing more.
- **Events:** `one_at_a_time_pick` at each open, naming each candidate leg with its strike and price, or its unresolved reason.

**The builder:**
- a strategy-level "One position at a time" switch, with the pick (one option) and a "Max entries" box;
- while it is on, the per-leg re-entry and lazy-leg controls are disabled, with a line saying why;
- Vitest tests for saving, loading and the disabled controls.

**Tests,** each with a failing control:
- at 09:20 with both legs qualifying, only the richer one opens;
- after its stop, the richer one at that later decision opens, which can be the other side;
- never two positions at once;
- with no leg qualifying, it opens at the first later decision where one does;
- the cap stops the day at N opens;
- the field absent: every golden is unchanged;
- each `E_TYPE` combination is refused.

**Docs:**
- strategy-spec: a new subsection beside §7;
- the manual's builder page.

## Task 5 (`deltafloor`, after task 4): the review's fixes to the floor (SPEC-41)

The operator answered Q-313 on 2026-12-18 ("Keep waiting", SPEC-41), and an independent review of tasks 2 and 4 found the rest.

- **(a) A floor wait outlasts a moment it cannot price.** While a leg with a floor waits, for its first entry or any re-entry, a decision at which its rule cannot price at all (`no_spot`, `price_unknown`, `delta_unknown`, `no_risk_free_rate`) is passed over and the wait goes on. Only `no_reentry_after`, the exit, or a structural reason (no contract key, no lot size, a strike not listed) ends it. A leg whose floor is None keeps today's give-up behaviour; the goldens are unchanged.
- **(b) A condition's waiting entry is counted when a leg opens.** In `spec/conditions.rs`, a condition entry whose legs all start a floor wait counted `max_entries`, the side's count and `entered_at` at its edge, so later edges burned entries. Count only when a leg actually opens. Under `condition_sides` a waiting leg never opens beside another side's position: a side enters only while every leg is flat and no leg outside it waits.
- **(c) The rate a candle run names.** `spec/contracts.rs` named the rate in force for any delta rule on candles, even when every delta came from FYERS. Name it only when a computed delta used it (`CloseDeltas::risk_free_rate`).
- **(d) A wait that ends without opening says so:** one `floor_wait_ended` event (`{"reason":"no_reentry_after"|"exit"|"session_end"}`).
- **(e) Docs:** a `re_cost` re-entry reopens the same contract, so the floor does not apply to it; strategy-spec §4 and §7 and the manual.

**Tests,** each with a failing control: (a) on candles (a minute with no candle for the chosen strikes during a wait) and per second (a spot of 0, for a first-entry wait and a re-entry), a leg without a floor still giving up, and a strike not listed ending a wait; (b) a condition whose legs all wait at two edges still enters at a third under `max_entries` 2, and under sides the other side's edge never opens beside a waiting leg; (c) a candle run with FYERS' delta everywhere names no rate, one with a computed gap names it; (d) the event at `no_reentry_after` and at the exit, and none when the wait opens.

## Task 7 (`secondbars`): a per-second strategy decides its entries on its own bars (SPEC-42)

**Why:** the study's hold-out (`.temp/studies/delta-sell/report.md`) found candle and per-second days of the delta-sell strategy uncorrelated (−0.14). A candle run decides at a minute's close on that minute's candle, and a per-second run decides at the entry second on mid quotes. So they picked strikes 50 points apart and then flipped sides. The operator: "seconds should make its own ohlc if the strategy requires it, then calculate the required parameters on it and then make the entry decisions based on it."

**The field:** `timing.decide_on_bars`: `"1m"`, `"3m"`, `"5m"`, `"10m"`, `"15m"`, `"30m"` or `"60m"` (no `1d`: a session bar closes when nothing more can enter), or an enum `{"param"}`. Absent or `null` changes nothing (rule 9); the previous release refuses it, `E_UNKNOWN_FIELD` at `/timing/decide_on_bars`.

**As built (strategy-spec §3a, the simulator's §3):**
- **When:** on a per-second day, entries are judged only at bar closes on BAR-3's grid from 09:15. This covers the first entry, re-entries, lazy legs, SPEC-39's floor waits, a condition's edge, momentum, breakouts and SPEC-40's pick.
  - The first fresh step at or after a bar's end judges that bar, once. An `at` 09:20:00 entry decides at 09:20:00 on the 09:19 bar; `09:20:30` decides at 09:21:00.
- **On what:** the strike rules read a one-frame chain built from the bar (`spec::bar_close`):
  - each strike's last captured LTP in the bar;
  - no price for a strike whose volume did not move in the bar;
  - the spot's last known value;
  - no bid or ask.
- **Delta:** Black-76 on the closes through the candle path's `CloseDeltas`, with no FYERS source.
- **The floor and the pick:** both compare those close prices.
- **Still per second:** fills under the run's model and delay from the decision second; stops, targets, trails and exits.
- **`selection_price`:** `mid` is `E_TYPE` beside the field.
- **On candles:** an `ohlc` or `hybrid` run whose `bar_timeframe` differs is `E_BAR_TIMEFRAME` at `/timing/decide_on_bars`. With the field, candle days judge entries at closes only.
- **Builder:** Timing, *Decide entries on bars* (None, or a bar length).
- **Not covered:** expressions, momentum, a re-entry at cost and a breakout's level read their values at the decision second, the bar's close second when captured, not a separate bar series.

**Tests** (`tests/unit/core/backtest/decide_on_bars.rs` on a written day, `tests/unit/core/spec/decide_on_bars.rs`, `tests/unit/core/spec/bar_close.rs`, `ui/tests/builder/decideOnBars.test.tsx`), each seen failing:
- the 0.25-delta put: 24,800 on the bar's close, where the entry second's mids sell 24,700;
- an entry at the first close at or after its time, filled per second with the fill delay;
- a close the capture missed, judged at the next second on the bar's closes, with the pick following those closes;
- a stop judged per second, and its re-entry at the next close;
- a floor wait tried only at closes;
- `null` byte for byte as absent;
- the reading, parameters, schema, the `mid` refusal and the candle-run refusal;
- on candles, entry at a close.

## Task 11 (`barclose`): a bar close never reads a stale price

An independent review of task 7 found that a strike's close could be an LTP carried from an earlier bar. That happened when the day held no volume, when the capture started inside the bar, or when a gap left only a frame from before the bar's start. Now a strike is priced only when its volume rose within the bar: against the frame stamped at the bar's start, else against the bar's first frame. A day without a volume column prices no strike, which leaves an entry unresolved rather than refusing the field. Strategy-spec §3a also notes that an `at` entry tries only closes within its one-bar window, and that a `10m`, `30m` or `60m` grid's last, cut bar is never judged.

## Task 3 (main session): the delta-sell study

**Done on the test stack, 2026-12-18 and 19.** Variants A and B ran on NIFTY 1m candles from 2018-10-10 to 2026-08-31, once the admin rows before 2022 had been entered, with the ₹30 floor and the seconds days from 2026-09-01 left as the hold-out. The sweep that followed (216 trials, 2019 to 2025, its views by DTE) ran again on 2026-12-19 after the exchange holidays were entered (E24 T7): on the trial checked, the engine's session DTE was known on every one of 1,731 days and equalled a count of the data's own trading days on 1,722. The other 9 lie just before a special session and touch only DTE 2 to 4. The study's figures are the operator's and stay out of the repository.

1. Land both, run local CI, release and deploy to the test stack.
2. Run `.temp/strategies/delta-sell/` on NIFTY candles at 1m, from the first rate row (2020-05-22) to 2026-08-31, 3 lots, with the floor at ₹30, in two variants:
   - **A:** CE and PE each one position at a time, 10 entries a side;
   - **B:** `one_at_a_time` with `highest_premium`, 10 entries in total.
3. Report the result. Plan the parameter sweep on candles, holding 2026-09-01 to 2026-12-17's seconds days out as the hold-out.

## Task 12 (`owndelta`): candle runs decide on our own delta by default (SRC-20)

**As built.** A run's `candles.delta` is `black76` or `fyers` (`ssp-core::candles::delta::DeltaForm`, carried in `backtest::CandleRun` beside `iv`).
- **`black76`:** no `CandleDelta` is held beside a walked day (`CandleRun::reads_fyers_delta`, read by `path_source_on` and `stock_walker_on`), so `CloseDeltas` prices every strike by Black-76 at the close. A run, a hybrid run's candle days, a sweep's trials and a candle replay all build their walker that way, and no pricing code changed.
- **`fyers`:** SRC-16 as task 1 built it.
- **Defaults:** `ssp-app::run_candles::RunCandles::parse` gives a new request `black76` when `delta` is absent or null, and `parse_stored` reads a stored run without it as `fyers`. `stored()` always writes the value, so run setup, sweeps, walk-forwards and hold-out spends store it. A bad name is refused at `candles.delta`, naming "black76 or fyers".
- **Replays:** a day replayed from a run reads the run's candles through `parse_stored` (`http/replays/run_day.rs`), so an older run replays on `fyers`. `ssp-app check run` takes `--delta`, `black76` when left out.
- **`run.json`** writes `candles.delta` only for `black76`; under `fyers` it is absent, as before, so a rerun of an older run writes the same bytes.
- **Unchanged:** `candles.iv`, the chain view's FYERS values, the run's labels, and every candle golden and test under `fyers`.
- **A rollback to 1.2.0** ignores `candles.delta` and reruns `black76` runs and sweep trials as `fyers`, without warning.
- **The dashboard:** run setup, sweep setup, the hold-out form and the replay's strategy row show a **Delta** select, ours first and chosen. A replay opened from a run sends the run's delta, or `fyers` when the run stored none. The run result names the delta under its labels, FYERS' for a run stored without it.

**Tests,** each seen failing (tally red, then green):
- `tests/unit/core/backtest/ohlc_own_delta.rs`: at a target of 0.295 a run sells Black-76's nearest strikes under `black76` and FYERS' under `fyers`. With FYERS' delta set to 0.45 at 09:28, a 0.4 delta stop fires at 09:46, where Black-76 reaches 0.4, under `black76`, and at 09:28 under `fyers`. The predicate and the names are tested too.
- `tests/unit/app/run_candles.rs` and `cli_run.rs`: the two defaults, the refusal and the stored value.
- Vitest: every form sends `delta`. The Delta select, the replay of an older run and the result's line are tested too (`tests/results/RunDelta.test.tsx`).
- No journey covers candle run setup, so none was added.

## Task 13 (`owndelta`): the review's fixes to own delta

**As built.**
- `tests/unit/core/backtest/ohlc_own_delta.rs` opens an INFY stock-chain day through `stock_walker_on`. FYERS' delta is held beside it for a `fyers` run and never for a `black76` one. The test fails with the walker's line reverted.
- `tests/integration/app/runs_own_delta.rs` posts a sweep and a hold-out spend over 2026-07-29 whose candles name no delta. Every trial and the spend sell CE 25,100 and PE 24,900 at a 0.295 target, and their `run.json` names `black76`. A run naming `fyers` sells 25,150 and 24,850.
- The `ohlc` and hybrid refusals for missing candles name `delta` with the other members (`tests/unit/app/http/run_ohlc.rs`).
- The candle fields' note says the path, slippage and IV form are not chosen for you, and the delta starts as ours.

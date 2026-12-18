# E20: delta strategies on candles, and a premium floor that waits

The operator's decisions of 2026-12-18: SRC-16 (as replaced), SPEC-38 and SPEC-39 (`docs/records/decisions.json`). SPEC-40 followed the same day. Track `candledelta` builds task 1, and track `deltafloor` builds tasks 2 and 4. Task 3 is the main session's.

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

## Task 3 (main session): the delta-sell study

1. Land both, run local CI, release and deploy to the test stack.
2. Run `.temp/strategies/delta-sell/` on NIFTY candles at 1m, from the first rate row (2020-05-22) to 2026-08-31, 3 lots, with the floor at ₹30, in two variants:
   - **A:** CE and PE each one position at a time, 10 entries a side;
   - **B:** `one_at_a_time` with `highest_premium`, 10 entries in total.
3. Report the result. Plan the parameter sweep on candles, holding 2026-09-01 to 2026-12-17's seconds days out as the hold-out.

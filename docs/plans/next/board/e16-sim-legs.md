# E16: the simulator's chain fits 65:35, and its legs carry stops, targets, trailing and re-entries

The operator's decisions of 2026-12-17: PRJ-22, SPEC-37, SIM-39 and UI-23 (`docs/records/decisions.json`). Two tracks with no file in common: `simchain` (task 1) and `simlegs` (tasks 2 to 5).

## Task 1 (`simchain`): the chain at 65:35, and "—" where candles hold no price (UI-23)

- **Layout.** `ui/src/styles/simulatorDesk.module.css` now gives the chain `minmax(60.5rem, 1fr)` and the right panel `minmax(26rem, 40rem)`, so the chain takes about 72% of a 1,900-pixel window.
  - Make it 65% and 35% of the desk's width, with no gap left over.
  - Keep minimums so neither side becomes unusable on a narrower window.
  - Below the existing one-column breakpoint, the layout stays as it is.
- **Bid and ask on candle days.** `ui/src/chain/ChainCells.tsx` writes "not in candles" in both cells. Show a short dash ("—") instead, with the reason in its `title` or accessible name ("candles hold no bid or ask"), so the column stays narrow.
- **Tests:**
  - Vitest for the dash and its accessible reason.
  - The journeys that read those cells or the simulator's widths (`simulatorLayout.spec.ts`, `simulator.spec.ts`, any others that fail) are updated to the new words and widths.
  - Run them through `tools/ci/local.sh --only dashboard`, and run the simulator journeys alone with `npx playwright test` and the test Postgres.

## Task 2 (`simlegs`): underlying and delta stops and targets (SPEC-37)

`ssp-core::spec` reads a leg's `risk` (`read_risk.rs`), and `levels.rs` and `guard.rs` judge it each second on the leg's own premium (strategy-spec §5).

- **Two new `LegLevel` types for `stop_loss` and `target`:**
  - `{"type":"underlying","value_paise":N}`: a move of the underlying from its price at the leg's entry fill. A stop fires on the move against the leg: for a long call or a short put, the underlying falling N; for a long put or a short call, rising N. A target fires on the move in its favour.
  - `{"type":"delta","value":D}`: the leg's absolute delta reaching D, with 0 < D ≤ 1. A stop fires when the leg's |delta| moves against it to D: rising to D for a sold leg, falling to D for a bought leg. A target fires when it moves in its favour to D.
- **Where the underlying comes from:** the spot the run already reads for ATM. **Where delta comes from:** the simulator's §8, the same delta `delta(option(…))` reads.
- **Unknown stays unknown (rule 5):** with no spot or no delta at that second, the rule does not judge.
- **Trailing** (`trailing.x`/`y`) also takes `underlying` points.
- **Delta and trailing:** delta takes no trailing. A trailing or `lock_and_trail` beside a delta stop is `E_TYPE`, named.
- **Validation:** `E_TYPE` for a non-positive amount or a delta outside (0, 1].
- **Schema:** the JSON Schema of `GET /strategies/schema` lists both types.
- **Formats stay readable (rule 9):** a document without them reads as before.
- **Docs:** strategy-spec §5 gains the two types.
- **Tests first, each with a failing control:**
  - a run whose sold CE stops on an underlying rise;
  - a bought PE whose target fires on |delta| reaching 0.6;
  - an unknown delta that never fires;
  - every existing stop and target unchanged (the goldens reproduce).

## Task 3 (`simlegs`): the manual book acts on each leg's rules (PRJ-22, SIM-39)

The replay's manual book (`crates/ssp-app/src/replay/book.rs`, `manual.rs`, `manual/order.rs`, `refusal.rs`, `http/replays/book.rs`) holds legs placed by orders and closed only by opposite orders or the second-press undo (E10 T5).

- **A leg's `risk`.** A leg may now carry a `risk` block: the builder's leg risk object (task 2's types included), its re-entry (strategy-spec §7's leg re-entry kinds and counts), and `check_on`.
- **Routes:**
  - `PUT /api/v1/replays/{id}/legs/{leg}/risk` sets it;
  - `DELETE` on the same path clears it;
  - each checks the document with the same reader as the builder, and refuses with its issues (422), never a 500.
  - The book's JSON carries each leg's `risk` and its state: the stop now (after trailing), the target, the next re-entry, and the exits and re-entries so far with their reasons.
- **One evaluation, by the second, deterministic.** The book as of second *t* is the placed legs plus every exit and re-entry their rules produce up to *t*, judged by `ssp-core::spec`'s guard. No second code path is allowed. A seek back shows the book as the rules leave it at that second, the same as playing forward to it. An exit fills like any order the book fills (the next second's touch, SIM-1), and its reason is `stop`, `target`, `trail` or `reentry`.
- **On candle days (SIM-39):**
  - Each minute is judged on its high and low, the adverse extreme first, as SIM-33 walks a run's candle. A minute that reaches both the stop and the target counts as the stop.
  - Beside the acting reading, the book also reports what a close-only rule would read for each level: hit or not, at which minute.
  - Per-second days judge each second's price as a run does.
- **Undo (E10 T5) stays as it is:** undoing a leg removes it and every exit and re-entry its rules made. Re-entries count against the book's leg limit, and a refused re-entry is named.
- **Tests:**
  - per-second and candle days;
  - the adverse-first case;
  - seek-back equals play-forward;
  - a trailing stop that tightens and never loosens;
  - an underlying stop;
  - a delta target;
  - a re-entry at cost;
  - each control removing the guard.

## Task 4 (`simlegs`): the Legs tab (PRJ-22, SIM-39)

A tab named **Legs** between Payoff and Greeks (`ui/src/simulator/AnalysisSide.tsx`'s tab list), in the current design and theme (UI-2, no `px`, UI-1).

- **For each open or closed leg:**
  - its name;
  - the stop, the target, trailing (steps, timed start, lock and trail) and re-entry, each with a unit chooser: % of premium, premium points, underlying points or delta, with delta for stop and target only;
  - Save and Clear buttons.
- **The leg's live state:** the stop now, the target, distances in the chosen unit, re-entries left, and the list of rule exits and re-entries with their reasons.
- **On candle days, every level shows two readings side by side:** "High/low, worst first: hit at 10:42" (the one acted on) and "Close: not hit".
- **One fixed explanation line,** for example: "Minute candles keep only open, high, low and close, so a price can cross a level inside the minute and be back by its close. The simulator acts on the high and low, the adverse one first, the safer reading; the close shows what a close-only rule would have done."
- **No leg:** the tab says so, pointing to the Option Chain as the Payoff tab does.
- **Tests:** Vitest for the form, the units and the two readings, and a journey that sets a stop on a placed leg and sees the exit after Play.

## Task 5 (`simlegs`): the docs and the close

- `docs/manual/simulator.md`: the Legs tab.
- `docs/plans/next/http-api.md`: the routes.
- `docs/plans/next/dashboard.md`: the tab.
- `docs/engine/next/strategy-spec.md` §5: task 2.
- Every journey passes under `tools/ci/local.sh --e2e`.

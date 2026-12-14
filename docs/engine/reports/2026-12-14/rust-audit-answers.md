# Answers to the Rust audit's questions (rows 244 to 248)

The answers to the questions from the Duet Rust audit (review only, `claude/strategy-space-work` at `9b4fd5d`, paths under `crates/ssp-core/src`), from the operator with the local session on 2026-12-14.
- **The operator answered every row.**
- **Rules:**
  - SPEC-27, SPEC-28, SIM-29 and PRJ-19 are new.
  - ENG-9 and PRJ-11 stand, and row 247 changes no rule (rule 7).
- **The work:** the board's row 48, after rows 45 and 47 land. Row 246 decides the freeze-table fix (C2).
- **The next question row is 249.**

## The rows

- **Row 244: add a trading-session DTE (the operator; SPEC-27, new; ENG-9 stands).**
  - A session DTE is the trading sessions left to the expiry, counted from the holiday table. Filters and conditions can use it.
  - Calendar DTE (ENG-9) stays for IV and Greeks.
  - Each strategy chooses which DTE it uses. Stored runs stay on calendar DTE, so their results don't change.
  - **The operator's example:** when Tuesday's expiry moves to Monday because of a holiday, Monday is session DTE 0 and Friday is session DTE 1.
  - A day whose sessions the holiday table doesn't cover reads its session DTE unknown, naming the missing year (as SPEC-22 does for `realised_vol`).
- **Row 245: compare with the last fully known pair (the operator; SPEC-28, new).**
  - A cross fires at the first fully known second after a gap if the two sides swapped since the last second where both were known, within the same session.
  - Nothing is filled in (rule 5): only two real observations are compared.
  - **Each fired cross carries its gap length.**
  - **The run report flags the days with long gaps:** it lists the days on which a cross fired across a gap, with each day's longest such gap, sorted longest first.
  - No threshold is invented for "long" (rule 7): the lengths themselves are shown.
  - The spec's crossing text (`expr/op.rs`, the strategy spec's crossing section) changes with it.
- **Row 246: split, and charge per slice (the operator; SIM-29, new; decides C2's freeze-table fix).**
  - An order above the exchange's freeze quantity fills as now, at the same touch.
  - For brokerage it counts as `ceil(quantity / freeze quantity)` orders, as a broker's auto-slicing does (₹20 each on a per-order plan such as Dhan's F&O).
  - The fill says how many slices it was charged as.
  - A contract with no freeze quantity in force for the day is charged as one order. Its brokerage is marked a floor ("at least"), as ANA-28 marks a margin, and the fill says its freeze quantity is unknown (rule 5).
- **Row 247: no default plan (the operator; rule 7).**
  - A new run has no brokerage plan until the user picks one. Without one, its net P&L reads "excl. brokerage", as now.
  - Run setup keeps what the user last left on it (D21), which is the user's own choice, not an invented default.
- **Row 248: keep PRJ-11, and offer charges as an option (the operator; PRJ-19, new).**
  - The manual book still fills at the last traded price of the second, with no delay and no slippage (PRJ-11).
  - It can show charges (STT, the exchange's, SEBI's, stamp duty, GST and a chosen brokerage plan, from the same tables a run reads), off until turned on, so its P&L can read net of costs.

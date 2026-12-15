# Answers to row 48's questions (rows 249 to 275)

The answers to the questions the Rust audit's fix round met ([row-48-questions.md](../2026-12-14/row-48-questions.md), rows 249 to 274) and to row 275 from the [round-10 review](round-10-review.md#q275), from the operator with the local session on 2026-12-15.
- **The operator answered every row,** in four batches, each "as picked" but for the changes named below.
- **Rules:** SPEC-29, SPEC-30, SPEC-31, SIM-30, SIM-31, SIM-32, SIM-33, PRJ-20 and UI-21 are new. Every other row keeps its "meanwhile" as built, which is now the answer.
- **The work:** the board's row 50 (tally E8 T5), after row 49. It unparks the audit's item 5 (Q249).
- **The next question row is 276.**

## ATM and charges

- **Row 249: ATM off the strike axis (SPEC-29, new).**
  - While the spot is inside the listed strikes, ATM is the nearest listed strike, as now.
  - When the spot lies beyond the outermost listed strike by more than half the gap between the two outermost strikes on that side, ATM is unknown: nothing enters on it, and the reason is named.
  - This is the audit's item 5. The 19 fixtures whose spot sits off their short strike axes are reworked with it.
- **Row 250: freeze quantities from NSE's contract file (SIM-30, new).**
  - The lot import fills `freeze_quantities` day by day from the NSE F&O contract file it already reads. On 2026-12-14 its `MaxTradQty` read NIFTY 1,801, BANKNIFTY 601, FINNIFTY 1,201 and MIDCPNIFTY 2,801 (`/srv/data/STRATEGY_SPACE/span/nse/2026-12-14/`).
  - Whether the freeze quantity is `MaxTradQty` or one less is settled from NSE's freeze circular and written down with the source.
  - A row entered by hand on Admin → Freeze quantities still stands.
- **Row 251: the floor label.** As built. With row 250, it shows only on fills no freeze row covers.
- **Row 252: one order in the manual book.** As built: one instrument, side and price in one second is one order before slicing.
- **Row 253: tied charge rows on `beonedge`.** As built. The test stack's copy of the live admin tables has 80 charge rows and no ties (checked 2026-12-15), so there is nothing to clean.
- **Row 275: an equity leg's brokerage (SIM-30).** The cash market has no freeze quantity, so an equity leg counts as one order and its brokerage is not marked a floor.

## Entries and risk

- **Row 254: a leg with no price.** As built: no age cap; its price stays unknown and the overall rules wait. A last known price under a cap would be a forward fill (rule 5).
- **Row 255: a breakout's contract feed (SPEC-30, new).** A breakout or condition reading an option contract's LTP reads it unknown while the contract's day volume is 0, as the strike rules do.
- **Row 256: a premium rule under `mid`.** As built: `ltp` passes over an untraded strike, `mid` keeps it.
- **Row 257: a missing frame at the entry.** As built: the frame is skipped and the next tried. Older runs of such days differ from a rerun.
- **Row 258: what a hedge is.** As built: a leg of `legs` bought in the same entry as a sold leg (in the same side with `condition_sides`); a lazy leg never is.
- **Row 259: an entry cancelled for an unfilled leg (SPEC-30).**
  - The filled legs it closes exit with the reason `entry_cancelled`, not the ordinary close.
  - The cancelled entry counts toward `max_entries`.
  - Later entries may still open, within `max_entries`.
- **Row 260: a stale decision frame (SIM-31, new).**
  - Measured first: on all 426 trusted chain days on `beonedge` (2026-07-23 to 2026-12-14), the chain and the INDICES_FnO file stop and restart at the same seconds, so no decision read a frame older than 5 s, either way. The long gaps were 141 s on 2026-09-23, 80 s on 2026-11-02 and 51 minutes on 2026-11-05 from 10:22:55, each in all six underlyings at once.
  - The operator chose the recommendation and the guard both: on per-second runs a decision frame older than 5 s reads unknown and the decision waits; each held decision is counted and named. On today's archive it changes no result.
  - The study: `.temp/studies/q260-gaps/README.md`.
- **Row 261: a priced exit not yet filled (SIM-32, new).**
  - The expiry rule is confirmed: a pending exit fills at its decision touch before settlement.
  - A position whose priced exit has not filled stays in the overall MTM, at its mark, until the exit fills.

## Session DTE and crossings

- **Rows 262 and 263: DTE follows the strategy's basis (SPEC-31, new).**
  - Under `dte_basis` session, a positional `entry_dte` and `exit_dte` and the days' and trades' DTE columns count sessions; the days table labels its column "Session DTE".
  - IV and Greeks stay on calendar DTE (SPEC-27).
- **Row 264: what a session is (SPEC-31, changed by the operator).**
  - A full trading session counts as a trading day on any weekday, a Saturday or a Sunday included (such as the Budget session of Saturday 2025-02-01).
  - A special session that is not full, such as Muhurat, does not count.
  - Full weekend sessions are entered as rows beside the holidays, never guessed (rule 7). A year whose sessions are not entered keeps reading its session DTE unknown, as SPEC-27 says.
- **Row 265: the weekend warning.** As built: `W_DTE_NO_SESSION` comes from the catalogue check only.
- **Row 266: where `crosses_after_gaps` shows (UI-21, new).** Both: the Days tab marks each such day with its longest gap, and a one-line note on the result points there.

## Fills

- **Row 267: fills above the displayed size.** As built: shown, with no penalty. The chain holds only the best bid and ask with their sizes, so any penalty would be invented (rule 7).
- **Row 268: a candle stop's slippage.** As built: `slippage_paise` stays the one figure.
- **Row 269: the candle path (SIM-33, new).** Adverse first, per leg, replaces `colour`: a sold leg meets its bar's high before its low, a bought leg its low before its high. It never reads the close, so it has no look-ahead. simulator.md §2 changes with it.
- **Row 270: an outlier band.** As built: no band. A wide quote is what a market order meets.
- **Row 271: percentage slippage and the tick (SIM-33).** A fill moved by the percentage lands on the contract's tick, a purchase rounded up and a sale down, as candle fills already are, and both roundings are recorded.

## The manual book

- **Row 272: a manual fill's price age (PRJ-20, new).** An order whose price is more than 5 s old is warned about, never refused.
- **Row 273: an import's later times (PRJ-20).**
  - A leg timed after the replay's second is still refused (`after_replay`).
  - An import replaces the whole book (`ManualBook::replaced`), so it clears the order keys already used.
- **Row 274: export after a seek back.** As built: every leg, since the export is the book's record.

## The operator's live case (UI-21)

- **The case:** on Thursday 2026-11-05, a SENSEX expiry day, SENSEX opened 2.08% up (77,301.40 to 78,910.94). On the per-second chain the ATM was mostly 78,700 from 09:15:02. Its put traded from 09:15:05 but showed OI 0 until 09:16:17, the first OI update after the open, when the call's OI jumped too. The live system's time gate did not trade; the backtest waits for OI (SIM-10) and entered.
- **Both behaviours are built,** as one setting per strategy, `unfilled_entry_cancel_seconds` (RA-E3; builder: Execution, More options):
  - left empty, an entry waits for OI and a touch with no time limit, up to the close (SIM-10);
  - with a number, it is a strict time gate: if any leg has not filled that many seconds after the entry's decision, the entry is cancelled and its filled legs are closed.
- **The operator's answer:** no change to the feature. The builder explains the behaviour where the setting sits, in those words: what empty does, what a number does, and that the filled legs are closed.

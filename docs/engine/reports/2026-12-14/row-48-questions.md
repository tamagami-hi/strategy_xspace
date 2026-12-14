# Row 48's questions (rows 249 to 274)

The questions the Rust audit's fix round (board row 48, tally E8: the audit's fixes from its Doc and the answers to rows 244 to 248 in [rust-audit-answers.md](rust-audit-answers.md)) met, for the operator and the local session. Each row says what the build does meanwhile; none is decided in code (rule 18). The next row is 275.

## Not built
- **Q249: ATM off the strike axis (the audit's item 5).** ATM is the listed strike nearest the spot. The audit asks that a spot far from every listed strike give no ATM, or ATM within a tolerance. Doing it changes the 19 fixtures written by tickvault's codec, whose spot sits off their short strike axes, so it waits for the answer: no ATM past how far, or a tolerance of how much? Meanwhile: the nearest listed strike, as before.

## Charges (RA-C2, rows 246 and 247)
- **Q250: where the freeze quantities come from.** Migration 0019 adds `freeze_quantities`, entered on Admin → Freeze quantities; nothing fills it, so every run with a plan charges brokerage as one order per fill and says "brokerage at least: no freeze quantity in force", and its net "at most". Should the lot import fill it from NSE's contract file (it lists the freeze quantity beside the lot size)? Meanwhile: empty until entered by hand.
- **Q251: the floor label everywhere.** Until a freeze row is in force, every run, sweep trial, adjustment and replay with a plan shows the floor words, and an adjustment of a run made before this round shows them too, since it is charged again. Is that the wording wanted, or should a run with no fill above any freeze quantity drop it? Meanwhile: shown whenever no row is in force for a charged fill.
- **Q252: one order per what, in the manual book.** A fill is charged ceil(qty / freeze) orders. The manual book's charges (PRJ-19) count its legs' entries and exits of one instrument, side and price in one second as one order before slicing. Is that the grouping wanted? Meanwhile: as described.
- **Q253: tied charge rows on `beonedge`.** Migration 0020 refuses a new charge row in force from the same date as another of its group and side, and `tables::in_force` reads a tie already stored as unknown, named on Admin → Charges. Rows already tied on `beonedge` show there once deployed; cleaning them is the operator's. Meanwhile: unknown on those fills, named.

## Entries and risk (RA-E1 to RA-E9)
- **Q254: marking a leg with no price.** RA-E1/E5: an untraded leg's LTP is unknown to stops and marks, and the overall rules wait (`overall_risk_suspended`, then `overall_risk_resumed`). The audit's other half, marking it at its last known price under an age cap, needs a cap nobody has chosen. Which age? Meanwhile: unknown, and the rules wait.
- **Q255: a breakout's contract feed.** Should a breakout reading an option contract's LTP also treat an untraded LTP (day volume 0) as unknown, as the strike rules now do? Meanwhile: read as before.
- **Q256: a premium rule under `mid`.** RA-E2 passes over an untraded strike (volume 0) under `ltp` but keeps it under `mid`, since the bid and ask are the second's own and the simulator fills it when it has OI and a touch. Keep the split? Meanwhile: as described.
- **Q257: a missing frame at the entry now trades.** RA-E6: a frame with spot 0 or an ATM LTP of 0 inside the entry window is skipped and the next tried, so days that were skipped now trade (fixture 2026-10-20 enters at 09:20:01). Older runs of such days differ from a rerun. Is that change accepted? Meanwhile: built.
- **Q258: what a hedge is.** No plan defines one, so `spec::hedge` does: a leg of `legs` bought in the same entry as a sold leg (in the same side with `condition_sides`); a lazy leg never is. RA-E7 keeps a hedge chosen by premium strictly out of the money, and RA-E3 warns `W_SKIP_LEG_HEDGE` when such a document skips an unresolved leg. Is the definition right? Meanwhile: as described.
- **Q259: an entry cancelled for an unfilled leg.** RA-E3's `unfilled_entry_cancel_seconds` closes the legs that filled. Should the exit get its own reason (the day's `entry_cancelled` event and the withdrawn order's `order_withdrawn` say why, but the trade's exit reason is the ordinary close), and should a cancellation count toward `max_entries` or block later entries that day? Meanwhile: the ordinary reason, it counts as an entry, and later entries may still open.
- **Q260: a stale decision frame in a capture gap.** During a capture gap the decision reads the latest frame, however old. Should a decision refuse a frame older than some age? Meanwhile: no age limit.
- **Q261: a priced exit not yet filled.** RA-E8: on a day that carries nothing, a priced but unapplied exit or entry at the close is treated as unfilled; at expiry a pending exit fills at its decision touch before settlement. Confirm the expiry rule, and should a pending priced exit be valued in the overall MTM while it waits? Meanwhile: as described, and not valued.

## Session DTE (row 244, SPEC-27)
- **Q262: positional DTE.** `dte_basis` drives the in-run DTE filter and the expression's `dte`; a positional `entry_dte` and `exit_dte`, IV, Greeks and the days' and trades' DTE columns stay calendar. Should the positional ones follow `dte_basis`? Meanwhile: calendar.
- **Q263: the days route's DTE.** The run's days table and its DTE column and filter on the result page still read calendar DTE; the view's DTE filter reads `session_dte` from run.json. Should the days table show the session count for a session run? Meanwhile: calendar.
- **Q264: a Muhurat session.** Is a special session (Muhurat) a trading session for the count? Meanwhile: the count takes every weekday the holiday table does not list, so a weekend special session is not counted and a weekday one is.
- **Q265: the weekend warning.** `W_DTE_NO_SESSION` now comes only from the catalogue check (save, check and every run), counting each expiry the archive holds; `validate(text)` alone no longer gives it. Accepted? Meanwhile: built.

## Crossings over a gap (row 245, SPEC-28)
- **Q266: where `crosses_after_gaps` shows.** run.json lists the days on which a cross fired across an unknown sample, with each day's longest gap; the result page does not show it yet, and every fired cross is a `cross_fired` event ("A crossing fired"). Where should the page show it (Days tab, a note on the result, both)? Meanwhile: in run.json and the events only.

## Fills (RA-C1, RA-C4 to RA-C6)
- **Q267: fills above the displayed size.** RA-C1 shows the share of fills past the displayed size. Should such a fill also pay a penalty, and how much? Meanwhile: shown only.
- **Q268: a candle stop's slippage.** RA-C4 shows how far a candle stop's bar went past the fill. How should a candle stop's slippage be calibrated from per-second fills? Meanwhile: `slippage_paise` stays the one figure.
- **Q269: the candle path.** RA-C5: `colour`'s path order looks at the bar's close. What replaces it: a fixed low first, a fixed high first, an order seeded per minute, or both fixed orders run as sensitivity? Meanwhile: `colour`, its look-ahead named in simulator.md §2.
- **Q270: an outlier band.** RA-C6 refuses a crossed touch and counts it. Should a touch far from the LTP (the audit's ₹40 ask on a ₹5 wing) also be refused, and inside what band? Meanwhile: no band.
- **Q271: percentage slippage and the tick.** Should a fill moved by the percentage slippage land on the tick, and should a buy's tick rounding be recorded as a sale's floor is? Meanwhile: unrounded, and only a sale's floor recorded.

## The manual book (RA-R1, RA-R2, PRJ-19)
- **Q272: a manual fill's price age.** A manual order now answers `price_age_seconds`, and the page names it. Should an order refuse, or warn, past some age, and which? Meanwhile: named, never refused.
- **Q273: an import's later times.** An imported leg with a time after the replay's second is refused (`after_replay`); the operator moves the replay there first. Should the check wait for the replay to reach each time instead? And should an import clear the order keys already used? Meanwhile: refused, and the keys are kept.
- **Q274: export after a seek back.** After a seek back the book hides later legs, but its export keeps every leg, since it is the book's record. Should the export hold only the legs up to the replay's second? Meanwhile: every leg.

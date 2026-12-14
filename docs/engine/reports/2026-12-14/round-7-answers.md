# Answers to round 7's questions (rows 236 to 243), and the local review of the analytics round

The answers to `round-7-questions.md` (the Python analytics of the second review of 2026-12-14, R7-R1 to R7-A6), from the local session with the operator on 2026-12-14. Locally this round is landed as round 8, after row 44's round 7.
- **The operator's own answer:** Q243.
- **The local session's answers:** every other row, from the records and the code on `round8`.
- **Rules:**
  - ANA-42 is new (Q243).
  - The other rows change no rule. They apply PY-2, ANA-12, rule 5, rule 6, rule 7, rule 9 and D41.
- **The work:** the fixes L1 to L8 at the end, the board's row 46. The next question row is 244.

## The rows

### Fixes (R7-F1 to R7-F4)
- **Q236: yes (PY-2, ANA-12, rule 9).**
  - `fills.parquet` is a file Rust writes for every run, so reading it is reading the run's stored results, as PY-2 means.
  - `fills` is optional in `job.json`: a job written before it, or a run without the file, leaves the targeted P&L unknown with its reason.
- **Q237: keep the common divisor.** Rounding each leg on its own lots would change the strategy's ratio between legs. The common divisor keeps every leg whole and in ratio.
- **Q238: keep it as built, and say so.**
  - A swept level fills at the level, with the view's slippage percentage on the closing value.
  - The result says that a run's own exits fill a second later at the touch, so a swept stop reads at best as good as the run's (rule 5: the basis is named).
  - No engine change for it: the engine is frozen, and a stored touch for every swept level of every position would be a market read per level.
- **Q239: one rule, the view's kept days.**
  - Both split the view's kept days by date, an odd count's middle day starting the second half.
  - A figure over positions puts each position in the half of its entry day. A half with fewer than 5 known positions is unknown (Q242).

### Additions (R7-A1 to R7-A6)
- **Q240: nothing to decide (D41).**
  - Every run queues its base view's margin wherever `SSP_SPAN_DIR` is set.
  - A stack without it has no margin, and the Scorecard says so in a line. No refusal and no warning beyond that line.
- **Q241: keep 20 and 60 sessions (rule 10, the builder's choice, recorded).**
  - About a month and a quarter of sessions.
  - Fewer than 20 sessions write no table, and say so.
- **Q242: keep the buckets and the threshold (rule 10, recorded).**
- **Q243: holding on keeps the stopped leg too (the operator; ANA-42, new).**
  - An adjustment is scored against holding on: the original position held to its own exit, with no stop and no added leg.
  - The stopped leg's prices after its stop come from a market read, as the attribution's do (ANA-12: worked out from the market data already kept, nothing stored).
  - Until it is built, the item is labelled "the added legs' net P&L", not "added over holding on" (L1).

## The local review's findings (the fixes)

Tests first, each with its failing control (rule 12).

- **L1 (Q243, R7-A6).**
  - `python/ssp_worker/analyses/decisions/triggers.py:38-45, 95`: `adjustment_net_pnl` sums only the added legs' net P&L.
  - Label it so now. Then build ANA-42's counterfactual: a market read gives the stopped leg's prices after its stop, held to its own exit.
  - **Test:** a stop at −2R that opens a leg making +0.5R reads −1.5R against holding on when the stopped leg would have recovered.
- **L2 (R7-F1, rule 6).** `python/ssp_worker/trading_clock.py:72-87`: the session share is measured over the whole market table, including the nights after the hold.
  - So `iv_minus_realised`, ranked against earlier positions in `analyses/decisions/described.py:72-82`, reads later data.
  - **Fix:** measure the share from the nights before the entry only.
  - Name the right cause when there is no closed-day list (lines 72-74 say "0 nights").
  - Count a night after a close earlier than the entry (line 108; dead today).
- **L3 (R7-A2).** `python/ssp_worker/analyses/margin_ratios.py:45-52`: the Calmar on the peak margin is the view's Calmar, because the peak cancels. Drop it (do each thing once).
  - The Sharpe on the peak margin stays. Its method text names the rate deducted.
- **L4 (R7-A3, rule 6).** `python/ssp_worker/edge_windows.py:69-84`: a window at session `end` counts positions entered by `end`, but a BTST or positional position's net is known only at its exit.
  - **Fix:** count a position in the window of its exit day.
- **L5 (R7-F3).** `python/ssp_worker/analyses/decisions/exits_sweep.py:135-142`: when no level fires, every total is 0 and the tightest level is marked best.
  - **Fix:** say "no level fired" instead, and pick nothing for the split half.
- **L6 (R7-F4).** `python/ssp_worker/analyses/conditioning.py:83-96`: lots are taken from the P&L day's fills, so an overnight position's later days have none and the whole targeted item goes unknown.
  - **Fix:** take each position's lots from its own entry fills.
  - The method text says the scaling also scales charges linearly.
- **L7 (rule 14).** `ui/src/results/analysisLabels.ts` is 403 lines. Split it under 400.
- **L8.** `docs/engine/next/analytics-plan.md` and the worker manual follow L1 to L6.

# Round 4: the choices made and the questions left (2026-12-11)

Round 4 of the cloud branch `claude/strategy-space-work` made these choices where the plan or the review left one open. Each is built as written below and waits for the operator's answer; none is decided in the records. They are numbered from row 121 so that the board can take them as they are.

## The simulator page (E3 T4, E3 T5)

- **Q121.** −1d, +1d and the date select open that day at the same time of day, and ask first when the book holds a leg. Right?
- **Q122.** A day's change is measured from its first spot, since no previous close is read. Right?
- **Q123.** A candle day's future shows "priced when ordered", having no series. Right?
- **Q124.** One expiry tab, since a day's chain holds one expiry. Right?
- **Q125.** The Greeks show per lot unless the lot-size switch is ticked. Right?
- **Q126.** The book's MTM line holds the seconds watched since the day opened, cut back on a seek back. Right?
- **Q127.** Activity lists fills and exits only; a refused order is not listed. Right?

## The Fibonacci ladder (E5 T1)

- **Q128.** All seven ladder lines share one colour (the EMAs dotted, the ladder solid). Should they be graded?
- **Q129.** The ×1.00 note shows in the menu always. Keep it?
- **Q130.** The ladder line has no price-axis label, so D32's axis keeps its width. Should it show one?

## CI (review 2026-12-11)

- **Q131.** The images are built by path filter, not with a GitHub Actions cache: a change that breaks only an image is caught on `main`, not on the pull request. Acceptable?
- **Q132.** The path filters apply on `main` too, so a docs-only push skips the test jobs. Should every job run on `main`?
- **Q133.** A pushed branch other than `main` no longer runs CI on GitHub (the review's trigger change); the local session runs `tools/ci/local.sh` instead. Right?
- **Q134.** `tools/ci/local.sh` does not refuse to run during market hours; the runner notes say not to. Enforce it in the script?
- **Q135.** On a self-hosted runner Playwright's system libraries are installed once by hand, since its `install-deps` (sudo) runs only on GitHub's runners. Right?
- **Q136.** REL-2 in the decisions still says CI runs on every push; the records need the operator's update.

## The analyses dropped (review 2026-12-11)

- **Q137.** `hmmlearn` and `ruptures` are no longer imported, and `statsmodels` only for CUSUM. Drop them from `pyproject.toml` and `uv.lock`?
- **Q138.** The empirical Kelly went with the rest of sizing, so no sizing analysis is left. Right?
- **Q139.** Loss follows loss counts traded days only; a day with no trade or removed is skipped, and a flat traded day is neither a loss nor a win. Right?
- **Q140.** Breaks (BOCPD alone) now needs more than 20 days, BOCPD's own floor, where PELT set 11. Right?
- **Q141.** The `regimes` kind is `conditional` and `breaks`; `conditioning` (the GARCH tercile) is grouped under Regimes in the page but not in the kind. Add it?
- **Q142.** Seeded SPA and MCS values change for the same seed, since the reality check no longer draws first. Acceptable?
- **Q143.** The headline metrics cannot be read from `metrics.json` in the worker: the analysis job folder has no copy of it. Should `ssp-app` put `metrics.json` in the job folder?

## The analyses fixed (review 2026-12-11)

- **Q144.** A position's credit is the net premium of its opening fills, re-entries included; a debit or zero credit leaves its MAE and MFE share unknown. Right?
- **Q145.** A session's variance is taken as spread evenly over its hours, and a day's hours are used only where NSE's and BSE's agree. Right?
- **Q146.** The run's variance premium is the summed premium over the summed years held, so a long hold weighs as its length. Right?
- **Q147.** Rank buckets are fixed quarters of the rank (0–0.25 and so on), not quantiles of the run's positions. Right?
- **Q148.** The intervals treat positions as independent, though positions of one day are not. Acceptable for now?
- **Q149.** Greek attribution in every run needs an `ssp-app` change (an attribution job queued like `queue_margin`), so it stays asked-for. Build it?

## The analyses added (review 2026-12-11)

- **Q150.** Entry times in 5-minute buckets, and a sample under 30 positions called small. Right?
- **Q151.** IV percentile in quarters against a trailing 120 sessions, at least 20. Right?
- **Q152.** A stop grid of 10 to 300% and a target grid of 10 to 100% of the credit. Right?
- **Q153.** The cost sensitivity moves the fill prices as the Rust adjustment does but keeps the view's charges; recomputing charges needs the charge tables. Should it?
- **Q154.** The average straddle MTM path by minute needs `equity.parquet`, which the analysis child may not open, so it reads unknown. Allow the child to read it?
- **Q155.** No file marks event days, so P&L by event day reads unknown. Where should event days come from?
- **Q156.** The `margin` kind now runs `tail` beside `margin`, since margin is read only there. Right?
- **Q157.** The walk-forward efficiency is marked "a note, not a headline" when the shortest out-of-sample window has under 60 sessions. Right line?
- **Q158.** P&L by IV percentile (new) and P&L by volatility rank (fixed) overlap. Keep both, or one?

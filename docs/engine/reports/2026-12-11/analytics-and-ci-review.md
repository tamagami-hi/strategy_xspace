# Strategy space: analytics and CI review

The operator's copy of the review another session wrote in his Google Drive ("Strategy space: analytics and CI review (Dec 11 2026)"), committed as he asked on 2026-12-11 so that his local session can check it against the server. The text is the review's own, unchanged; what was built from it is in the commits that cite it.

Repo tamagami-hi/strategy_xspace, main at c99fe38. Read-only review, December 11 2026. Draft for discussion; the repo copy follows after we go through it.

## Verdict

About a third of the Python analytics report helps refine the short straddle. The rest either repeats numbers the Rust engine already puts in metrics.json, or runs textbook tests that cannot say anything useful on about 70 trusted per-second sessions (roughly 14 per DTE bucket per underlying). Two items actively mislead: the Wilcoxon and win-rate tests call almost any premium-selling run significant, and the variance premium is skewed by weekday. The biggest gap is that nothing shows P&L per position by entry time, DTE or IV regime, or MAE as a share of credit, which is what would set stops, targets and filters.

The CI is thorough, but it is built for GitHub's hosted runners and is too expensive to run on every push. The current failures are a billing stop, not expired users: GitHub refuses to start the jobs because of a failed payment or the spending limit.

Code paths below are under python/ssp_worker/analyses/ unless stated.

## Keep

- Equity, underwater, calendar and monthly charts (charts.py): the basic picture of the run.
- Stationary bootstrap with BCa intervals (bootstrap.py): sound method. Keep the intervals on net P&L, max drawdown, ES and Sharpe; trim the other 15 or so metrics.
- Greek P&L attribution (attribution.py): theta earned against gamma paid is the core of this edge. Make it part of every run instead of opt-in.
- DTE by weekday heatmap (charts.py).
- Tables by Rust regime label (conditional.py): the labels are causal, which is right. Add the number of days and a confidence interval per cell.
- P&L by GARCH forecast tercile (conditioning.py): a usable test of a volatility filter.
- Rolling 20-session mean and volatility, CUSUM (stability.py): shows when the edge drifts.
- Causal change-point detection, BOCPD (breaks.py).
- Walk-forward stitched out-of-sample equity, parameters per window, PBO and Hansen SPA (walk_forward.py, pbo.py, snooped.py): the sweep checks that matter.

## Fix

- MAE and MFE (charts.py:197): compute reads legs, not positions, so each leg of a straddle shows as its own trade. Use positions, and scale MAE and MFE by the credit received.
- Variance premium and IV minus realised vol (options.py:121-140): IV is annualised on 365 calendar days (Rust greeks.rs) while realised vol uses trading sessions. In a check with a fairly priced 12% IV, this shows a premium of about +31% of IV squared on a weekday night and about -105% over a weekend when there is none, so it invents a DTE pattern. For DTE0 the IV runs to the 15:30 expiry while the realised leg runs to the next open. Match the basis and the holding horizon, and compute it per trade: implied variance over the hold against realised_var_1s over the hold.
- IV rank and VIX rank (options.py:143-168): only the last day's value is reported. Turn it into a P&L-by-rank-bucket table.
- Cost waterfall (charts.py): the measured spread slippage is not shown as its own step.
- Time-of-day and leg breakdowns (charts.py): sums only. Show mean P&L per position with the count and an interval.
- Monte Carlo of trades and the sizing ruin curve (montecarlo.py:70, sizing.py:108-115): iid resampling hides the clustering of losing days, and Rust already computes mc_max_drawdown and the loss streak. Use a block bootstrap of days and tie ruin to margin, or drop it.
- Walk-forward efficiency ratio (walk_forward.py): it already warns that the ratio is unstable; do not show it as a headline number on short windows.

## Drop

- Wilcoxon signed-rank and win-rate binomial (sign_tests.py:60-109): on a zero-edge run shaped like a premium seller's (+1 on 90% of days, -9 on 10%, 63 days) they reported significance in 99.6% and 100% of 2,000 simulations.
- Sign-flip permutation test (permutation.py): its own text admits a 12% false-alarm rate at a nominal 5% on this shape. The bootstrap covers it.
- Shapiro-Wilk and Anderson-Darling normality tests (distribution.py): option-selling P&L is never normal; keep the histogram only.
- ADF and KPSS (stability.py:45): a unit-root test on daily P&L answers no trading question.
- Ljung-Box, ACF and PACF of daily P&L (dependence.py): replace with one check, whether a losing day tends to follow a losing day.
- ARCH-LM, McLeod-Li, GARCH persistence, HAR-RV correlation (clustering.py, conditioning.py): diagnostics with no decision attached.
- Markov switching and HMM regimes (regimes.py): they need 60 or more returns and are barely estimable on 70 days. Revisit on longer history.
- PELT and Binseg change points (breaks.py): hindsight only; the causal BOCPD stays.
- Discrete Kelly, continuous Kelly and optimal f (sizing.py): far too noisy on this sample, and they ignore margin.
- White's Reality Check, StepM and the best-two Sharpe test (snooped.py, best_two.py): SPA already covers the question; the best-two test admits low power.
- Repeats of Rust metrics (headline.py): Sharpe, Sortino, Calmar, PSR, min TRL, VaR and ES are already in metrics.json. Read them from there.

## Missing analytics, each tied to a decision

- P&L per position by entry time (09:20, 09:30, 10:00 and so on): sets the entry window.
- DTE0 against DTE1, per underlying: whether to run both or one.
- P&L by IV percentile and by the corrected IV minus RV bucket: the no-trade filter.
- P&L by day type (gap size, trend against range, event days): when to skip or size down.
- MAE and MFE as a percentage of credit, with a stop-level sweep curve: where to put the stop and the profit target.
- Distribution of premium captured, and the average straddle MTM path by minute: when an early exit pays.
- Adjustment and re-entry triggers: how often each fires and what it earns after costs: whether each adjustment is worth keeping.
- Cost sensitivity, P&L at 0, 0.5, 1 and 2% slippage: how much edge survives real fills.
- Tail table: worst five days with their regime, and the worst intraday MTM against margin: the sizing limit.
- Return on SPAN margin: the figure the partners care about.
- Parameter plateau map in walk-forward: whether the chosen wing width and stop sit on a flat area or a spike.

Caveat across all of it: trusted per-second data starts around September 1 2026, so most of these will carry wide intervals for now. The Fyers candles (October 2024 to February 2026) could carry the regime and IV-bucket work over a longer history.

## CI review (.github/workflows/ci.yml)

Verdict: good coverage of what matters, but costly and tied to GitHub's hosted runners. It needs a few changes before it suits a local or self-hosted setup.

### Why the runs fail

Every run since November 24 fails within three seconds with no step started. GitHub's own message on the jobs says they were not started because recent account payments failed or the spending limit needs raising. The last successful run (November 24) billed about 98 job-minutes: Rust 38, end to end 20, feed image 14, app image 12, dashboard 7, Python 4, worker image 2, release 1. November had 42 runs, roughly 4,000 minutes, against the 2,000 minutes a free account includes for private repos. Raising the spending limit or a paid plan fixes it at once; the changes below cut the cost.

### What runs on every push

- The workflow triggers on push to every branch and on pull_request, so a branch with an open PR runs twice. There is no concurrency group to cancel a superseded run, no path filters and no job timeouts.
- Rust compiles about four times per push: cargo test, then cargo clean and an instrumented rebuild for llvm-cov (which runs the tests again), ssp-app again in the end-to-end job, and again inside the app and feed Dockerfiles, which have no build cache.
- Playwright installs Chromium with system packages on every run.

### Running it locally or on a self-hosted runner

- No secrets are used, which is good, and every step is a plain command, so it can be reproduced by a script.
- The "Free the disk" step in the Rust job runs sudo rm -rf on /usr/share/dotnet, /usr/local/lib/android, /opt/ghc and the CodeQL cache. That only makes sense on GitHub's runner. On a self-hosted runner on your server it would delete system folders with sudo, so it must be removed or limited to GitHub-hosted runners before any self-hosted use.
- act can run it, but poorly: service containers, Docker builds inside the images job, and the sudo step all need special handling. A plain script is a better fit for your local session.
- A single self-hosted runner runs one job at a time, so the eight jobs would take well over an hour in series. Your server runs the live stack, so builds would compete with it for CPU and disk.
- Disk: an instrumented llvm-cov build roughly doubles the Rust target folder. Docker images and the Playwright browser add more.

### Changes to make

- Trigger on push to main and on pull requests only, add a concurrency group with cancel-in-progress, path filters per job, and timeout-minutes on each job.
- Remove the sudo disk-clearing step, or run it only when the runner is GitHub-hosted.
- Build Rust once for tests: let cargo llvm-cov run the test suite and drop the separate cargo test step.
- Add a local CI script (for example tools/ci/local.sh) that runs the same checks in order, with Postgres from a container, so the local session and GitHub run the same thing.
- Add a Docker build cache for the app and feed images, or build the images only on main.
- Cache the Playwright browser.
- If you use a self-hosted runner: a dedicated non-root user, a separate machine or strict CPU and memory limits away from the live trading stack, no runs during market hours, and a scheduled cleanup of build folders.

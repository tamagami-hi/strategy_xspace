# The dashboard: a plan

**Status: decided 2026-10-29 (STK-4: React, Vite, TypeScript, lightweight-charts and Plotly; PRJ-6: no backtesting while the market is open; ACC-5: sharing; the engine's ENG-2: strategies only in the builder; ENG-5: lazy updates, at most three a second; ENG-8: the admin's risk-free rate; SPEC-1: legs picked on the option chain; SPEC-4: the entry at a time or within a range; ENG-3: the data mode chosen per run; ANA-6: results adjusted without a rerun; VAL-3: the hold-out); the pages, components and libraries below are the planning agent's build choices, revised after the readiness reviews of 2026-10-29, and on 2026-10-30 for the operator's scope (PRJ-9): the underlying picker and the builder's validation read the catalogue of what can be backtested (§5, §7). Built so far: the scaffold (A0, 2026-10-29), and §11's plain forms for users, the risk-free rate, holidays and brokerage plans at `/admin/users`, `/admin/rates`, `/admin/holidays` and `/admin/costs` (A6, 2026-10-31, the `product` track, `63e95f1`); and A7's minimal pages (2026-10-31, the `product` track, `efa76ea` to `5eec747`, with its review's fixes `74169e9` to `19a7c3b`, [the build log](../build-log.md) A7): `/login` and `/change-password`, the market-hours banner, the builder at `/strategies/new` for A5's features with the catalogue's underlying picker, `/strategies`, run setup at `/runs/new`, `/jobs`, and the results at `/runs/:id` with the adjustments panel, its charts drawn as SVG.** It is served by `ssp-app` from `/app/ui/dist` on the same origin as its API (STK-2, STK-6) and talks only to [http-api.md](http-api.md). What each analysis computes is [analytics-plan](../../engine/next/analytics-plan.md); this plan says where it is shown.

## 1. Libraries (build choices)

| Need | Choice | Why |
| --- | --- | --- |
| framework, build | React 19, Vite, TypeScript (strict) | STK-4; the operator's other dashboards |
| routing | **TanStack Router** (code-based routes, typed search parameters) | one family with TanStack Query and Table; the run, sweep and replay pages carry typed query strings ([architecture](architecture.md) §2) |
| server state | **TanStack Query**, and no global client store | every list, result and setting is server state: caching, refetching on job events and pagination come with it. Local state (a form, the replay's view) stays in components (`useReducer`). One library, not two (RULES.md rule 13) |
| forms | React Hook Form with zod schemas | the builder's many nested fields; zod mirrors the server's JSON Schema, and the server's validation stays the authority (`POST /strategies/validate`) |
| types | generated from the server: the builder's JSON Schema (`GET /strategies/schema`) through `json-schema-to-typescript`, the API's DTOs written once in `ui/src/api/types.ts` | one source of truth per contract |
| market charts | TradingView **lightweight-charts** | candles, lines, markers for fills, fast append for the replay |
| analytics charts | **Plotly** (`plotly.js-dist-min` through `react-plotly.js`) | draws the figure specifications the Python worker returns as they are (ANA-3), and the per-run charts built in the browser |
| tables | TanStack Table, virtualised | trade lists of tens of thousands of rows |
| styling | CSS modules with design tokens in `ui/src/styles/tokens.css` (light and dark), no CSS framework | blackbox_trage's rule: new CSS in its own file |
| tests | Vitest + Testing Library; Playwright end to end | as env_home's `ui/tests/` |

There is no code editor: no user writes code (ENG-2). The builder's expression conditions are typed in a plain field that the server validates as you type.

## 2. Rules every page follows

1. **The UI never renders per frame.** No component subscribes to a per-second signal. The replay stream already arrives at most three times a second (ENG-5, [http-api](http-api.md) §7); the client still coalesces: events are written to a ref, and one `requestAnimationFrame` callback applies the latest state and appends the batched chart points. Background runs show progress from the job stream, at most once a second per job ([http-api](http-api.md) §10).
2. **Money is formatted at the edge only.** Payloads carry paise; one `formatRupees` function renders ₹ with Indian digit grouping (₹1,23,456.78). No arithmetic on formatted values.
3. **Every number shows its basis.** A metric tile shows its sample size (trades or days), and a ratio its interval where the server sends one (ANA-2). A metric that needs capital shows "needs capital" when the run has none (ANA-7). A run that used an unverified lot size or charge row shows a banner naming them (SIM-4), and a run with no brokerage plan labels every net figure "excl. brokerage". The slippage percentage unset shows "unset", never 0 (SIM-3). An IV or Greek on a day with no risk-free rate entered shows "no rate entered" (ENG-8).
4. **Absent is shown as absent.** A strike missing at a second is a blank cell, a gap in a series is a break in the line, never a drawn zero (RULES.md rule 5).
5. **What waits says why:** OHLC and hybrid modes are disabled with "no candle data yet" until tickvault writes candles (BAR-4).
6. **Every result names its view.** A results view says which it shows, the base view (the strategy's own filters and slippage percentage) or an adjustment (its slippage percentage, VIX rule and day filters), and a chart whose analysis is not ready says "analysis queued" with when it starts (ANA-6, PY-2).
7. **The market-hours hold is visible** (PRJ-6). While the session is open (`GET /market/status`, refetched every minute and on each job event), the top bar shows "Backtesting resumes at the close, 15:40" (the close in force), and every Start button still works but says the job will wait. If the admin's holiday table is empty, the banner adds that every weekday is held.

## 3. Routes and the component tree

```
/login                         LoginPage
/change-password               ChangePasswordPage
/                              HomePage
/strategies                    StrategyListPage
/strategies/new                StrategyEditorPage (the builder)
/strategies/:id[/v/:version]   StrategyPage
/runs                          RunListPage
/runs/new?strategy=            RunSetupPage
/runs/:id                      RunResultPage  (tabs: summary, trades, days, breakdowns, analysis, events)
/shared                        SharedWithMePage
/compare?runs=a,b,c            ComparePage
/sweeps/new?strategy=          SweepSetupPage
/sweeps/:id                    SweepResultPage
/analyses/:id                  AnalysisPage
/replay[?date&underlying]      ReplayPage
/jobs                          JobsPage
/admin/{users,usage,jobs,storage,costs,rates,holidays,events,settings,market,audit}   AdminPages
/admin/users/:id               AdminUserWorkPage (the user's strategies and runs, read-only)
```

`AppShell` holds the top bar (user, the job indicator fed by the jobs stream, the market-hours banner, the admin's reminders, sign-out) and the side navigation; `RequireSession` redirects to `/login`; `RequireAdmin` guards `/admin/*`. Source layout:

```
ui/src/
  api/          client.ts (fetch, CSRF header, the error envelope), types.ts, queries/*.ts (TanStack Query hooks), sse.ts
  pages/        one folder per route above; pages/shell/ holds the AppShell, the root route's layout
  builder/      the strategy builder's sections (§5)
  chain/        OptionChainPanel and its cells
  charts/       EquityChart, UnderwaterChart, PriceChart (lightweight-charts), PlotlyFigure, CalendarHeatmap
  replay/       ReplayPage parts: controls, stream reducer, positions
  results/      tiles, trade table, breakdowns, the adjustments panel (§6), sharing
  admin/
  styles/       tokens.css and one file per feature
  format/       rupees, dates (IST), numbers
```

## 4. Login, home, jobs, shared

- **Login:** username and password; the error never says which was wrong; it shows the Google email the request came with ("signed in to Google as …") and, on `identity_mismatch`, says that this account is bound to another email ([accounts-and-access](accounts-and-access.md) §2).
- **Home:** the user's running and queued jobs (with progress, and when held jobs start), the last ten runs with their headline metrics, the runs shared with the user, the strategies edited most recently, a "new run" button.
- **Jobs:** every job of the user with status, progress, its created, started and finished times (`created_ts`, `started_ts`, `finished_ts`; "not started" and "not finished" while it has not), duration, cancel; a held job shows "starts after 15:40", one stopped at the open "requeued at the open" (PRJ-6).
- **Shared with me** (`/shared`, ACC-5): the runs other users shared, with the owner's username and when; each opens read-only.

## 5. The strategy builder (SPEC-1, SPEC-2, SPEC-4)

The builder edits the document of [strategy-spec](../../engine/next/strategy-spec.md); its sections, top to bottom, mirror that document's:

| Section | Holds |
| --- | --- |
| **Instrument** | **the underlying picker**, filled from the catalogue (`GET /api/v1/market/underlyings`, [http-api](http-api.md) §8; PRJ-9) and from nothing else: every index, then every stock, the archive holds, each with its exchange, its instruments' first and last days and day counts, and its untrusted days (row 28). An underlying or an instrument that cannot be backtested is listed, disabled, with the catalogue's reasons in its own words ("no index_option lot size of NIFTYNXT50 applies to …"). The legs offer only the instruments the chosen underlying has and the builder can trade: options of an index chain from A7, futures and equity once B3 lists them and B5 builds their legs. **The builder's validation reads the same answer:** `E_UNDERLYING` and `W_NOT_BACKTESTABLE` come back from `POST /strategies/validate` with those reasons, shown on this section |
| **Timing** | intraday, BTST or positional; **the entry** (`timing.entry`), a switch between **at a time** (one time field, `{"at":…}`, "enters at that second, or the first captured second within 60 s after it; otherwise no entry that day", `ENTRY_AT_MAX_DELAY`) and **within a range** (two time fields, `{"between":[…,…]}`, "enters at the first second its conditions hold; no entry that day if they never do"), SPEC-4; an entry that waits (momentum, overall momentum, a range breakout, a condition) needs a range, so choosing one switches to it and "at a time" shows `E_ENTRY_WINDOW`; **the exit time** (`timing.exit_time`), required for an intraday strategy and hidden for BTST and positional, whose exits are their own; no re-entry after |
| **Filters** | the spec's `filters`: weekdays (`mon`…`fri`), the DTE list (checkboxes 0–6, a custom list, and the shortcuts "0–6" and "expiry day only"), **VIX above or below a value** at the entry or at the day's open, regimes (a rule regime and the labels kept), excluded dates. For an intraday strategy the section says these are the run's base view, applied after the run and changeable on its results without running it again (ANA-6) |
| **Entry condition** | immediate at the entry time, simple or overall momentum, range breakout (range window, breakout side, buffer), or an expression (§8 of the spec) with a field that validates as you type |
| **Legs** | a row per leg: buy or sell, CE, PE or future, lots, the strike rule (ATM ± n, ITM/OTM n, premium range, closest premium, premium ≥ or ≤, straddle width, closest delta, delta range, exact strike), leg stop-loss, target, trailing, lock-and-trail, re-entry kind and count, lazy-leg links |
| **Overall** | overall stop-loss and target in the spec's units (rupees of MTM, or % of the combined premium at entry, [strategy-spec](../../engine/next/strategy-spec.md) §6), trailing, lock-and-trail, daily limits, square-off mode |
| **Parameters** | the strategy's declared `parameters` ([strategy-spec](../../engine/next/strategy-spec.md) §2): a name, a value and the values a sweep may try; any numeric field above can be set to a parameter instead of a number. **Sweeps vary these and nothing else** |
| **Execution** | `slippage.pct_of_premium`, the strategy's slippage percentage of the premium traded (SIM-3), shown as unset until typed (`W_SLIPPAGE_UNSET`), with the note that it is applied after the run and moves no stop or target |

**The option chain panel (SPEC-1).** Beside the legs, `OptionChainPanel` shows the chosen underlying's chain at a chosen day and time (`GET /market/chain`): strikes down the middle, calls left and puts right, each side with LTP, bid, ask, OI, IV and delta, the ATM row marked and the forward shown. **Clicking a call or put cell adds a leg** with that side and option type, and asks how to keep it as a rule: the exact strike, its offset from ATM at that moment ("ATM + 2"), its premium ("closest premium ₹102"), or its delta ("closest delta 0.25"). The rule, not the clicked strike, is what is saved, unless "exact strike" is chosen. The panel's day and time pickers only offer seconds that exist.

**The hold-out** (VAL-3): the strategy page has **Lock a hold-out** (the most recent dates of the archive the owner picks, with the warning that no run, sweep or analysis of this strategy may touch them until it is spent once) and, once locked, **Spend the hold-out** (run fields only, one run, irreversible); a run or sweep whose range touches it is refused with the dates.

Below the form: a **JSON preview** (read-only, copyable) of the document, the **Validate** button (`POST /strategies/validate`: errors mark their fields by path; warnings listed), **Save as new version** (SPEC-3), and **Give a copy** (a username and a version; the receiver gets a strategy of their own, ACC-5). A saved version is never edited; "edit" opens a draft of the next version. A strategy that came as a copy names who it came from.

## 6. Adjusting a result (ANA-6, SIM-3)

`AdjustmentsPanel` sits at the top of the run's results, above the tabs, for the run's owner. It edits the same fields as the builder's Filters and Execution sections, after the run:

| Control | Sets |
| --- | --- |
| **Slippage %** | the percentage of the premium of each fill, against the trader; empty means unset; its scope: entries and exits (preselected), entries only, or exits only (SIM-3) |
| **VIX** | off, above or below a value (typed as India VIX, e.g. 14.00), at the entry or the day's open, read from NIFTY's chain file or another index chosen |
| **DTE** | the 0–6 chips, a custom list, "expiry day only" |
| **Weekdays**, **excluded dates**, **regimes** | as the builder's filters |

**Apply** posts the settings ([http-api](http-api.md) §4) and the tiles, the equity and daily charts and the trade list recompute from the response at once; the Python figures show "analysis queued" until the adjustment's analysis is done (during the session, until after the close). Before applying, the panel shows that this records a new trial of the strategy's family and the family's trial count after it (VAL-1); applying settings the run already has records nothing and just switches to them. A list beside the panel shows every adjustment of the run with its headline numbers; clicking one switches the page to it, and **Base view** switches back to the strategy's own settings. For a BTST or positional strategy only the slippage controls are offered, with the reason. A grantee and the admin see the panel's list read-only.

## 7. Run setup and sweeps

- **Run setup:** the strategy and version; the date range, with the days the archive has for it shown on a small calendar, from the catalogue asked for that range (http-api §8), and the catalogue's reasons shown beside **Start**, which stays off while the range cannot be backtested (`422 not_backtestable` would refuse it); the version's filters and slippage percentage shown read-only as the run's base view, marked "applied after the run, changeable on the result" for an intraday strategy (a BTST or positional strategy's are changed by a new version); the data mode, which belongs to the run (`per_second`; `ohlc` and `hybrid` disabled until candles exist, BAR-4), and the bar timeframe when OHLC or hybrid; the fill model (next second's bid/ask preselected, SIM-1, with an explanation of each); the capital (empty means P&L-only metrics, ANA-7); the brokerage plan (none means "excl. brokerage"); the days left out because their strike axis may be wrong (row 28), listed, with **Include them** off by default; **Start**, which returns to the jobs view and, during the session, says the run starts after the close. The analysis follows the run by itself (PY-2).
- **Sweep setup:** the same fields, plus the strategy's declared parameters with the values each will take (a parameter left at one value is fixed), grid or random (with the number of samples and an optional seed), the trial count shown live, the objective (a metric [analytics-plan](../../engine/next/analytics-plan.md) §2 marks as one), and for walk-forward the window sizes, anchored or rolling, and the optional number of groups (`cpcv_groups`), labelled for PBO and CPCV because it sets S for both: an even number no larger than the days or 20. The strategy's holding type gives the embargo (none for intraday, one session for BTST, `entry_dte` less `exit_dte` for positional): the form says so, counts it in the windows and the trial count, and keeps **Start** off for a range it leaves no window in; while a swept DTE leaves it unknown here, the count stays per window and the server's `E_SWEEP` answers. For an intraday strategy nothing under `filters` or `slippage` is offered as a sweep parameter: those are adjustments of the trials' results. A warning shows the strategy's lifetime trial count and that the deflated Sharpe ratio will count every trial (VAL-1).

## 8. Run results

`RunResultPage`: the adjustments panel (§6), then tabs. The page header names the adjustment shown; **Share** (owner only) opens a list of who the run is shared with, a username field to add one and a remove button for each (ACC-5). A run shared with the user, or opened by the admin, is read-only and says whose it is.

**Summary.** Tiles: net P&L, gross P&L, charges, spread slippage, the percentage slippage (or "unset"), trades, days traded / days covered, days kept by the filters, win rate (with the count), average win, average loss, payoff ratio, expectancy, profit factor, largest day profit and loss, largest trade profit and loss, maximum drawdown (₹ and %, start, trough, recovery, length in trading and calendar days), longest drawdown, win and loss streaks, Sharpe, Sortino and Calmar (with intervals, or "needs capital"), the family's trial count, and the [analytics-plan](../../engine/next/analytics-plan.md) §2 list in full. Charts: the equity curve with fills marked (lightweight-charts), the underwater curve, the daily P&L bars, the **calendar heatmap** of daily P&L (Plotly), the return histogram.

**Trades.** The virtualised trade table ([data-model](data-model.md) §3 `trades.parquet`): entry and exit times, leg, instrument, DTE, weekday, side, quantity, prices, gross, spread slippage, percentage slippage, charges, net, MAE, MFE, exit reason, the "why" from the events. **Filters: DTE (calendar days, ENG-9: 0–6 chips, any value typable), weekday, month, leg, exit reason, win or loss, date range.** The tiles above the table recompute for the filtered set and say how many trades it holds ([http-api](http-api.md) §4); a filter here is a view, and "keep as adjustment" turns its day filters into one.

**Days.** One row per day: net, gross, charges, trades, kept or filtered out, the day's maximum open profit and loss with their times, DTE, weekday, VIX at the open and at the entry, gaps; clicking a day opens it in the replay viewer with the strategy attached (outside the market session, PRJ-6; during it, without the strategy).

**Breakdowns.** Bars and tables by DTE, weekday, month, hour of entry, exit reason, leg and VIX band: trades, win rate, net, average win and loss, maximum profit and loss.

**Analysis.** The run's analysis for the adjustment shown, prepared after the run (PY-2): each figure the worker returned, drawn by `PlotlyFigure`, and `report.json`'s numbers with their intervals, a number the worker could not give reading "unknown" with its reason; "analysis queued" until it is done. Another analysis (other parameters, a seed) can be requested ([http-api](http-api.md) §6). The figures are listed in [analytics-plan](../../engine/next/analytics-plan.md).

**Events.** The decision log, filterable by day and kind (an `entry_missed` day among them).

**Compare** (`/compare`): up to six runs, each under the adjustment chosen for it: their headline metrics side by side, equity curves overlaid, daily P&L correlation. With exactly two runs, both finished and both the signed-in user's, **Compare their Sharpe ratios** asks for an analysis of `subject_kind` `compare` and reads `compared_sharpe.difference`: the first run's less the second's, over the days they share, each under its base view whatever is chosen above, with its days, interval, p-value and how to read it, or unknown with its reason, and never a verdict.

**Sweep results:** the trial table (sortable), a **parameter heatmap** (`GET /sweeps/{id}/surface`, two parameters, a chosen metric, the others fixed at the best trial and named), the walk-forward windows (in-sample best against its out-of-sample result per window, with `split.embargo_sessions` above them, unknown for a walk-forward kept before its split named one), and the sweep's analysis. In a walk-forward the trials and the windows each have a **Purged at the split** column: an in-sample trial's own label ("2 trades purged at the split"), "none" for a trial with no such label, and nothing for a tested trial, which is never purged. The analysis says the report's `purge` in its words, or that the report does not name it. PBO's figures of a strategy that carries positions say they are unpurged in their own subtitle (VAL-9), so the page draws the note with no read of the report. **Analyse again** (the sweep's owner, once it is done) asks for `full` or `validation` with an optional seed and parameters; the new analysis replaces the earlier outputs, and the section follows it. An admin reading another user's sweep sees no such action, since the route would refuse it.

**Is it real.** The sweep page's section of the same name reads `validation` from `GET /sweeps/{id}`: one block for a sweep, one per window for a walk-forward. Each block names its trials, the family's and its sessions, the best trial, and a row per figure: the deflated Sharpe ratio, the minimum backtest length, the Sharpe haircut, the t-statistic hurdle, the probability of backtest overfitting, the performance degradation, the probability of out-of-sample loss, CPCV's out-of-sample paths and the plateau around the best trial, with the adjusted p-values of every trial below. A row shows its number beside its threshold and never a verdict; PBO's row says 0.5 means no better than random. CPCV's row has no threshold: it shows the median Sharpe ratio of the paths, their spread (unknown with one path), the share of paths below zero and how many paths from how many groups, and says in a line, whatever the figure reads, that instead of one out-of-sample result CPCV gives a spread of them. Daily Sharpe ratios are shown a year by the square root of the sessions a year, or labelled daily when that is unknown; `annual_sharpe` is already annual. Each figure shows its own trial count, the family's or the sweep's, and any left out. A figure the server could not work out reads "unknown" with its reason in words. A sweep kept before `cpcv_paths` existed has no such key: that one row says it finished before the figure was kept, with no trial count, and the rest of the block stands. Family trials that never traded count as Sharpe 0 (VAL-5), and the block says how many when there are any. With `validation` null the section says why: the sweep is still running, it did not finish, or it finished before the figures were kept.

## 9. The replay viewer

**One day, watched (ENG-5).** Layout: the price chart (lightweight-charts: the underlying's spot, or a chosen security, derived bars of a chosen timeframe or the per-second line; fills as markers), the controls (play, pause, step one second, seek on a slider over the day's grid with gaps shaded, speed 1x, 2x, 5x, 10x, 30x, 60x), the clock (IST, the second shown), the positions table with P&L, charges, the spread slippage measured (unknown when not given) and the version's percentage slippage as its own line (`pnl.slippage_pct_paise`, "unset" when the version sets none, never 0, and moving no decision: SIM-3), the strategy's events, and the option chain panel (§5) for the current second when open.

**During the market session** a strategy cannot be attached (PRJ-6): the strategy picker is disabled with the time it opens again, and a replay with a strategy still playing at the open stops with a message; the day can still be watched without one. A strategy with expressions attaches like any other, and one that reads a future or a stock is refused by the server's `422 unconfigured`, shown as it comes.

**Updating:** `useReplayStream` opens `GET /replays/{id}/stream`; each `state` event (≤ 3 a second) goes into a ref; one `requestAnimationFrame` applies the latest state to React state and appends `chart_points` with `series.update`. The chain panel refetches `…/chain` only when `chain_version` changed and at most once a second. Seeking pauses, refetches the chart for the new position and resumes if it was playing. The browser never holds more than the day's per-second line (≈23,300 points) per chart.

## 10. Theming and layout

Light and dark from the design tokens, following the system and switchable; dense tables for desktop first; usable at 1280 px; the replay and results pages readable on a phone in portrait for checking a job (the operator often works from a phone), without the builder being phone-sized.

## 11. Admin pages

`/admin/users` (create with a one-time password, disable, reset, rebind email, sign-ins; each user links to `/admin/users/:id`, their strategies and runs opened read-only, ACC-5), `/admin/usage` (per user: storage, counts, running jobs), `/admin/jobs` (all jobs, held ones with when they start, cancel), `/admin/storage` (the store's budget, days stored, disks; transcode and evict actions; CACHE-3), `/admin/costs` (lot sizes, charges, sessions and brokerage plans: date-effective rows, source, **verified** toggle, overlapping rows refused; an upload of NSE's `fo_mktlots.csv` for stock lots; SIM-4), **`/admin/rates`** (the risk-free rate, ENG-8: the RBI repo rate typed in percent from a date, the history newest first with who entered each, corrections with a note; **a reminder on every page for the admin when the newest entry is more than 7 days old**, "Update the repo rate: last entered 9 days ago", from `auth/me`, which goes once a rate is entered, even an unchanged one), **`/admin/holidays`** (exchange holidays by date and exchange; empty means every weekday is held during the session, PRJ-6), `/admin/events` (the market event calendar the analytics break results down by), `/admin/settings`, `/admin/market` (registry, archive days, store state, candles, the newest rate and its age), `/admin/audit`. Every action that changes something asks for confirmation and names what it changes.

## 12. Tests

- **Vitest** (`ui/tests/`): `formatRupees` (Indian grouping, negatives, paise); the replay reducer applies only the latest state and appends every chart point once; the coalescer runs at most once per animation frame however many events arrive; the builder's leg-from-chain flow produces each rule kind; the entry switch produces an "at" and a "range" document; a numeric field set to a parameter writes `{"param":…}`; the sweep form offers only declared parameters; the trade filters build the right query; the adjustments panel posts the settings shape of [data-model](data-model.md) §2 and offers only slippage for a BTST strategy; tiles show "needs capital", "unset", "no rate entered" and the unverified banner when they must; the market-hours banner shows while `market/status` says open; an absent strike renders blank; the underlying picker lists exactly the catalogue's underlyings in its order, disables one that cannot be backtested and shows its reasons' messages, and run setup turns **Start** off with the reasons for a range the catalogue cannot back.
- **Playwright** (`ui/tests/e2e/`), against `ssp-app` with a fixture archive and a test database: sign in (with Access off on loopback and `SSP_DEV_ACCESS_EMAIL` set, [accounts-and-access](accounts-and-access.md) §2), build the straddle of PRJ-7 by clicking the chain, validate, save, run, see the result, apply a VIX rule and a slippage percentage and see the tiles change with no new run in the jobs list, filter by DTE, open a day in the replay, play at 60x and count at most three DOM updates of the clock per second, share the run with a second user who opens it read-only, sign out; an admin creates a user, who must change the password at first sign-in; the admin enters a risk-free rate and the reminder goes; with a test clock inside the session, Start says the run waits and the replay's strategy picker is disabled. Then the journeys of the last pages: the is-it-real figures of a sweep and of each walk-forward window, CPCV's row among them; a BTST walk-forward's embargo, purge labels and the report's purge, by shape and wording, not by count, while rows 48 and 49 are open; a sweep analysed again; two runs' Sharpe ratios compared, which the fixture's seven days leave at "needs capital" or too few days, so a number is proven in Vitest; a replay's percentage slippage line and an expression strategy attached to one; and a job's three times.
- Coverage 80% or more (RULES.md rule 12).

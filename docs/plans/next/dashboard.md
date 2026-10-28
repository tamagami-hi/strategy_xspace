# The dashboard: a plan

**Status: decided 2026-10-29 (STK-4: React, Vite, TypeScript, lightweight-charts and Plotly; the engine's ENG-5: lazy updates, at most three a second; SPEC-1: legs picked on the option chain); the pages, components and libraries below are the planning agent's build choices. Nothing is built.** It is served by `ssp-app` from `/app/ui/dist` on the same origin as its API (STK-2, STK-6) and talks only to [http-api.md](http-api.md). What each analysis computes is [analytics-plan](../../engine/next/analytics-plan.md); this plan says where it is shown.

## 1. Libraries (build choices)

| Need | Choice | Why |
| --- | --- | --- |
| framework, build | React 19, Vite, TypeScript (strict) | STK-4; the operator's other dashboards |
| routing | React Router (library mode) | plain, small, file-free routes |
| server state | **TanStack Query**, and no global client store | every list, result and setting is server state: caching, refetching on job events and pagination come with it. Local state (a form, the replay's view) stays in components (`useReducer`). One library, not two (RULES.md rule 13) |
| forms | React Hook Form with zod schemas | the builder's many nested fields; zod mirrors the server's JSON Schema, and the server's validation stays the authority (`POST /strategies/validate`) |
| types | generated from the server: the builder's JSON Schema (`GET /strategies/schema`) through `json-schema-to-typescript`, the API's DTOs written once in `ui/src/api/types.ts` | one source of truth per contract |
| market charts | TradingView **lightweight-charts** | candles, lines, markers for fills, fast append for the replay |
| analytics charts | **Plotly** (`plotly.js-dist-min` through `react-plotly.js`) | draws the figure specifications the Python worker returns as they are (ANA-3), and the per-run charts built in the browser |
| code editor | Monaco (`@monaco-editor/react`) | Python syntax, a read-only SDK reference beside it |
| tables | TanStack Table, virtualised | trade lists of tens of thousands of rows |
| styling | CSS modules with design tokens in `ui/src/styles/tokens.css` (light and dark), no CSS framework | blackbox_trage's rule: new CSS in its own file |
| tests | Vitest + Testing Library; Playwright end to end | as env_home's `ui/tests/` |

## 2. Rules every page follows

1. **The UI never renders per frame.** No component subscribes to a per-second signal. The replay stream already arrives at most three times a second (ENG-5, [http-api](http-api.md) §7); the client still coalesces: events are written to a ref, and one `requestAnimationFrame` callback applies the latest state and appends the batched chart points. Background runs show progress from the job stream, at most once a second per job ([http-api](http-api.md) §10).
2. **Money is formatted at the edge only.** Payloads carry paise; one `formatRupees` function renders ₹ with Indian digit grouping (₹1,23,456.78). No arithmetic on formatted values.
3. **Every number shows its basis.** A metric tile shows its sample size (trades or days), and a ratio its interval where the server sends one (ANA-2). A metric that needs capital shows "needs capital" when the run has none (row 20). A run that used an unverified lot size or charge row shows a banner naming them (SIM-4). Extra slippage unset shows "unset", never 0 (SIM-3).
4. **Absent is shown as absent.** A strike missing at a second is a blank cell, a gap in a series is a break in the line, never a drawn zero (RULES.md rule 5).
5. **Open questions show their conservative reading:** OHLC and hybrid modes are disabled with "no candle data yet" until candles exist (row 18).

## 3. Routes and the component tree

```
/login                         LoginPage
/change-password               ChangePasswordPage
/                              HomePage
/strategies                    StrategyListPage
/strategies/new?kind=          StrategyEditorPage → BuilderEditor | PythonEditor
/strategies/:id[/v/:version]   StrategyEditorPage
/runs                          RunListPage
/runs/new?strategy=            RunSetupPage
/runs/:id                      RunResultPage  (tabs: summary, trades, days, breakdowns, analysis, events)
/compare?runs=a,b,c            ComparePage
/sweeps/new?strategy=          SweepSetupPage
/sweeps/:id                    SweepResultPage
/analyses/:id                  AnalysisPage
/replay[?date&underlying]      ReplayPage
/jobs                          JobsPage
/admin/{users,usage,jobs,storage,costs,settings,market,audit}   AdminPages
```

`AppShell` holds the top bar (user, the job indicator fed by the jobs stream, sign-out) and the side navigation; `RequireSession` redirects to `/login`; `RequireAdmin` guards `/admin/*`. Source layout:

```
ui/src/
  api/          client.ts (fetch, CSRF header, the error envelope), types.ts, queries/*.ts (TanStack Query hooks), sse.ts
  pages/        one folder per route above
  builder/      the strategy builder's sections (§5)
  chain/        OptionChainPanel and its cells
  charts/       EquityChart, UnderwaterChart, PriceChart (lightweight-charts), PlotlyFigure, CalendarHeatmap
  replay/       ReplayPage parts: controls, stream reducer, positions
  results/      tiles, trade table, breakdowns
  admin/
  styles/       tokens.css and one file per feature
  format/       rupees, dates (IST), numbers
```

## 4. Login, home, jobs

- **Login:** username and password; the error never says which was wrong; it shows the Google email the request came with ("signed in to Google as …") and, on `identity_mismatch`, says that this account is bound to another email ([accounts-and-access](accounts-and-access.md) §2).
- **Home:** the user's running and queued jobs (with progress), the last ten runs with their headline metrics, the strategies edited most recently, a "new run" button.
- **Jobs:** every job of the user with status, progress, start, duration, cancel.

## 5. The strategy builder (SPEC-1, SPEC-2)

The builder edits the document of [strategy-spec](../../engine/next/strategy-spec.md); its sections, top to bottom, mirror that document's:

| Section | Holds |
| --- | --- |
| **Instrument** | underlying (NIFTY, BANKNIFTY, FINNIFTY, MIDCPNIFTY, SENSEX, BANKEX, a future, a stock), what the archive offers for it (days, expiry kind) |
| **Timing** | intraday, BTST or positional; entry and exit times; no-entry-after; the session window |
| **Filters** | weekdays, DTE set (0–6 checkboxes and a custom list), VIX range, regime filter, excluded dates |
| **Entry condition** | immediate at the entry time, simple or overall momentum, range breakout (range window, breakout side, buffer), or an expression (§8 of the spec) with an expression editor that validates as you type |
| **Legs** | a row per leg: buy or sell, CE, PE or future, lots, the strike rule (ATM ± n, ITM/OTM n, premium range, closest premium, premium ≥ or ≤, straddle width, closest delta, delta range, exact strike), leg stop-loss, target, trailing, lock-and-trail, re-entry kind and count, lazy-leg links |
| **Overall** | overall stop-loss and target (points, %, rupees), trailing, lock-and-trail, daily limits, square-off mode |
| **Execution** | the strategy's slippage % (SIM-3), shown as unset until typed |

**The option chain panel (SPEC-1).** Beside the legs, `OptionChainPanel` shows the chosen underlying's chain at a chosen day and time (`GET /market/chain`): strikes down the middle, calls left and puts right, each side with LTP, bid, ask, OI, IV and delta, the ATM row marked and the forward shown. **Clicking a call or put cell adds a leg** with that side and option type, and asks how to keep it as a rule: the exact strike, its offset from ATM at that moment ("ATM + 2"), its premium ("closest premium ₹102"), or its delta ("closest delta 0.25"). The rule, not the clicked strike, is what is saved, unless "exact strike" is chosen. The panel's day and time pickers only offer seconds that exist.

Below the form: a **JSON preview** (read-only, copyable) of the document, the **Validate** button (`POST /strategies/validate`: errors mark their fields by path; warnings listed), and **Save as new version** (SPEC-3). A saved version is never edited; "edit" opens a draft of the next version.

## 6. The Python editor

Monaco with Python syntax, a template from the SDK ([python-strategies](../../engine/next/python-strategies.md)) for a new strategy, the SDK reference in a side panel (the `ssp` module's classes and methods, generated from its `.pyi` stubs at build time), the strategy's declared parameters shown as a form (they become sweepable), **Validate** (syntax and declared parameters; nothing runs) and **Save as new version**. Completion beyond keywords is not promised: a Python language server in the browser is out of scope (a target for later).

## 7. Run setup and sweeps

- **Run setup:** the strategy and version; the date range, with the days the archive has for it shown on a small calendar; the day filters; the data mode (per-second; OHLC and hybrid disabled until candles exist, row 18); the timeframe when OHLC; the fill model (next second's bid/ask preselected, SIM-1, with an explanation of each); the strategy's slippage % (prefilled from the strategy, editable); the capital (empty means P&L-only metrics, row 20); "run analysis after"; **Start**, which returns to the jobs view.
- **Sweep setup:** the same fields, plus a parameter grid built from the strategy's numeric fields (stop-loss value, entry time, offsets, …) or its declared Python parameters, the trial count shown live, the objective, and for walk-forward the window sizes, anchored or rolling. A warning shows the strategy's lifetime trial count and that the deflated Sharpe ratio will count every trial (VAL-1).

## 8. Run results

`RunResultPage`, tabs:

**Summary.** Tiles: net P&L, gross P&L, charges, spread slippage, extra slippage (or "unset"), trades, days traded / days covered, win rate (with the count), average win, average loss, payoff ratio, expectancy, profit factor, largest day profit and loss, largest trade profit and loss, maximum drawdown (₹ and %, start, trough, recovery, length in trading and calendar days), longest drawdown, win and loss streaks, Sharpe, Sortino and Calmar (with intervals, or "needs capital"), and the [analytics-plan](../../engine/next/analytics-plan.md) §2 list in full. Charts: the equity curve with fills marked (lightweight-charts), the underwater curve, the daily P&L bars, the **calendar heatmap** of daily P&L (Plotly), the return histogram.

**Trades.** The virtualised trade table ([data-model](data-model.md) §3 `trades.parquet`): entry and exit times, leg, instrument, DTE, weekday, side, quantity, prices, gross, slippage, charges, net, MAE, MFE, exit reason, the "why" from the events. **Filters: DTE (0–6 chips, any value typable, calendar or trading basis), weekday, month, leg, exit reason, win or loss, date range.** The tiles above the table recompute for the filtered set and say how many trades it holds ([http-api](http-api.md) §4).

**Days.** One row per day: net, gross, charges, trades, the day's maximum open profit and loss with their times, DTE, weekday, VIX, gaps; clicking a day opens it in the replay viewer with the strategy attached.

**Breakdowns.** Bars and tables by DTE, weekday, month, hour of entry, exit reason and leg: trades, win rate, net, average win and loss, maximum profit and loss.

**Analysis.** Request an analysis ([http-api](http-api.md) §6) or show the latest: each figure the worker returned, drawn by `PlotlyFigure`, and `report.json`'s numbers with their intervals. The figures are listed in [analytics-plan](../../engine/next/analytics-plan.md).

**Events.** The decision log, filterable by day and kind.

**Compare** (`/compare`): up to six runs: their headline metrics side by side, equity curves overlaid, daily P&L correlation.

**Sweep results:** the trial table (sortable), a **parameter heatmap** (`GET /sweeps/{id}/surface`, two parameters, a chosen metric, the others fixed at the best trial and named), the walk-forward windows (in-sample best against its out-of-sample result per window), and the validation analysis when requested.

## 9. The replay viewer

**One day, watched (ENG-5).** Layout: the price chart (lightweight-charts: the underlying's spot, or a chosen security, derived bars of a chosen timeframe or the per-second line; fills as markers), the controls (play, pause, step one second, seek on a slider over the day's grid with gaps shaded, speed 1x, 2x, 5x, 10x, 30x, 60x), the clock (IST, the second shown), the positions table with P&L, charges and slippage, the strategy's events, and the option chain panel (§5) for the current second when open.

**Updating:** `useReplayStream` opens `GET /replays/{id}/stream`; each `state` event (≤ 3 a second) goes into a ref; one `requestAnimationFrame` applies the latest state to React state and appends `chart_points` with `series.update`. The chain panel refetches `…/chain` only when `chain_version` changed and at most once a second. Seeking pauses, refetches the chart for the new position and resumes if it was playing. The browser never holds more than the day's per-second line (≈23,300 points) per chart.

## 10. Theming and layout

Light and dark from the design tokens, following the system and switchable; dense tables for desktop first; usable at 1280 px; the replay and results pages readable on a phone in portrait for checking a job (the operator often works from a phone), without the builder being phone-sized.

## 11. Admin pages

`/admin/users` (create with a one-time password, disable, reset, rebind email, sign-ins), `/admin/usage` (per user: storage, counts, running jobs; no content, row 21), `/admin/jobs` (all jobs, cancel), `/admin/storage` (the store's budget, days stored, disks; transcode and evict actions; CACHE-3), `/admin/costs` (lot sizes and charges: date-effective rows, source, **verified** toggle, overlapping rows refused; SIM-4), `/admin/settings`, `/admin/market` (registry, archive days, store state, candles), `/admin/audit`. Every action that changes something asks for confirmation and names what it changes.

## 12. Tests

- **Vitest** (`ui/tests/`): `formatRupees` (Indian grouping, negatives, paise); the replay reducer applies only the latest state and appends every chart point once; the coalescer runs at most once per animation frame however many events arrive; the builder's leg-from-chain flow produces each rule kind; the trade filters build the right query; tiles show "needs capital", "unset" and the unverified banner when they must; an absent strike renders blank.
- **Playwright** (`ui/tests/e2e/`), against `ssp-app` with a fixture archive and a test database: sign in (with a stub Access JWT in development mode, [accounts-and-access](accounts-and-access.md) §2), build the straddle of row 8's reading by clicking the chain, validate, save, run, see the result, filter by DTE, open a day in the replay, play at 60x and count at most three DOM updates of the clock per second, sign out; an admin creates a user, who must change the password at first sign-in.
- Coverage 80% or more (RULES.md rule 12).

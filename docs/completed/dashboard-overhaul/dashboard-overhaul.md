# The dashboard overhaul: a plan

**Status: built in D3** (2026-11-22 and 2026-11-23, `7adc42e` to `727c2b6`, the `dashboard`, `builder`, `admin` and `product` tracks, [the build log record](../../records/buildlog.json) D3); [the dashboard](../../plans/next/dashboard.md) describes what is built. Where the build went past this plan, at the operator's word: the components stayed plain CSS modules (§1's open row); every chart of the run result sits once in the tab and section whose numbers it illustrates, so Statistics has no Charts group (§5); the controls each role sees are walked by a journey of their own; no page flickers or jumps; and no id is shown to a person where a name exists.

D3's plan (phase D, after the first run). The operator used v0.1.0 on `beonedge` on 2026-11-22 and asked for "proper categorization" of the information and "a complete ui overhaul". This plan regroups what [the dashboard plan](../../plans/next/dashboard.md) built, page by page, and gives it a new look. It changes no route, no payload and no figure: every number the dashboard shows today stays, in a place that says what kind of number it is. The operator approved it, with its mockups, on 2026-11-22; the defaults in §1 stand until they change one, and components stay plain CSS modules unless they take Radix Primitives.

## 1. Decisions and defaults

| What | Choice | Whose |
| --- | --- | --- |
| Visual direction | **Modern analytics**: clean, calm, light and dark, room around the numbers | the operator, 2026-11-22 |
| Sizes | **No fixed pixels** (UI-1): `rem`, `%`, `vw`/`vh`, `em`, `ch`, `fr`; a number a library needs in pixels is measured from the page | the operator, 2026-11-22 |
| Navigation | a collapsible side menu, grouped, with an icon per item | default, the operator may change it |
| Main device | desktop first; results, jobs and the replay readable on a phone in portrait | default, as [dashboard](../../plans/next/dashboard.md) §10 |
| Builder | one page with a section index, not a wizard | default |
| Headline numbers | Net P&L, Win rate, Profit factor, Maximum drawdown, Sharpe, Trades, Expectancy, Charges | default, the operator may change the eight |
| Components | plain CSS modules and the existing libraries; menus, tabs, dialogs and tooltips written to the WAI-ARIA patterns | **open: the operator's**. The alternative is Radix Primitives (unstyled) for those five parts, one dependency in exchange for their keyboard and focus handling. Rule 13 prefers no new library |

## 2. The look

**Tokens** (`ui/src/styles/tokens.css`, rewritten; every value in `rem` or a unitless ratio):

- **Neutrals:** a cool zinc scale, eleven steps, for the background, surfaces, borders and text. Light: background zinc-50, surfaces white, text zinc-900, muted zinc-500. Dark: background zinc-950, surfaces zinc-900, text zinc-100, muted zinc-400.
- **One accent:** cobalt blue (about `#2563eb` light, `#60a5fa` dark), for links, the active menu item, focus rings and the primary button. Nothing else is blue.
- **Meaning colours, never decoration:** gain green, loss red, warning amber (the market-hours hold, unverified rows), each in a text and a tint form, checked at WCAG AA (4.5:1) on both themes.
- **Type:** Geist and Geist Mono, self-hosted (`@font-face`, `font-display: swap`), loaded from the bundle, no request leaves the app. Every number in a tile, a table or an axis uses `font-variant-numeric: tabular-nums`, so columns of rupees line up. A scale of six steps from 0.75 to 1.875 rem.
- **Space:** a 0.25 rem grid (0.25, 0.5, 0.75, 1, 1.5, 2, 3 rem). **Radius:** 0.5 rem for cards and inputs, 0.375 rem for chips, one scale everywhere. **Borders:** hairlines from `thin` or `0.0625rem`, never `1px`.
- **Depth:** surfaces are told apart by a border and a step of the neutral scale; one soft shadow, tinted with the neutral, only for the menu, dialogs and the adjust panel.
- **Charts:** Plotly, lightweight-charts and the SVG charts read the same tokens (as today): gain and loss for P&L, the accent for the strategy's line, neutrals for grids. Figures sit in a card with a heading of their own.

**Motion:** 150 to 200 ms fades and slides for the menu, the adjust panel and tabs, off under `prefers-reduced-motion`. Nothing animates a number.

## 3. The shell

- **The side menu**, grouped, collapsible to icons, a drawer on a phone:

  | Group | Items |
  | --- | --- |
  | Overview | Overview (today's Home) |
  | Build | Strategies |
  | Test | Runs, Sweeps (new), Compare, Replay |
  | Activity | Jobs, Shared with me |
  | Admin (admins) | People, Market data, Costs and rates, System |

  "New strategy" leaves the menu and becomes the primary button on Strategies and Overview. Sweeps gets the list page it lacked (`GET /api/v1/sweeps`, already served). Compare is reachable from the menu, and picks its runs on its own page as well as from the Runs list.
- **The top bar:** the page's title and its actions on the left; the job indicator, theme and the user's menu (change password, sign out) on the right.
- **One status strip** under the top bar replaces the three stacked banners: the market-hours hold for everyone; the repo-rate reminder and a failed lot refresh **for admins only**, each one line with its link.

## 4. Overview (today's Home)

Running and queued jobs as a strip of compact rows (a link to Jobs); **latest results** as cards, one per recent run, each with the eight headline numbers in small type and a sparkline of its equity; strategies edited most recently; the primary buttons New strategy and New run. "Shared with you" shows only what is new since the last visit, with a link to the full list. Service health moves to Admin, System.

## 5. Run result

- **The header:** run name, strategy and version, range, and the **view picker**, a menu listing the base view and every adjustment with its net and status (today's "Adjustments of this run" list). Actions on the right: **Adjust**, **Share**, a "more" menu with Delete.
- **Adjust** opens a side panel (a drawer on a phone) with today's fields, grouped: Slippage; Market filters (VIX rule); Day filters (DTE, weekdays, excluded dates, regimes). Apply makes the adjustment and switches the view to it. Share opens a small dialog.
- **The tabs,** each a category:

  | Tab | What it holds |
  | --- | --- |
  | **Overview** | the eight headline tiles; the equity curve with fills; daily P&L; a short "what to look at next" line pointing at the worst drawdown and the busiest exit reason |
  | **Performance** | Returns (Net, Gross, Net per lot, best and worst day, average day, share of winning days, days traded and kept, share of days traded, P&L by week and month, the calendar heatmap); Trade statistics (win rate, average win and loss, payoff ratio, expectancy per trade and per day, profit factor, SQN, largest win and loss, win and loss streaks, edge ratio, average holding, runs of winning and losing days, runs test); Risk-adjusted ratios (Sharpe, Sharpe with Lo's correction, Sortino, Calmar, Omega, gain to pain, recovery factor, Ulcer performance index); Costs (charges by component, costs as a share of gross, cost per trade, spread and percentage slippage, and within it the Slippage section (SIM-12, D5): what the fills actually met against the decision second's LTP and the mid, per trade and per fill, entries against exits, the share of premium, beside what the view's percentage takes; the run's fill delay and the seconds each fill took; charts by time of day and of the distribution in cards; tables by leg and side, by hour, and the ten worst fills by instrument) |
  | **Risk** | Drawdowns (maximum, longest, time under water, the five deepest, intraday maximum and worst, the underwater chart); Tail risk (VaR and expected shortfall at 95 and 99%, Cornish–Fisher VaR, tail ratio, skew, excess kurtosis, Jarque–Bera); Simulated (Monte Carlo drawdown median and 95th, Monte Carlo loss streak); Ulcer index; Market link (correlation with NIFTY's open to close and India VIX's change, beta) |
  | **Trades** | today's tab: the filter bar folds into one "Filter" button with chips for what is set; the table keeps its 19 columns, with Entry, Leg, Side, Net and Exit reason pinned and the rest scrolled, and a column picker |
  | **Days** | today's tab, its two "At" columns renamed "Max profit at" and "Max loss at" |
  | **Breakdowns** | today's tab, the chart and table side by side on desktop |
  | **Statistics** | Is the edge real (t-statistic, the Sharpe's standard errors, probabilistic Sharpe against zero and the benchmark, minimum track record, win rate interval, family trials, and the permutation, sign and bootstrap analyses); then the worker's analyses grouped under readable headings: Uncertainty (Monte Carlo, bootstrap figures), Distribution and dependence, Stability and breaks, Regimes (conditioning, conditional, Markov, HMM), Options, Sizing. Each figure gets its heading and one line of what it shows; each number its label, not its key (`bootstrap.net_pnl` reads "Net P&L, bootstrap 95% interval"). Another analysis is requested from a button that opens the request form |
  | **Events** | today's tab, its kind filter a select with readable names |

  On a phone the tabs scroll sideways and every table keeps its pinned columns.
- **What every number keeps** ([dashboard](../../plans/next/dashboard.md) §2): its basis and interval, "needs capital", "excl. brokerage", absent shown as absent. Each tile has a one-line tooltip saying what the number is.

## 6. The builder

One page, two columns on desktop. **Left:** a section index that marks each section done, warned or wrong, and scrolls to it. **Middle:** the sections, in the order a strategy is thought through: Basics and instrument; Timing; Entry; Legs; Exits and risk (today's Overall); Filters; Parameters; Execution. **Right (from 80 rem wide; below it a bar at the foot):** a live summary in plain words ("Sell 1 ATM CE and 1 ATM PE on NIFTY at 09:20, 25% stop on each leg, exit at 15:15") with the validation result and the Save button.

Inside each section the common fields come first and the rest sit under "More options", closed until opened or until a value is set there; a leg shows its action, instrument, strike and lots on one row and opens for stops, targets, trailing, re-entry and momentum. The long explanatory paragraphs become a short line with a "?" that opens the rest. The instrument list is D2's steady list.

## 7. Strategy page

Header with name, version picker and actions (Set up a run, Set up a sweep, the more menu with Archive and Delete). Tabs: **Definition** (the builder's summary and the document, read-only, with Edit as the next version); **Versions**; **Runs** (this strategy's runs and sweeps); **Hold-out** (today's panel); **Sharing** (Give a copy).

## 8. Lists and the other pages

- **Runs, Sweeps, Shared, Jobs:** one list design: a search, filters as chips, the headline columns, and row actions in a menu. Runs keeps Compare's checkboxes.
- **Run and sweep setup:** the same section index as the builder; the range's month calendars folded under "Show the calendar".
- **Sweep result:** tabs Summary (best trial, the trials table), Walk-forward, Is it real, Heatmap, Analysis.
- **Compare:** run pickers at the top, the headline table, then equity and correlation, then the Sharpe comparison.
- **Replay:** the chart wide, the controls under it, positions and events in a side column, the chain in a drawer.
- **Admin:** four pages with tabs in place of eleven links: **People** (Users, Usage, Audit), **Market data** (Registry and archive, Store, Holidays, Events), **Costs and rates** (Lot sizes, Charges, Sessions, Brokerage plans, Repo rate), **System** (All jobs, Settings, Service health). A user no longer has a Google email field (ACC-1, D1).
- **Login and change password:** a centred card with the app's mark.

## 9. Tests

Every journey in `ui/tests/e2e` is kept or replaced in the same commit, never dropped silently; selectors follow roles and accessible names, so most survive the move. New: a journey per menu group that reaches every page from the menu; the run result's tabs each show their category's numbers; the Adjust panel makes an adjustment; the builder's index jumps and marks; a test that searches `ui/src` for `px` and fails on one (UI-1); the phone width for the run result, jobs, replay and the menu drawer.

## 10. Build order (D3 task 2's commits)

1. Tokens, fonts, the shell and the side menu, the status strip; the no-`px` test.
2. Shared parts: tabs, menu, drawer, dialog, tooltip, cards, the list design.
3. Run result: header, view picker, Adjust panel, the eight tabs.
4. Builder and strategy page.
5. Overview, Runs, Sweeps (new), Shared, Jobs, Compare.
6. Setup pages, sweep result, replay, analysis.
7. Admin's four pages; login.
8. The journeys and the phone checks; `dashboard.md` rewritten to describe what is built (rule 21).

Each commit leaves the app working and its journeys green.

## 11. Not in this plan

No new route or payload; the numbers, their formulas and their wording of basis stay as built. OHLC and hybrid modes stay disabled until C1. The worker's analyses keep their content; only their labels and grouping change.

# docs

Only documents that describe this project as it is, or that it was verified against, live here. [RULES.md](../RULES.md) governs how they are kept (rule 21: update them after every change lands). For the project itself, [plans/decisions.md](plans/decisions.md) comes first, then the build logs, the `git log` bodies, the questions, the plans, `completed/` and `manual/`.

**The documents are grouped the way blackbox_trage's are** (DOC-1, DOC-3): what the platform shares, the market data library, the backtest engine, and one folder per strategy. **Research is kept with its sources** in each group's `reference/` (DOC-4).

| folder | group | status | holds |
| --- | --- | --- | --- |
| [plans/](#plans-active) | the platform | **planned** | the platform's living authorities (decisions with the map of every group's file, questions, the build log, the plan), `next/` for the platform's plans, `reference/` for outside facts it rests on |
| [manual/](#manual-operating) | the platform | **current** | how the platform is deployed and operated; grows with the code |
| [completed/](#completed-built) | the platform | **built** | the platform's plans once built, moved from `plans/next/`: [accounts-and-access](completed/accounts/accounts-and-access.md), [dashboard-overhaul](completed/dashboard-overhaul/dashboard-overhaul.md), [navigation-overhaul](completed/navigation-overhaul/navigation-overhaul.md), [chart-levels](completed/chart-levels/chart-levels.md) and [option-simulator](completed/option-simulator/option-simulator.md) |
| `reports/` | the platform | findings | platform-wide checks of the VPS or a release, one folder per day: [a7-run](reports/2026-10-31/a7-run.md), Stage A's gate evidence, A7's `check run` on `beonedge`, and [stage-a-gate](reports/2026-10-31/stage-a-gate.md), Stage A's gate: the checks cited from code-checks.md, every milestone's checklist, CI run 41188902369 green on `d0ff4a5`, approved under the operator's instruction (2026-10-31); and [stage-b-gate](reports/2026-11-05/stage-b-gate.md), Stage B's gate: every milestone's checklist against `main`, the sweep at `f1cace2`, the limits and the decisions, closed by the operator (2026-11-05) |
| [market_data/](market_data/README.md) | **the market data library** | built but for broker candles in the market data API: A1 to A3, B1, B3, B4's data part, the replay store B2, the API B10, the FYERS candle reader (D73, C1, E1, E4) and the instrument keys (E9) | the archive's format and reader, the instrument keys and scan records, calendar and catalogue, matrix days and views, derived bars, warm-up and clock controls, the replay store, the archive-only API; [DATA close report](market_data/reports/2026-11-03/b4-data.md) and [immutable evidence index](market_data/reports/2026-11-03/b4-data/README.md); [the signature plot on the archive](market_data/reports/2026-11-05/signature.md); never ongoing capture |
| [engine/](engine/README.md) | **the backtest engine** | built but for `candles()` in an expression (BAR-4) and [analytics-plan](engine/next/analytics-plan.md) §13: A4, A5, B4 to B7, C1, E1 and E6 to E8 | the strategy builder, the simulator, the analytics and the Python worker that prepares them after every run, and the research on validation, risk and regimes; [d4-address-space](engine/reports/2026-11-22/d4-address-space.md), the analysis child's address space on `beonedge` (D4); [spike-tests](engine/reports/2026-11-29/spike-tests.md), D38's spike score on the archive: the trades it takes, a random-entry null, the rise each threshold needs and ATM IV after a spike; [one-book-and-exits](engine/reports/2026-11-30/one-book-and-exits.md), one algorithm for both credits and Fibonacci trailing exits against random entry; [exit-matrix](engine/reports/2026-11-30/exit-matrix.md), fifteen exits for the spike credits on the test stack; [chain-deltas](engine/reports/2026-12-01/chain-deltas.md), why the option chain's deltas read unknown, counted by cause on six days (D52); [rate-import-plan](engine/completed/rate-import/rate-import-plan.md), the repo rate imported from RBI's figures (D76), with [its evidence](engine/reports/2026-12-08/d76-rate-import.md) |
| [engine/next/span-margin-plan.md](engine/next/span-margin-plan.md) | the backtest engine | **built to task 9** (2026-11-24): C2; its evidence on `beonedge` and its gate wait on the operator | the plan for return on the margin the positions blocked: the exchanges' daily SPAN and ELM files, what `M_t` means, how a view gets its margin without a rerun |
| [strategies/](strategies/README.md) | **the strategies** | none yet | one folder per strategy, each with its own `decisions.md`, `questions.md`, `build-log.md`, `next/`, `completed/`, `reference/` and `reports/` |

**Since 2026-11-04 the decisions, the questions, the build logs and the code-check record are records** in `records/`, changed only through tally (RULES.md "Updating the docs"); the Markdown files of those names are frozen at that import, and `tally buildlog render` and `tally checks render` give them as a reader would read them.

**The code as last verified** is `records/checks.json`: the code fingerprint, every check's result, every suite's count, and each module's files, coverage, tests and open gaps. It is replaced whole after each verified code change, never appended to; while its fingerprint matches, it is the verification, and nothing is re-run (RULES.md "The code-check record"). [code-checks.md](code-checks.md) is that record as it stood at the import, at `58b59d3`; the record now stands at `70a10ab4`.

**Moving a document.** When a plan in a `next/` folder is built, `git mv` it to the same group's `completed/<topic>/`, update its status line and the index that lists it (this file, or the group's front page), and name the commits in the group's build log. A report is never rewritten.

## plans/: planned

| document | what it is for |
| --- | --- |
| [decisions.md](plans/decisions.md) | **What is decided for the platform,** and **the map of every group's decisions file.** PRJ the platform, SAF safety, STK the stack, ACC accounts and access, DEP deployment and the edge, REL releases and CI, DOC the documents. Read whole at the start of every session, then the group's file. |
| [questions.md](plans/questions.md) | **What is open for the platform:** nothing; rows 30 (PRJ-8) and 31 (REL-3: parallel tracks) were answered on 2026-10-30, and rows 1, 8, 21 and 22 on 2026-10-29. Row 32, the market data library's, was answered on 2026-10-31 (FEED-3, FEED-4); rows 28 and 33 to 35 were answered on 2026-11-03 (the market data library's SRC-7, the engine's SIM-6, SIM-7 and SPEC-5), and rows 36 to 52 on 2026-11-04 and 2026-11-05. A new question takes the next row in `records/questions.json`. |
| [build-log.md](plans/build-log.md) | **What is built,** newest last: P0, the foundations; P0a, the VPS provisioned; P0b, the remote; P0c, the plans; P0d and P0e, the operator's answers; P0f, the readiness review, the edge and a placeholder; A0, the workspace and CI; A0a, its review's corrections; A2, the platform's part of A2 (the market data library's log holds the milestone); A2a, the operator's answers of 2026-10-30; A2b, the scope applied to the plans and the parallel build's plan; A6, the service, minimal, and A7, the dashboard, minimal, with Stage A's gate evidence (the `product` track). Frozen at its import; B8 and B9 are in `records/buildlog.json`. |
| [strategy-space-plan.md](plans/strategy-space-plan.md) | **The map:** what is being built, which plan covers which part, the order and the gates. |

### plans/next/: decided, not built

| document | what it is for |
| --- | --- |
| [architecture.md](plans/next/architecture.md) | **The backbone:** containers, crates, modules, flows, storage/security/resources and release settings. Kept current with the code. |
| [build-order.md](plans/next/build-order.md) | **For the coding agent:** stages and each milestone's deliverables, tests and evidence. Stages A and B are built; what came after is in tally's ledger and on [the board](plans/next/board/README.md). |
| [build-prompts.md](plans/next/build-prompts.md) | **For the operator:** the short prompts that start the coding agent on a stage or a milestone, and the standing orders the agent reads first. |
| [parallel-build.md](plans/next/parallel-build.md) | **For the operator and three coding sessions at once:** A3 to A7 and Stage B split into the tracks `data`, `engine` and `product`, each with its tasks in order, the files and migration numbers it owns and what it needs from the others; the interfaces fixed before coding; who edits each shared file and when; worktrees on `track/<name>` branches landed by fast-forward; one prompt per track and one for the stage gate. Approved 2026-10-30 (row 31). |
| [data-model.md](plans/next/data-model.md) | The Postgres tables, the files under `/app/data` and their Parquet schemas, configuration and limits. |
| [http-api.md](plans/next/http-api.md) | The dashboard's API: every route, the error envelope, paging, replays and job progress over server-sent events, rate limits. |
| [dashboard.md](plans/next/dashboard.md) | The dashboard as built, rebuilt by D3 and given its menu and look by D9: the shell with every page in its menu, breadcrumbs and search, the home and the lists, every page and its tabs, the builder and both setups with their section index, results and their adjustment without a rerun, where every chart sits, sharing, who sees what and the read-only line (UI-5), the replay viewer, the admin pages; libraries, the two themes (UI-2, UI-3), the desktop only (UI-4), no `px` (UI-1) and the rule that nothing renders per frame. |

### plans/reference/: facts from outside

| document | what it covers |
| --- | --- |
| [indian-market-costs-and-contracts.md](plans/reference/indian-market-costs-and-contracts.md) | STT, exchange charges, SEBI fee, stamp duty, GST, brokerage, lot sizes, expiry days, tick sizes and session hours, with their history since 2024-10 and their official sources; a worked charge example. Seeds the admin tables, unverified until the operator confirms (SIM-4). |

### completed/: built

| document | what it is for |
| --- | --- |
| [accounts-and-access.md](completed/accounts/accounts-and-access.md) | Cloudflare Access then the app's own login, roles and per-user isolation, the admin and its pages, passwords and sessions, the feed's service tokens. Built in A6, B9, B10 and B8. |
| [dashboard-overhaul.md](completed/dashboard-overhaul/dashboard-overhaul.md) | D3's plan, approved with its mockups on 2026-11-22: the information grouped into categories, the pages and their navigation, the look. Built in D3. |
| [navigation-overhaul.md](completed/navigation-overhaul/navigation-overhaul.md) | D9's plan, approved with [its mockups](completed/navigation-overhaul/navigation-overhaul-mockups/) on 2026-11-23 (UI-2): every page in the side menu or below one in its breadcrumbs, search, the dashboard home and the Analyses list, the Terminal and Studio themes. Built in D9, for the desktop only (UI-4). |
| [chart-levels.md](completed/chart-levels/chart-levels.md) | D43's plan: what the engine holds at each second drawn on the replay's charts, never ahead of it and never stored (UI-13): each position's box with its stop, target and R:R, the book's box on Strategy MTM, the levels it waits on, each condition's lines with the one in force and what fired, and the rungs of a `first_known` ladder. Built in D43; its stream measured in [d43-levels](engine/reports/2026-11-30/d43-levels.md). |
| [option-simulator.md](completed/option-simulator/option-simulator.md) | E3's plan of 2026-12-11 (PRJ-11 to PRJ-16): the Simulator page, a replay with no strategy traded by hand, its manual book, payoff, Greeks, charts and alerts. Built in E3; the user's guide is [manual/simulator.md](manual/simulator.md). |

## manual/: operating

The dashboard also serves `getting-started.md`, `strategies.md`, `expressions.md`, `sweeps.md`, `simulator.md` and `claude.md` at `/docs`, read whole into its build, for anyone who passes Cloudflare Access, with no app account, and with a Copy all button (the operator, 2026-11-30).

| document | what it covers |
| --- | --- |
| [containers-and-deployment.md](manual/containers-and-deployment.md) | The box as verified on 2026-10-28, the directories that need sudo, the tunnel rule, DNS, the nginx site, the three Cloudflare Access applications and the service tokens, and the first deploy. |
| [underlyings.md](manual/underlyings.md) | What can be backtested (PRJ-9): the catalogue of underlyings that both APIs answer, its reasons and what the operator does about each, and how a new index tickvault saves shows up. Served by A6 (the dashboard's API) and B10 (the market data API). |
| [feed-api.md](manual/feed-api.md) | The market data API as built: authentication, routes, formats, limits, `ssp-feed check` and every documented example. |
| [test-stack.md](manual/test-stack.md) | The test stack on `beonedge` (DEP-10, DEP-11, DEP-12): compose project `ssp_test` beside the live stack and apart from it, its gate, loading a build, driving its API from its worker, what it reads of the live stack, and what it was proven to do. Built in D46. |
| [getting-started.md](manual/getting-started.md) | The Docs page's first manual, for every user: what StrategySpace is, its pages as the side menu names them, a first strategy, run, result, replay, comparison and sweep, and how fills, slippage, charges, margin and unknown numbers are treated. |
| [strategies.md](manual/strategies.md) | The strategy document the New strategy page writes, opening with a whole document: every field, its allowed values and units, the strike rules, leg and overall risk, re-entry, the entry kinds, exit conditions, run settings and the validation codes. |
| [expressions.md](manual/expressions.md) | The expression language of condition entries and exit conditions: syntax, types and units, every variable and contract field, every indicator and function the engine accepts (the spike score among them), which arguments a parameter may set, general worked examples (a premium-jump straddle, a future EMA crossover with an ATR stop, an opening-range breakout, an RSI condition with a VWAP filter, a `first_known` ladder) and what it cannot express. |
| [sweeps.md](manual/sweeps.md) | Parameters and sweeps: declaring them, grid and random sweeps, objectives, walk-forward and the hold-out, the trial ledger, every validation figure and how to read it, and a worked example from a sweep to a hold-out, with a random-entry null built by hand. |
| [simulator.md](manual/simulator.md) | The option simulator page (E3) for every user: opening a day, moving through it, orders and exits at the day's prices, positions, export and import, the payoff, POP and Greeks and how each is worked out, the charts, alerts and activity. |
| [claude.md](manual/claude.md) | Connect Claude (E28), for every user: what the MCP server at `/api/mcp` lets Claude read and what it cannot do, asking the admin for a connection, connecting Claude Code, claude.ai and the Claude apps, what each refusal means, and stopping a connection. |
| [../release_manager/README.md](../release_manager/README.md) | The release pipeline and `status.sh`. |
| [../release_manager/stacks/strategy_space/APP_GUIDE.md](../release_manager/stacks/strategy_space/APP_GUIDE.md) | Operating the stack on the VPS by hand: what runs, its mounts, rebuilding the replay store. |

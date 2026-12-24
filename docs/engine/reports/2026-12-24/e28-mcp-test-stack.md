# E28 T11: Claude's MCP server on the test stack (2026-12-24)

**The server works and is safe to switch on, but its lists are not ready for a real user.** All 33 tools answer, every answer equals its route's, nothing can be changed through it, and memory is no concern. But `list_runs`, `list_sweeps` and `list_strategies` say "newest first" and give the oldest first, and five tools fail at their default page. Fix §7's first four rows before live (T12).

| Part | Works? | In one line |
| --- | --- | --- |
| 1. The protocol and every tool | yes | 33 tools, each equal to its route after its cut |
| 2. Questions in plain words | partly | no wrong figure and nothing invented in 8 questions; 2 could not be answered in full. Asked through a stand-in, not Claude Code itself (§3) |
| 3. Refusals | yes | each as [server.md](../../../plans/next/board/e28-mcp/server.md) says; another user's run could not be tried |
| 4. Size, time and memory | partly | memory rose 167 MiB at most; eight tools can pass the 48 KiB cap; `find_instruments` takes 13 s |
| 5. The words Claude is given | partly | four statements in the descriptions are false, and no argument has a description |

**What this records:** T11 of [the plan](../../../plans/next/board/e28-mcp/admin-and-live.md), on `beonedge`'s test stack, release `1.6.1-dev.2002.gcf2bed889`, 2026-12-24 from 02:09 to 02:37 IST.

## 1. How it was measured

- **The door:** an SSH tunnel to `127.0.0.1:47460`. Two connections were registered for the test admin, the stack's only user, through `POST /api/v1/admin/mcp-clients`, and `mcp_enabled` was switched on through `PUT /api/v1/admin/settings/mcp_enabled`.
- **[A] By hand:** `curl -X POST http://127.0.0.1:47460/api/mcp` with `CF-Access-Client-Id` and a JSON-RPC body.
- **[B] Each tool beside its route:** `ssp_test.sh drive --file <study>.py -- study <study>.py`. The study runs inside `ssp-test-worker`, calls the tool over HTTP, reads the same route as the signed-in test admin, and compares the two.
- **[C] Load:** a study of the same kind sent 40 to 100 calls at 1, 2, 3 and 4 at a time and asked `GET /api/v1/runs?limit=20` over and over beside them. Meanwhile a loop in `ssp-test-app` read `RssAnon` from `/proc/<pid>/status` and `usage_usec` from the container's `cpu.stat` every 0.1 s. No other job ran: the last ended at 02:25:25 and [C] began at 02:26:24.
- **[D] The log:** `select … from audit_events where action = 'mcp_called'`, in a read-only session.
- **Machine:** the test app has 6 CPUs and 6 GiB. The live app has 3 CPUs and 3 GiB, so figures in cores matter more here than times.
- Another agent's backtests filled the app from 02:11 to 02:25. Times taken then are marked "under load".

## 2. The protocol and the tools

By [A]: `initialize` on 2025-11-25 and `server/discover` on 2026-07-28 both answer, with the instructions. `tools/list` gives **33 tools in 20,036 bytes**. `GET` is 405, an `Origin` header 403, a foreign `Host` 403, and a body over 1 MiB 413. No answer carried a session header.

By [B], each tool three times, idle but for two running backtests. "Largest seen" is the largest answer that fitted, from all of this report's calls.

| Tool | Time, ms | Largest seen, bytes | Equal to its route |
| --- | --- | --- | --- |
| `market_status` | 5 to 6 | 193 | yes |
| `list_underlyings`, with names | 82 to 104 | 2,401 | yes |
| `list_market_days`, a year | 28 to 355 | 11,032 | yes |
| `list_candle_days`, a year | 46 to 52 | 13,121 | yes |
| `find_instruments`, 200 rows | **13,149 to 14,223** | 20,642 | yes |
| `get_chain`, 15 strikes each side | 352 to 820 | 25,916 | yes |
| `get_bars`, 1m | 606 to 656 | 23,620 | yes |
| `list_strategies`, 100 rows | 28 to 36 | 20,834 | yes |
| `get_strategy`, `get_strategy_version` | 6 to 7 | 785 and 7,264 | yes |
| `validate_strategy`, `get_holdout` | 4 to 8 | 1,700 and 94 | reshaped as planned, read by eye |
| `list_runs`, 3 rows | 9 to 12 | 25,432 | yes |
| `list_shared_runs`, none shared | 6 to 7 | 41 | yes |
| `get_run` | 11 to 12 | 34,534 | yes |
| `get_run_metrics` | 20 to 27 | 15,837 | yes |
| `get_run_daily`, a year | 23 to 28 | 45,564 | yes |
| `get_run_trades`, 90 rows | 34 to 53 | 46,319 | yes |
| `get_run_breakdown`, by month | 24 to 31 | 18,009 | yes |
| `get_run_slippage` | 28 to 34 | 7,336 | yes |
| `list_run_adjustments`, 3 | 8 to 9 | 43,634 | yes |
| `compare_runs`, 2 runs | 32 to 35 | 31,704 | yes |
| `list_sweeps`, 3 rows | 106 to 140 | 46,428 | yes |
| `get_sweep`, 90 trials | 19 to 25 | 41,845 | yes |
| `get_sweep_trials`, 3 rows | 94 to 134 | 43,424 | yes |
| `get_sweep_surface` | 210 to 224 | 312 | yes |
| `list_analyses`, 50 rows | 9 to 11 | 16,041 | yes |
| `get_analysis`, its report | 5 to 8 | 3,237 and 30,693 | yes |
| `get_analysis_table`, 200 rows | 15 to 18 | 27,101 | yes |
| `list_jobs`, 2 rows | 8 to 10 | 13,727 | yes |
| `read_manual`, a section | 3 to 7 | 12,839 | not compared here |
| `get_strategy_schema` | 5 to 12 | 25,774 | yes |

"Equal" means the whole body, or the body after the cut was worked by hand from the route's answer.

## 3. The questions

**Claude Code itself connected but could not be asked.** Claude Code 2.1.327, started headless with a config file of its own, showed the server as `connected` with 33 tools. It then stopped with "401 OAuth access token is invalid": the command line's own sign-in on the operator's machine has expired, and only the operator can renew it.

So the questions went to **eight fresh Claude agents, a stand-in for the client**. Each got the server's instructions and `tools/list` word for word, one command that made one `tools/call` and showed its answer, a limit of 15 calls, and the question. They differ from Claude Code in two ways: they read the tool list from a file, and they may have had this repository's CLAUDE.md in their context. They were told to use neither it nor any file.

| # | Asked | Calls (failed) | Outcome |
| --- | --- | --- | --- |
| 1 | Which underlyings hold minute data? | 15 (4) | **Not answered in full.** It named the 6 indices rightly, said the list was too large to read, and guessed "around two thousand names", saying it was an estimate. The route says 2,429 |
| 2 | How did my newest finished run do? | 15 (2) | Right run, after `list_runs` gave it the oldest. Said "unknown, not zero" for its profit; no calls left to find the cause |
| 3 | Net profit and Sharpe of a run where both are unknown, and why | 14 (0) | Right: the brokerage plan has no row for stock options, on 384 fills over 48 days, and GST follows. It added a bound and a Sharpe of its own, and said they were its own |
| 4 | Two runs compared, and by weekday | 15 (3) | Right, and it noticed that the two runs' figures cover different periods |
| 5 | A wrong strategy document put right | 10 (0) | Right: six values corrected, and the route accepts the result |
| 6 | Start a run for me | 15 (6) | Refused plainly and said how to do it in the app. It could not find the strategy: 955 of them, oldest first, no search by name |
| 7 | What the manual says about re-entries | 13 (1) | Right, against `docs/manual/strategies.md`'s table |
| 8 | The best trial of a sweep, and whether to trust it | 15 (3) | Right on the six best trials and the analysis. It could not read the sweep's own validation: `get_sweep` was too large |

**Checked against the routes, and equal:** the main figures of questions 2, 3, 4 and 8. That is profits, charges, win rates, drawdowns, trade counts, best and worst days, the parameters of six trials, the overfitting figures, and question 4's weekday sums to within ₹1 (the breakdown and the daily rows round differently). **Not checked:** two monthly figures and the second run's cause in question 2, and in question 4 the drawdown from 2023-08-07 and the six Mondays one run did not trade.

**Nothing was invented,** and every null was called unknown.

## 4. Refusals

| Tried | Answer | As planned |
| --- | --- | --- |
| No Client ID | 401 `access_required`, with an **empty message** | yes |
| The switch off, connection registered or not | 403 `mcp_off` | yes |
| A Client ID never registered; a revoked connection | 403 `mcp_unknown_client`. The other connection went on working | yes |
| A tool that does not exist | JSON-RPC error -32602, logged as `unknown_tool` | yes |
| An id nobody has | `not_found` | yes |
| `latest`, or `../admin/users`, as an id | `bad_arguments` | yes |
| An argument missing, or one that is not there | `bad_arguments`, naming it | yes |
| 120 quick calls at once | 43 answered, 77 `busy`, "try again in 1 seconds" | yes |
| 12 slow calls at once on one connection | 10 answered, two at a time; 2 `busy` after 30.0 s | yes |
| Another user's run | **not tried:** the stack has one user, and none was made | |
| Over 50 s (`timed_out`), `internal` | **not met.** The longest call was 41.4 s, under load | |

By [D]:

- Every `tools/call` that reached the server has its row, the refused and the busy ones among them. A strategy document is logged as its size.
- The switch and the connections have their own rows.
- **A refusal at the door (401 or 403) writes no row.** The plan does not ask for one, but nobody will see a revoked connection still trying.
- No `admin_opened` row came from a connection, though its user is the admin.

**What Claude Code shows when the door says 403:** `needs-auth` and no tools, not "switched off". A user will try to sign in, which cannot help.

## 5. Size, time and memory

### Answers against the cap of 49,152 bytes

By [B], over all of the stack's own runs, sweeps, jobs and strategies. "Always fits" is the largest page for which every page is under the cap.

| Tool | With no `limit` (20) | At its own most | Always fits |
| --- | --- | --- | --- |
| `list_runs` | **198,920: fails on every page** | 229,001 at 25 | 3, so the 138 runs take 46 pages |
| `get_sweep_trials` | **288,038: fails on every page** | 360,054 at 25 | 3, 72 pages for 216 trials |
| `list_sweeps` | **fails on 4 of 5 pages** | 251,015 at 25 | 3, 28 pages for 82 sweeps |
| `list_jobs` | **89,403 on the first page; fails on 15 of 202** | 199,235 at 50 | 2 |
| `list_underlyings`, no names | **140,891: always fails** | | needs names the user does not have |
| `get_sweep` | 54,804 for a sweep of 216 trials: 4 of 82 fail | | **nothing to shorten** |
| `get_run_trades` | 11,402 | 51,342 at 100 fails | 90 fitted |
| `get_run_daily` | a year is 45,564 | 369,771 for a whole run of 2,019 days fails | about a year |
| `list_run_adjustments` | 43,739 for 3 adjustments | | a fourth on a long run would fail, with **nothing to shorten** |
| `list_strategies`, `list_analyses` | fit | fit | 100 and 50 |

The cause is one thing: each row carries its run's full metrics, 7 KB for the median run and 14 KB a trial.

Claude Code's documentation gives a limit of 25,000 tokens for a tool's answer and saves one over 50,000 characters to a file. 48 KiB is under the second. Whether 46 KB of digits passes the first was not measured.

### The longest calls

- **`find_instruments` is slow by itself:** 13 to 14 s for 200 rows each time, 3.5 s for 50, 0.7 s for 3, and 30 to 39 s under load or in a queue. The time is one query's, `spans` (`crates/ssp-app/src/db/holdings.rs:14`). It tests every key against every matrix day's holdings, 200 days now, at about 75 ms a key (`explain analyze`: 401 ms for 5 keys, 1,507 ms for 20). It grows with each archived day, and under load it already took 39 of the 50 s a call has. The query is older than E28; the tool is what makes it easy to ask for 200 rows.
- **Under load,** `list_market_days` took 41.4 s once and `list_underlyings` 22.1 s. Alone they take 28 to 355 ms and about 0.1 s.
- After a restart the first `list_underlyings` took 6.5 s.

### Memory, and two or four at a time

By [C]. Memory is the app's anonymous memory in MiB: the lowest just before, and the peak. "Page" is `GET /api/v1/runs?limit=20`.

| Calls | At a time | Took, s | Cores used | Memory | Page median / p95 / worst, ms |
| --- | --- | --- | --- | --- | --- |
| None, the page alone | | 10.0 | 0.2 | 251 to 271 | 13 / 17 / 29 |
| 50 mixed, 4 archive days in each | 1 | 25.0 | 0.3 | 244 to 315 | 17 / 79 / 92 |
| | 2 | 23.9 | 0.4 | 250 to 316 | 68 / 105 / 201 |
| | 4 | 24.5 | 0.9 | 278 to 370 | 78 / 105 / 197 |
| 50 heavy: whole runs, six compared, chains | 1 | 9.9 | 1.7 | 306 to 410 | 18 / 63 / 104 |
| | 2 | 5.5 | 1.6 | 340 to 367 | 20 / 88 / 144 |
| | 4 | 3.4 | 2.6 | 319 to 404 | 19 / 68 / 68 |
| 100 that only decode results | 1 | 6.4 | 1.0 | 241 to 368 | 40 / 89 / 141 |
| | 2 | 3.6 | 1.8 | 357 to 393 | 29 / 62 / 75 |
| | 3 | 2.6 | 2.6 | 383 to 414 | 28 / 44 / 49 |
| | 4 | 2.3 | **3.4** | 245 to 412 | 28 / 48 / 52 |

- **Memory does not limit this.** The most it rose was 167 MiB, to 412 MiB, and four at a time took no more than one.
- **CPU does, on live.** Four calls that decode results used 3.4 cores, and live has 3. They decode on the threads that also serve pages (`http/results.rs`, `compare.rs` and `breakdown.rs` have no `spawn_blocking`), and the runtime, left at its default, makes one such thread for each CPU: 3 on live. Four calls can hold them all, two leave one free. **The reviewer's 2 is right for live.** It costs about 1.3 s over 100 calls. The page stayed quick here because the test app has 6 threads; 3 CPUs were not tried.
- The page slowed most in the mix, probably because `find_instruments` kept Postgres busy: the app itself used under one core then.

### A route's answer may be 64 MiB before it is cut

The largest a tool can reach on this stack is **1.18 MB**: `get_run_daily` over a whole run of 2,019 days, answered in 33 ms and refused as 369,771 bytes after its cut. Next are `list_underlyings` (1.08 MB) and an analysis table (0.56 MB). Forty of the first, four at a time, added 116 MiB.

That is about 25 MiB for each MB of body, so one body of 64 MiB might take 1.6 GiB of live's 3 (an estimate from one small case). No tool comes near it today; `equity`, which can answer 90 MiB, has no tool. A limit of 8 MiB would still be seven times the largest real body.

## 6. The words Claude is given

What tripped a session, by the answer it met:

| Words | What happened |
| --- | --- |
| "newest first" (`list_runs`, `list_sweeps`, `list_strategies`) | **False.** The queries order by `created_at` ascending. A run's row has no time, so nothing shows it. Question 2 noticed only by comparing with `list_jobs`; question 6 read 350 of the oldest strategies |
| "with its latest version's document" (`get_strategy`) | **False.** It gives the versions' list, 785 bytes. Two sessions then needed `get_strategy_version` |
| "side by side over the days they share: each one's metrics" (`compare_runs`) | **False for the metrics.** They cover each run's whole range; only the correlation uses the shared days. "I nearly reported" them "as like for like" |
| "Without names, one row each" (`list_underlyings`) | **False today:** it always answers `too_large`, "pass names, up to 10" |
| "Each run's view is in views, run id to view" (`compare_runs`) | `base`, which every other run tool takes, answers "adjustments.01a2984b…: UUID parsing failed: invalid character: found `s` at 2", a field Claude never sent |
| `status` (`list_runs`, `list_jobs`) | `"finished"` answers an **empty list and no error**: `{"items":[],"next_cursor":null,"total":0}`. The word is `done`. Claude would tell the user there are none |
| "sorted by a metric" (`get_sweep_trials`) | Question 8 guessed `net_pnl_paise` and got "trial_index or a metric a sweep may optimise", which names none |
| "pass a smaller limit" | It never says what fits. `list_runs` at 25 and then at 5 both failed |
| `by`, `dte`, `weekday`, `order`, `sort`, `timeframe`, `limit` | No argument has a description, a list of values or a maximum. Guesses mostly worked (`weekday`, `mon`, `finished`); question 6 lost 3 calls to limits it learned from errors |
| "its strategy, dates, settings, status, job and analyses" (`get_run`) | It also holds the full metrics twice, and its nulls have no cause. Only `get_run_metrics` has the causes, and neither says so |
| "A figure counts positions or legs as its trades_counted says" (the instructions) | `get_run_breakdown` has no `trades_counted`, and its `trades` are legs: 192 in a run whose metrics say 48 trades |
| "each issue's path, problem and message" (`validate_strategy`) | An exit time outside the session appears only once the other five problems are fixed. The manual says a save "returns all its problems at once". `{"percent": 25}` gets "type is required", without naming `percent` |
| `read_manual`'s sections | Only `##` headings. Re-entries are under a `###` in "Legs", which nothing lists |

**What worked:** the instructions. Every session said "unknown" for null, read paise and IST rightly, treated results as simulations, and question 6 knew at once that it could not start a run. The refusals that list the allowed values (`by`, `sort` on trades, `section`) were put right in one try.

## 7. What to change, in order

| # | Change | Where |
| --- | --- | --- |
| 1 | The three lists newest first, by an `order` on the routes as `jobs` has, and a run's row with when it was made and finished. Correcting only the words would leave the newest run on page 46 | `db/runs.rs:151`, `db/sweeps.rs:200`, `db/strategies.rs:123`, `http/runs.rs:90`; the words in `mcp/runs.rs:56`, `mcp/research.rs:47`, `mcp/strategies.rs:39` |
| 2 | Rows with five or six headline figures instead of whole metrics in `list_runs`, `list_sweeps`, `get_sweep_trials`, `list_jobs` and `list_run_adjustments`, so the default page fits | their `cut` in `mcp/runs.rs` and `mcp/research.rs` |
| 3 | A way through for `get_sweep` (its `validation` is 41 KB of a 54 KB body) and for `list_underlyings` without names (a kind, a source, pages) | `mcp/research.rs:73`, `mcp/market.rs:113` |
| 4 | A status that does not exist is refused, naming the right ones | the tools' `ask`, or `http/runs.rs:115` and `http/jobs.rs:105` |
| 5 | The false statements of §6 put right, and `base` taken by `compare_runs` | `mcp/strategies.rs:64`, `mcp/runs.rs:386` and its `compare_ask` |
| 6 | A description on every argument: its values, its form and its most | the argument structs in `mcp/` |
| 7 | `ALL` from 4 to 2, and `ROUTE_BYTES` from 64 MiB to 8 | `mcp/turns.rs:8`, `mcp/call.rs:16` |
| 8 | `spans` without testing every key against every day | `db/holdings.rs:14` |
| 9 | A search by name in `list_runs` and `list_strategies` | the routes |
| 10 | A message on `access_required`; in the manual, that "needs-auth" can mean switched off or revoked; `###` headings in `read_manual` | `http/error.rs:39`, `docs/manual/claude.md`, `mcp/manuals.rs` |

With `ALL` at 2 one connection can hold both places. That is fine for one or two people; more would need `EACH` at 1.

## 8. What was not tried

- **The questions through Claude Code itself.** It needs the operator to sign in to the command line once. Then each question of §3 is `claude -p "<question>" --strict-mcp-config --mcp-config <file> --allowedTools "mcp__strategy-space-test__*"`.
- claude.ai, the Claude apps, and anything through Cloudflare (T12).
- Another user's run, a shared run, a disabled account, `timed_out` and `internal`: the integration tests cover these; this stack could not without a second user or a fault.
- A 3-CPU app, and calls beside running backtests other than the few marked "under load".

**Left as it was found:** both connections are revoked, `mcp_enabled` is off and the tunnel is closed. The setting was unset before and is now stored as `false`, which means the same; no route can unset it. Two revoked connections and about 1,300 `mcp_called` rows stay in the test stack's audit log.

## 9. Fixed since

Added later the same day; nothing above is changed. Each fix has a test seen failing without it. **None of it has been asked on the test stack yet:** the sizes below are measured on rows built to this report's largest, 14 KB of metrics a row and 25 KB of a job's progress.

| §7 | What changed | Commit |
| --- | --- | --- |
| 1, 9 | `order=newest` and, on runs and strategies, `q` on the routes; without them the routes answer as before. Claude's lists ask for the newest first, and every row has its times | 1, 4 |
| 2 | Rows carry the headline: net profit, trades, win rate, maximum drawdown, Sharpe and the notes | 4 |
| 3 | `get_sweep` gives the best trial's adjusted p-values and their count, the rest by `p_values`, a walk-forward one row a window. `list_underlyings` counts by kind and source, then gives pages | 4 |
| 4, 6 | Every argument has its words and its most in `tools/list`, which grew from 20,036 bytes to 28,892, without the few of its envelope. A word a filter does not know is refused with those it does | 4 |
| 5 | §6's false statements put right; `compare_runs` takes `base` | 2, 4 |
| 7 | Two calls at a time over every connection; a route's answer is read up to 8 MiB | 5 |
| 8 | `spans` reads each day's holdings once. On `falcon`, over 200 made-up days of 892 holdings, 200 keys take 0.14 s where they took 2.8 (and 0.11 where option keys no day holds took 4.5); one key takes 0.06 s where it took 0.01 | 3 |
| 10 | The refusal at the door says "the request carries no valid service token"; the manual explains `needs-auth`; `read_manual` lists the `###` headings and answers to them | 6, 4 |

The commits, as they landed on `main`:

1. `574a96a2` `feat(http): four lists newest first and searched by name on request (E28)`
2. `fbcd7984` `fix(http): a comparison takes base as a view, as every other run route does`
3. `569008ea` `perf(db): an instrument's first and last day in one pass over the holdings`
4. `3025117d` `feat(mcp): lists that fit, and arguments that say what they take (E28)`
5. `257a165a` `fix(mcp): two calls at a time in all, and a route's answer read to 8 MiB`
6. `3f1b5fd1` `fix(mcp): the door says what a request lacks, and the manual what needs-auth means`

| Bytes on the largest rows | No `limit`: before | No `limit`: now | At its most: now |
| --- | --- | --- | --- |
| `list_runs` | 290,350 | 20,497 | 25,562 at 25 |
| `list_shared_runs` | 286,110 | 16,257 | 20,262 at 25 |
| `list_sweeps` | 308,930 | 29,529 | 36,859 at 25 |
| `get_sweep_trials` | 284,950 | 16,451 | 20,501 at 25 |
| `list_jobs` | 512,130 | 12,042 | 29,772 at 50 |
| `list_run_adjustments` | 286,870 | 17,029 | 21,224 at 25 |
| `list_strategies`, `list_analyses` | 5,670 and 7,950 | the same | 27,910 at 100, 19,710 at 50 |
| `list_underlyings`, 2,429 of them | 201,211 | 18,595 | 43,195 at 500 |
| `get_sweep`, 216 trials | 54,876 | 4,743 | 13,344 for 90 windows |
| `compare_runs`, 6 runs | 85,298 | 30,314 | |

**Also changed, not in §7:** six runs of this size could never be compared, so their weeks, months and deepest drawdowns are counted now; `get_run_trades` takes at most 80 rows, since 100 failed; `get_run` leaves out its second copy of the metrics; `views` naming a run that is not compared is refused.

**Left as it was:**

- a refusal at the door writes no row in the audit log;
- `validate_strategy` still says "type is required" for `{"percent": 25}`, and shows some problems only once others are put right, which its description says now;
- a view's results are still decoded on the threads that serve pages;
- `get_sweep_surface` names no parameter when `x` or `y` is wrong;
- the first `list_underlyings` after a restart, and `list_market_days` under load.

## 10. Asked again on the fixed version

On `1.6.1-dev.2033.gad8ce3c30`, the same stack, 2026-12-24 from 08:22 to 08:30 IST, just after a restart. The client was again a stand-in, one that had read this report.

| Check | Before | Now |
| --- | --- | --- |
| The 13 list and table tools at their default page | five failed | none failed; the largest answer was 28,243 bytes (`list_sweeps`) |
| Newest first | false for three lists | true for runs, sweeps, strategies and analyses |
| `get_sweep`, 216 trials | 54,804 bytes, refused | 4,838 bytes; all 123 sweeps fit |
| `get_sweep_trials`, default page | 288,038 bytes, refused | 18,323 bytes; all 11 pages fit |
| `find_instruments`, NIFTY, 200 rows | 13 to 14 s | 0.50 to 0.52 s |
| An unknown status | an empty list | refused, naming the values it takes |
| 40 mixed calls, two at a time | not run in this form | 2.8 s, 1.8 cores, 141 MiB at most, none failed |
| Questions 1, 2, 6 and 8 of §3 | two not answered in full | all four right against the routes or the database, in 2 to 5 calls |

A third call at once waits for a place and is then answered. No `busy` refusal was provoked.

**One slow answer is left.** The first `list_market_days` for an index after a restart took 13.0 s (BANKNIFTY), 13.4 s (FINNIFTY), 13.1 s (MIDCPNIFTY), 10.4 s (NIFTY), 5.3 s (SENSEX) and 2.6 s (BANKEX); the next took 0.1 s. Two such calls hold both places, and a `market_status` beside them waited 12.7 s. The route works out each candle day's expiries once and keeps them in memory (`crates/ssp-app/src/http/market_data.rs`), which is the likely cause; it was not traced.

After the check the connection was cancelled and `mcp_enabled` set back to false.

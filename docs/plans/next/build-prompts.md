# Build prompts

**Status: written 2026-10-29 for the operator to hand to the coding agent.** The prompts are short so they can be sent from a phone; the standing orders in §1 carry the rules, and the agent reads them first every time. The order and the milestones are [build-order.md](build-order.md)'s; this page only says how to start each one.

## 1. Standing orders (the agent reads these before any milestone)

1. **Read** what [RULES.md](../../../RULES.md) "Preparing context" lists, then [build-order.md](build-order.md), [architecture.md](architecture.md) (every name is fixed there) and the plans the milestone names. Where documents disagree, settle it once with RULES.md's Authority table.
2. **Find where the build stands** from `git log` and the build logs, and what is verified from [docs/code-checks.md](../../code-checks.md): while its fingerprint matches, re-run none of its checks. Never redo a finished milestone; finish your own half-done one first (another track's is not yours).
3. **Tests first, in `tests/`** (rule 12): write the failing test, see it fail, then the code. Coverage at or above 80%, measured once per milestone (`cargo llvm-cov`, `pytest --cov`, Vitest's coverage). Never weaken a failing test.
4. **The code's rules:** no comments in source (rule 11); no `#[allow]` and every field wired (rule 15); files under 400 lines, 800 at most (rule 14); no invented defaults (rule 7); unknown stays unknown (rule 5); no look-ahead (rule 6).
5. **Commits:** one per task, on `main` when working alone, or on your track's branch `track/<name>`, landed on `main` by fast-forward ([parallel-build](parallel-build.md) §5), each compiling and passing on its own; a conventional subject; the body is the log; the operator's git identity only, no attribution or co-author lines (rule 16). **Never push**: the operator pushes.
6. **Never:** an order path (rule 1); a deploy, an export or a `sudo` (rule 2); reading any `.env` (rule 3); a write to the archive or to tickvault's live folder (rule 4); a docker command on `beonedge` outside the names `strategy_space` and `ssp-*` (rule 8).
7. **Evidence on `beonedge`** (when a milestone asks for it) runs in a throwaway container named `ssp-check-<milestone>` from the `ssp-app` image: built locally, loaded with `docker save … | ssh beonedge docker load`, run `--rm --user 10001:10001 --network none` with the archive mounted read-only, executing the headless runners `ssp-app check decode`, `check scan` (`check register` until E9), `check run`, `check store` or `check signature` ([architecture](architecture.md) §2), the image removed afterwards. **At any time** (PRJ-10): a check may read the finished archive on `/srv/data`, because tickvault only saves data, so evidence need not wait for the close. A session's own day reaches the archive at its close, so a check reads only finished days. PRJ-6's hold on the app's jobs is not touched. Record the command, the machine and the numbers (rule 19).
8. **When a plan is silent or wrong,** settle it with RULES.md's Authority table and rule 10. A builder's choice is made and recorded in one line under the build log's "Decided". An operator's choice gets a question row through `tally question add`, which takes the next number (none is open), with the conservative reading built meanwhile (rule 18). Either way, keep going. Stop and ask only for something only the operator can do.
9. **Before finishing,** run the whole sweep of RULES.md "Verification" once, then write the milestone's docs in one docs commit (RULES.md "Updating the docs"): the build log's section, a plan that is now fully built moved from `next/` to `completed/`, [docs/code-checks.md](../../code-checks.md) rewritten whole from the sweep's output, and one line in CLAUDE.md "Where the project stands". A track writes these shared files as [parallel-build](parallel-build.md) §4 assigns them.
10. **Stop at the end of the milestone (or stage) you were given,** and report in at most 15 lines: what is built, the test and coverage numbers, the evidence, any question rows added, and what the operator must do next. Do not start the next one. A track instead goes on through its milestones and stops when they are done (at the gate or the end of its list, [parallel-build](parallel-build.md) §1), or when every task left to it waits on another track, and reports the same way.
11. **How a workflow runs** (RULES.md "Doing each thing once"):
    - **Plan, build, one review, close.** No step re-runs another step's checks on code that has not changed, except the review's one sweep at HEAD.
    - **The plan is a task list, not a second copy of the plans:** for each task, the files, the tests written first, and the documents it changes, by path and §. At most about 120 lines, written in about 30 minutes. Doc wording is written once, in the doc.
    - **What the plans leave open,** such as a byte layout or an error case the code needs, is designed in the plan document it belongs to, as the milestone's first task (rule 20). It is never skipped to keep the task list short.
    - **The plan ends with the review's checklist:** every "Delivers", "Tests" and "Evidence" item of the milestone in build-order, each mapped to the task that delivers it.
    - **A sub-agent** gets RULES.md and the paths and § numbers it needs, never a request to read every document.
    - **A hand-off note** between steps holds only what the next step cannot find in the commits and the build log: at most about 60 lines.
    - **A task that runs past about 45 minutes,** or a failure that survives three attempts, follows RULES.md's "Three attempts, then move on".
12. **Alone or a track:** say at the start whether you are working alone on `main` or as a track in its worktree, and read [parallel-build.md](parallel-build.md).

**The machine** (checked 2026-10-29): Rust 1.98 stable with clippy, rustfmt and `cargo-llvm-cov`; Node 24 with npm 12 (the project uses npm and `npm ci`; pnpm 11 is also installed and unused); uv 0.10 with Python 3.13; Docker 28 with Compose 2.40, which runs the local Postgres for the integration tests. `shellcheck` is not installed locally; CI runs it. Local sign-in uses `SSP_DEV_ACCESS_EMAIL` with Access off on loopback ([accounts-and-access](../../completed/accounts/accounts-and-access.md) §2).

## 2. One stage at a time (fewest prompts)

Send one prompt; the agent works through the whole stage alone on `main`, committing as it goes, and stops at the stage's gate. To build in tracks instead, send each track its [parallel-build](parallel-build.md) §7 prompt.

**Stage A** (the thin slice, A0 to A7):

```text
Build Stage A of docs/plans/next/build-order.md, milestones A0 to A7 in order. Follow the standing orders in docs/plans/next/build-prompts.md §1. Stop at Stage A's gate and report.
```

**Stage A's gate evidence** (after Stage A is built):

```text
Record Stage A's gate evidence from docs/plans/next/build-order.md A7 on beonedge, following the standing orders in docs/plans/next/build-prompts.md §1 (item 7 for the container). Write it to the platform's build log and report.
```

**Stage B** (after you have read Stage A's gate and are content):

```text
Build Stage B of docs/plans/next/build-order.md, B1 to B10, in the order and overlaps of its §4. Follow the standing orders in docs/plans/next/build-prompts.md §1. Report after each milestone in one line, and stop when Stage B is done.
```

## 3. One milestone at a time (most control)

The same template for every milestone, for a session working alone on `main` (a track starts with its [parallel-build](parallel-build.md) §7 prompt); replace `<M>` with A0, A1 … A7, then B1 … B10:

```text
Build milestone <M> of docs/plans/next/build-order.md. Follow the standing orders in docs/plans/next/build-prompts.md §1. Stop when <M> is done and report.
```

Milestones that run on `beonedge` for their evidence: **A1** (every index chain file decodes, `ssp-app check decode`), **A2** (every index chain day registered, `ssp-app check register`, at the operator's request; retired in E9, SID-8, for `check scan`), **A7** (the gate, `ssp-app check run`), **B1**, **B3**, **B2** (built in that order), **B10** (documented requests over finished archived days only). B10 has no live-capture check (FEED-3, FEED-4); B4's DATA part requires no `beonedge` evidence.

## 4. Stage C: when the operator is ready

| When | Prompt |
| --- | --- |
| tickvault has written candle files (BAR-4) | `Build milestone C1 of docs/plans/next/build-order.md against the candle files tickvault has now written. First correct docs/market_data/next/candles-plan.md §3 to the real files. Follow the standing orders in docs/plans/next/build-prompts.md §1.` |
| return on margin is wanted (ANA-7) | `Plan milestone C2 of docs/plans/next/build-order.md: research the exchanges' daily SPAN files and write the plan in docs/engine/next/. Do not build it.` |
| the first deploy (rule 2) | `Prepare milestone C3 of docs/plans/next/build-order.md: extend release_manager/ per architecture §7 and make an export. Follow the standing orders in docs/plans/next/build-prompts.md §1, but do not deploy; tell me the command to run.` |

## 5. When a session ends early

If the agent's session runs out or is stopped, start a new one where it worked (the operator's checkout when alone on `main`, or the track's worktree) with:

```text
Continue the build of StrategySpace where the last session in this role stopped: alone on main, or the same track in its worktree. Find the point from git log and the build logs, finish only that role's milestone in progress, and follow the standing orders in docs/plans/next/build-prompts.md §1.
```

## 6. Before the first prompt (the operator)

- Nothing on the VPS is needed to start: Stage A builds and tests locally against fixtures. The `beonedge` evidence needs only SSH (as for the survey); the archive is read in a throwaway container as uid 10001.
- Needed before the first deploy (C3), not before the build: the `.env` ([manual](../../manual/containers-and-deployment.md)). Done 2026-10-29: the data directory (10001:10001, 750), the tunnel route, the DNS record, the nginx site, the tunnel restart and the dashboard's Access application; `ssp-placeholder` serves a page on 47450 until the first deploy removes it. The feed's Access application waits for its first consuming application.
- Needed before results mean anything: the admin enters the repo rate in force from the archive's first day (ENG-8), checks the seeded charges and lot sizes (SIM-4), and lists exchange holidays (PRJ-6).

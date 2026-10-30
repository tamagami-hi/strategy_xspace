# Build prompts

**Status: written 2026-10-29 for the operator to hand to the coding agent.** The prompts are short so they can be sent from a phone; the standing orders in §1 carry the rules, and the agent reads them first every time. The order and the milestones are [build-order.md](build-order.md)'s; this page only says how to start each one.

## 1. Standing orders (the agent reads these before any milestone)

1. **Read, in this order:** [RULES.md](../../../RULES.md); [CLAUDE.md](../../../CLAUDE.md); the three decisions files ([platform](../decisions.md), [market data](../../market_data/decisions.md), [engine](../../engine/decisions.md)) whole; [build-order.md](build-order.md) "How to use this"; [architecture.md](architecture.md); the newest section of each build log and `git log -20`; then every plan the milestone names. Where they differ, RULES.md and the decisions win, and the plan is corrected in the same change (rule 20).
2. **Find where the build stands** from `git log` and the build logs. Never redo a finished milestone; finish a half-done one first.
3. **Tests first, in `tests/`** (rule 12): write the failing test, see it fail, then the code. Coverage at or above 80% (`cargo llvm-cov`, `pytest --cov`, Vitest's coverage). Never weaken a failing test.
4. **The code's rules:** no comments in source (rule 11); no `#[allow]` and every field wired (rule 15); files of 200–400 lines, 800 at most (rule 14); no invented defaults (rule 7); unknown stays unknown (rule 5); no look-ahead (rule 6).
5. **Commits:** one per task, on `main`, each compiling and passing on its own; a conventional subject; the body is the log; the operator's git identity only, no attribution or co-author lines (rule 16). **Never push**: the operator pushes.
6. **Never:** an order path (rule 1); a deploy, an export or a `sudo` (rule 2); reading any `.env` (rule 3); a write to the archive or to tickvault's live folder (rule 4); a docker command on `beonedge` outside the names `strategy_space` and `ssp-*` (rule 8).
7. **Evidence on `beonedge`** (when a milestone asks for it) runs in a throwaway container named `ssp-check-<milestone>` from the `ssp-app` image: built locally, loaded with `docker save … | ssh beonedge docker load`, run `--rm --user 10001:10001 --network none` with the archive mounted read-only, executing the headless runners `ssp-app check decode`, `ssp-app check register` or `ssp-app check run` ([architecture](architecture.md) §2), the image removed afterwards. **Only when tickvault is idle:** before 09:00 IST, or after that day's file has appeared in the archive (tickvault compresses the day at the close), or on a weekend or holiday (PRJ-6). Record the command, the machine and the numbers (rule 19).
8. **When a plan is silent or wrong,** take the conservative reading, add a question row to the group's `questions.md` (rows 28 to 30 are open; the next number is 31), and keep going (rule 18). Stop and ask only for something only the operator can do.
9. **Before finishing,** run the whole sweep of RULES.md "Verification" and `./release_manager/status.sh --do validate`; update the build log with what was built, verified (numbers and commands), decided and corrected; move a plan that is now fully built from `next/` to `completed/` (RULES.md "Updating the docs"); update CLAUDE.md "Where the project stands".
10. **Stop at the end of the milestone (or stage) you were given,** and report in at most 15 lines: what is built, the test and coverage numbers, the evidence, any question rows added, and what the operator must do next. Do not start the next one.

**The machine** (checked 2026-10-29): Rust 1.98 stable with clippy, rustfmt and `cargo-llvm-cov`; Node 24 with npm 12 (the project uses npm and `npm ci`; pnpm 11 is also installed and unused); uv 0.10 with Python 3.13; Docker 28 with Compose 2.40, which runs the local Postgres for the integration tests. `shellcheck` is not installed locally; CI runs it. Local sign-in uses `SSP_DEV_ACCESS_EMAIL` with Access off on loopback ([accounts-and-access](accounts-and-access.md) §2).

## 2. One stage at a time (fewest prompts)

Send one prompt; the agent works through the whole stage, committing as it goes, and stops at the stage's gate.

**Stage A** (the thin slice, A0 to A7):

```text
Build Stage A of docs/plans/next/build-order.md, milestones A0 to A7 in order. Follow the standing orders in docs/plans/next/build-prompts.md §1. Stop at Stage A's gate and report.
```

**Stage A's gate evidence** (after Stage A is built, when tickvault is idle):

```text
Record Stage A's gate evidence from docs/plans/next/build-order.md A7 on beonedge, following the standing orders in docs/plans/next/build-prompts.md §1 (item 7 for the container). Write it to the platform's build log and report.
```

**Stage B** (after you have read Stage A's gate and are content):

```text
Build Stage B of docs/plans/next/build-order.md, B1 to B10, in the order and overlaps of its §4. Follow the standing orders in docs/plans/next/build-prompts.md §1. Report after each milestone in one line, and stop when Stage B is done.
```

## 3. One milestone at a time (most control)

The same template for every milestone; replace `<M>` with A0, A1 … A7, then B1 … B10:

```text
Build milestone <M> of docs/plans/next/build-order.md. Follow the standing orders in docs/plans/next/build-prompts.md §1. Stop when <M> is done and report.
```

Milestones that run on `beonedge` for their evidence: **A1** (every index chain file decodes, `ssp-app check decode`), **A2** (every index chain day registered, `ssp-app check register`, at the operator's request), **A7** (the gate, `ssp-app check run`), **B1**, **B3**, **B2** (built in that order), **B10** (today's file read while tickvault writes it, so B10's live check is the one that runs **during** the session: read-only, no write, no lock).

## 4. Stage C: when the operator is ready

| When | Prompt |
| --- | --- |
| tickvault has written candle files (BAR-4) | `Build milestone C1 of docs/plans/next/build-order.md against the candle files tickvault has now written. First correct docs/market_data/next/candles-plan.md §3 to the real files. Follow the standing orders in docs/plans/next/build-prompts.md §1.` |
| return on margin is wanted (ANA-7) | `Plan milestone C2 of docs/plans/next/build-order.md: research the exchanges' daily SPAN files and write the plan in docs/engine/next/. Do not build it.` |
| the first deploy (rule 2) | `Prepare milestone C3 of docs/plans/next/build-order.md: extend release_manager/ per architecture §7 and make an export. Follow the standing orders in docs/plans/next/build-prompts.md §1, but do not deploy; tell me the command to run.` |

## 5. When a session ends early

If the agent's session runs out or is stopped, start a new one with:

```text
Continue the build of StrategySpace where it stopped. Find the point from git log and the build logs, finish the milestone in progress, and follow the standing orders in docs/plans/next/build-prompts.md §1.
```

## 6. Before the first prompt (the operator)

- Nothing on the VPS is needed to start: Stage A builds and tests locally against fixtures. The `beonedge` evidence needs only SSH (as for the survey); the archive is read in a throwaway container as uid 10001.
- Needed before the first deploy (C3), not before the build: the `.env` ([manual](../../manual/containers-and-deployment.md)). Done 2026-10-29: the data directory (10001:10001, 750), the tunnel route, the DNS record, the nginx site, the tunnel restart and the dashboard's Access application; `ssp-placeholder` serves a page on 47450 until the first deploy removes it. The feed's Access application waits for its first consuming application.
- Needed before results mean anything: the admin enters the repo rate in force from the archive's first day (ENG-8), checks the seeded charges and lot sizes (SIM-4), and lists exchange holidays (PRJ-6).

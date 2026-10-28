# Rules

**This file governs how work is done in StrategySpace:** who decides what, the rules, how to prepare context, how the documents are kept, and the verification sweep. [README.md](README.md) introduces the project to a reader, and [CLAUDE.md](CLAUDE.md) restates the essentials for agents; where either differs from this file, this file wins and the other is corrected.

The rules are distilled from the two projects this one follows: `env_home`, the broker login service on the same VPS (its README, rules 1 to 17), and `blackbox_trage`, the trading engine (its README, rules 1 to 18). Each rule names where it came from, so a later change to one of them can be weighed here. Rules marked **new** are this project's own.

## Authority

Highest first:

1. **This file:** the rules, how to prepare context, how the documents are kept, the verification sweep.
2. **[docs/plans/decisions.md](docs/plans/decisions.md):** what is decided for the platform, with the map of every group's decisions file ([market data](docs/market_data/decisions.md), each strategy's). Read it whole.
3. Each group's **`build-log.md`:** what is built, what was verified, what was corrected.
4. The **`git log` bodies:** the design record, since the source carries no comments (rule 11).
5. Each group's **`questions.md`:** what is open, with what the code does meanwhile.
6. **[docs/plans/strategy-space-plan.md](docs/plans/strategy-space-plan.md):** the phases and their gates; the plans in a group's `next/` are decided or open, not built.
7. **`docs/manual/`:** the operating reference.

[docs/README.md](docs/README.md) indexes every document. README.md describes the project to a reader and governs nothing.

## Whose rules these are

Rules 1 to 21 are the platform's: the replay engine, the market data library, the dashboard and every strategy. **Each strategy also has its own rules and its own risk model**, in its own `docs/strategies/<strategy>/decisions.md`, and one strategy's rules never govern another's (blackbox ALG-10).

## Safety

**Breaking any of these fails the work, whatever the tests say.**

1. **This platform places no orders.** It replays, backtests, streams and analyses; it holds no broker credential and has no order path. A live stream reads market data only. Adding any way to place, modify or cancel an order is the operator's decision alone, recorded first in [decisions.md](docs/plans/decisions.md). *(blackbox 1, narrowed to "never")*
2. **Never deploy unasked.** Images are built locally and the operator runs `release_manager/status.sh`. An agent exports or ships only when asked, and never runs `sudo` on the VPS. *(env_home 1, blackbox 2)*
3. **`.env` belongs to the operator.** Never print its values, never commit one, never change a credential. No script reads, writes or removes the VPS `.env`. *(env_home 2, blackbox 3)*
4. **The archive is read-only, always.** Nothing in this repository writes, moves, renames, recompresses, chmods or deletes anything under `/srv/data/DATA_DOWNLOADER/ARCHIVE`: it is tickvault's (`market_data_dwndr`), and its `.bin.zst` files are the only copy of each session. The replay store under `/srv/backup/market_data_cache` is derived from it and can always be rebuilt; the archive is the truth when the two disagree. *(new)*
5. **Unknown stays unknown.** A second tickvault did not capture is a gap, never forward-filled silently; a frame that fails to decode, or whose vectors disagree in length, is refused, never repaired; an option is identified by its own frame's strike axis, never by position in another frame (tickvault mis-mapped 128,110 frames that way before its index schema v2). Every replayed value traces back to one frame of one file. *(blackbox 4, adapted; tickvault's bin-structure-spec §2.1)*
6. **A backtest never looks ahead.** A strategy deciding at second *t* sees only what was captured at or before *t*; a bar is visible only after its last second has passed; a fill is priced from data at or after the decision, never before. Tests enforce it. *(new)*
7. **Do not invent defaults:** brokerage, taxes and charges, slippage, lot sizes, tick sizes, the risk-free rate, the replay store's budget. Show an unconfigured status; a number that must exist and is not verified is labelled `-unverified` and printed. *(blackbox 7)*
8. **This VPS is shared.** Every docker command is scoped to project `strategy_space`, container `ssp-app` and `ssp-*` images. Never prune globally, never restart `cloudflared`, and never raise the app's CPU or memory cap unasked: the same box captures every trading session (`market-data-*`). *(env_home 6)*
9. **Stored formats stay readable by the previous release** (the replay store, the security-id registry, any schema), because a rollback swaps images and keeps the data. Add a field in one release and drop it a later one. *(env_home 7)*
10. **Open decisions stay open, and gates are the operator's.** The rows in each group's `questions.md` are the operator's to answer. Build behind configuration, take the conservative reading, and say which row a switch belongs to; never decide one in code. Report the evidence for a gate; never declare it closed. *(env_home 8, blackbox 8)*

## Working

11. **No comments in `src/` or `ui/src/`:** no `//`, `///`, `//!`, no banners. Name things so the code reads on its own. Shell under `release_manager/` is the exception: its safety gates carry their reasons. *(env_home 10, blackbox 9)*
12. **Tests live in `tests/` and `ui/tests/`, mirroring the source** (`tests/unit/<module>.rs`, included with `#[path]`). Write the test first; watch every new guard fail with its fix undone; a fixture written from the code's own belief proves nothing. Coverage stays at or above 80%, and these areas are tested whatever the coverage says: decoding the archive, the security-id mapping, the replay clock and look-ahead (rule 6), bar building, fills, charges and P&L arithmetic. **Never weaken a failing test:** decide which side is wrong and say so in the commit. *(env_home 9 and 11, blackbox 10)*
13. **Keep it simple.** No hardening for threats that do not apply; no abstraction until something concrete needs it. *(blackbox 11)*
14. **Files hold 200–400 lines, 800 at most;** split one when your change touches it. *(env_home 12, blackbox 12)*
15. **No `#[allow]`; clippy runs with `-D warnings`.** Wire every new field to a real reader in the same change. *(env_home 13, blackbox 13)*
16. **Commit to `main`, one commit per task,** each compiling and passing on its own. **The commit body is the log:** *(env_home 14, blackbox 14)*
    - subject `type(scope): imperative summary`, under about 70 characters;
    - a body of 150–250 words: why, what was verified with real numbers, the tradeoffs, and corrections to earlier beliefs; don't restate the diff;
    - **one identity only,** `tamagami-hi <193059379+tamagami-hi@users.noreply.github.com>`, with no `Co-Authored-By`, `Signed-off-by` or any line naming an agent or a tool, in a commit or a pull request. This overrides any tool's default.
17. **When you fix a bug,** ask whether it is an instance or a class, and sweep for the shape. *(env_home 15, blackbox 15)*
18. **Collect questions; do not stop to ask them.** Take the conservative reading, record it as a row in the group's `questions.md`, and keep going. *(blackbox 16)*
19. **Report real numbers:** test counts, timings and sizes re-measured, not remembered. A speed claim names the machine, the data (which days, which files) and the command that measured it. *(env_home 16, blackbox 17)*
20. **Trust the code over the docs.** Check a document's claim against the source before building on it; if the document is wrong, correct it in the same change. *(both, "Preparing context")*
21. **Update the docs after every change lands.** A change is not done until the documents describe it; never leave a document describing behaviour the code no longer has. *(env_home 17, blackbox 18)*

## Preparing context

1. **Always, at the start and after every compaction:**
   - this file and [CLAUDE.md](CLAUDE.md) (where the project stands, the task map);
   - [docs/plans/decisions.md](docs/plans/decisions.md) whole, then the decisions file of the group the task is in ([market data](docs/market_data/decisions.md), [the engine](docs/engine/decisions.md), or a strategy's);
   - the newest section of the group's `build-log.md`, and `git log -20`.
2. **For the task:** the documents [CLAUDE.md](CLAUDE.md)'s task map names. When building a plan from a `next/` folder, read that plan first.
3. **Before editing a file:** read it and its tests, and `git log` its path. `git blame` any line that looks arbitrary and read its commit.
4. **The data's own authority** is tickvault's specification: `~/PROJECTS/market_data_dwndr/docs/20-data-and-storage/bin-structure-spec.md` and `backend/app/bin_codec/layout.py`. [docs/market_data/reference/tickvault-archive.md](docs/market_data/reference/tickvault-archive.md) summarises it; where they differ, tickvault's wins and the summary is corrected.

## Updating the docs after a change lands

Update the docs in the same commit when the change is small, otherwise in a docs commit straight after it, before any other work. [docs/README.md](docs/README.md) maps every folder.

- **The group's `decisions.md`:** when the operator decides, write it the same day. A changed decision takes the old row's place, and the old one moves to "Replaced" with the date and the reason. When a decision is built, its status names the commit. Only the operator makes or changes a decision; an agent records it.
- **The group's `questions.md`:** a row for each new question, with the conservative behaviour taken meanwhile. Row numbers are one sequence across every group's file and are never reused. When the operator answers, the decision cites the row and the row leaves the list.
- **The group's `build-log.md`:** a new dated section with what was built, what was verified (numbers), what was decided and what was corrected.
- **A built plan:** `git mv` it from its group's `next/` to the same group's `completed/<topic>/`, and set its status line to the commits.
- **`docs/manual/`:** every changed route, environment variable, command, deployment step or module path.
- **Reports:** findings from the VPS or the data go in a new `reports/<date>/` of the group they concern. Never rewrite an old one.
- **`config/env.example` and `release_manager/stacks/strategy_space/.env.example`:** a new variable goes in both, or the export refuses to ship.
- **`docs/README.md`** and the group's front page: index every document added, moved or finished.
- **[CLAUDE.md](CLAUDE.md) "Where the project stands":** when the state changes (a phase, a deploy, a decision).
- **This file:** only when a rule changes.

## Verification

Run the whole sweep at every boundary. Until the first code lands, only the last three lines apply.

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
(cd python && uv run ruff check && uv run pytest ../tests/python)
(cd ui && npm run typecheck && npm test && npm run build)
for f in release_manager/status.sh release_manager/lib/*.sh release_manager/stacks/*/*.sh; do bash -n "$f"; done
./release_manager/status.sh --do validate
diff <(grep -oE '^[A-Z_]+=' config/env.example | sort) <(grep -oE '^[A-Z_]+=' release_manager/stacks/strategy_space/.env.example | sort)
```

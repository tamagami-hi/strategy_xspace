# Rules

**This file governs how work is done in StrategySpace:** who decides what, the rules, how to prepare context, how the documents are kept, and the verification sweep. [CLAUDE.md](CLAUDE.md) restates the essentials for agents and [README.md](README.md) introduces the project; where either differs from this file, this file wins and the other is corrected.

The rules keep the work correct; "Doing each thing once" keeps it fast. Follow both: no rule is a reason to redo work that is already done, recorded and unchanged.

## Authority

Highest first:

1. **This file.**
2. **The decisions files:** [platform](docs/plans/decisions.md) (with the map of every group's), [market data](docs/market_data/decisions.md) and [engine](docs/engine/decisions.md): what is decided.
3. **[docs/code-checks.md](docs/code-checks.md):** the code as last verified, and every check's current result. Each group's **`build-log.md`:** what is built, what was verified, what was corrected.
4. The **`git log` bodies:** why the code is as it is, since the source carries no comments (rule 11).
5. Each group's **`questions.md`:** what is open, and what the code does meanwhile.
6. **The plans** in each group's `next/`, and [docs/plans/strategy-space-plan.md](docs/plans/strategy-space-plan.md) with the phases and their gates: what is intended, not built.
7. **`docs/manual/`:** the operating reference.

Since 2026-11-04 the decisions, the questions, the build logs and the code-check record are kept as records in `docs/records/` and changed only through tally ("Updating the docs after a change lands"); the Markdown files named above are frozen at their import and read as they stood then. [docs/README.md](docs/README.md) indexes every document. README.md describes the project to a reader and governs nothing.

**When two sources disagree, settle it with this table, once:**

| they disagree | which wins | then |
| --- | --- | --- |
| a plan and the code | the code, unless it breaks a rule or a decision | correct the plan (rule 20) |
| a decision and the code | the decision | fix the code |
| a decision and a plan | the decision | correct the plan |
| tickvault's specification and our summary of it | tickvault's | correct the summary |
| two plans, and no decision settles it | neither: it is a question if rule 10 makes it the operator's, otherwise the builder's choice | record it (rule 18 or "Decided") |

A disagreement settled this way is never reopened by a later step or agent.

## Whose rules these are

Rules 1 to 21 are the platform's: the replay engine, the market data library, the dashboard and every strategy. **Each strategy also has its own rules and its own risk model**, in its own `docs/strategies/<strategy>/decisions.md`, and one strategy's rules never govern another's (blackbox ALG-10).

## Safety

**Breaking any of these fails the work, whatever the tests say.**

1. **This platform places no orders.** It replays, backtests, streams and analyses; it holds no broker credential and has no order path. A live stream reads market data only. Adding any way to place, modify or cancel an order is the operator's decision alone, recorded first in [decisions.md](docs/plans/decisions.md).
2. **Never deploy unasked.** Images are built locally and the operator runs `release_manager/status.sh`. An agent exports or ships only when asked, and never runs `sudo` on the VPS.
3. **`.env` belongs to the operator.** Never print its values, never commit one, never change a credential. No script reads, writes or removes the VPS `.env`.
4. **The archive is read-only, always.** Nothing in this repository writes, moves, renames, recompresses, chmods or deletes anything under `/srv/data/DATA_DOWNLOADER/ARCHIVE`: it is tickvault's (`market_data_dwndr`), and its `.bin.zst` files are the only copy of each session. The replay store under `/srv/backup/market_data_cache` is derived from it and can always be rebuilt; the archive is the truth when the two disagree.
5. **Unknown stays unknown.** A second tickvault did not capture is a gap, never forward-filled silently; a frame that fails to decode, or whose vectors disagree in length, is refused, never repaired; an option is identified by its own frame's strike axis, never by position in another frame. Every replayed value traces back to one frame of one file.
6. **A backtest never looks ahead.** A strategy deciding at second *t* sees only what was captured at or before *t*; a bar is visible only after its last second has passed; a fill is priced from data at or after the decision, never before. Tests enforce it.
7. **Do not invent defaults:** brokerage, taxes and charges, slippage, lot sizes, tick sizes, the risk-free rate, the replay store's budget. Show an unconfigured status, and refuse a run that needs a missing value, naming it; a number that must exist and is not verified is labelled `-unverified` and printed.
8. **This VPS is shared.** Every docker command is scoped to project `strategy_space`, container `ssp-app` and `ssp-*` images. Never prune globally, never restart `cloudflared`, and never raise the app's CPU or memory cap unasked: the same box captures every trading session (`market-data-*`).
9. **Stored formats stay readable by the previous release** (the replay store, every run's files, the scan records, any schema), because a rollback swaps images and keeps the data. Add a field in one release and drop it in a later one.
10. **Open decisions and gates are the operator's, and only those.** A choice is the operator's when it changes what a result means or costs (fills, charges, P&L, metrics), what is stored for good (rule 9), what the platform may do (rules 1 to 8), or an existing decision. Such a choice becomes a question row (rule 18): build the meanwhile behaviour the row states, add a switch only where a plan asks for one, and never decide the row in code. **Every other choice is the builder's** (names, module layout, types, crates, test layout, the order of tasks): make it, record it in one line under the build log's "Decided", and go on. Report a gate's evidence; never declare it closed.

## Working

11. **No comments in `src/` or `ui/src/`:** no `//`, `///`, `//!`, no banners. Name things so the code reads on its own. Shell under `release_manager/` is the exception: its safety gates carry their reasons.
12. **Tests live in `tests/` and `ui/tests/`, mirroring the source** (`tests/unit/<module>.rs`, included with `#[path]`). Write the test first and see it fail **on its assertion**: for a new test, that is what "watched failing with its fix undone" means, and it needs no second proof. A failure to compile proves nothing, so a test that first failed only to compile, or one added for code that already exists, is proven once by breaking that code by hand and seeing the assertion fail. A fixture written from the code's own belief proves nothing. Coverage stays at or above 80%, measured once per milestone, and these areas are tested whatever the coverage says: decoding the archive, the instrument keys, the replay clock and look-ahead (rule 6), bar building, fills, charges and P&L arithmetic. **Never weaken a failing test:** decide which side is wrong and say so in the commit.
13. **Keep it simple.** No hardening for threats that do not apply; no abstraction, switch or option until something concrete needs it.
14. **Source and test files stay under 400 lines, 800 at most.** A change that takes a file past 400 splits it in the same change. Lockfiles, generated fixtures, data files and reports are exempt.
15. **No `#[allow]` or `#[expect]`; clippy runs with `-D warnings`.** A new field gets a reader in `src` in the same change (a test alone is not a reader); when its reader arrives in a later milestone, add the field then.
16. **One commit per task, and `main` stays linear.** A session working alone commits to `main`. Sessions working at the same time each commit to their own branch `track/<name>`, in a git worktree at `.temp/worktrees/<name>`, rebase it on `main` after every task and land it by fast-forward only, through tally (`land_start` and `land_wait`, or `tally land <name>` with `TALLY_URL` set), so `main` never holds a merge commit; a track's worktree and branch are removed once its work has landed, and no `track/*` branch is ever pushed. The ledger's own `records:` commit (docs-only, under `docs/records/`, made by tally with the operator's identity) is no task's and holds every record change waiting since the last one ("The progress ledger"). Each commit compiles and passes `cargo test --locked` on its own (and the Python or dashboard tests when it touches those; a track limited by the config to those paths lands on those tests alone); the rest of the sweep runs once per milestone. **The commit body is the log:**
    - subject `type(scope): imperative summary`, under about 70 characters;
    - a body of up to about 250 words: why, the tradeoffs, corrections to earlier beliefs, and the numbers the change relies on; don't restate the diff, and never amend a commit only to change its length;
    - **one identity only,** `tamagami-hi <193059379+tamagami-hi@users.noreply.github.com>`, with no `Co-Authored-By`, `Signed-off-by` or any line naming an agent or a tool, in a commit or a pull request. This overrides any tool's default.
17. **When you fix a bug, ask whether it is an instance or a class:** search the crate it is in for the same shape, fix what you find, and say in the commit what you searched.
18. **Collect questions; do not stop to ask them.** Add a row only for a choice rule 10 makes the operator's. Take the conservative reading (the one that refuses, holds or reports unknown, never one that invents a value), write it in the row, build it, and keep going. Stop only for what only the operator can do: a `sudo`, a credential, a push, a deploy.
19. **Report real numbers, measured once.** Test counts, timings and sizes are measured, not remembered, by whoever makes the claim, and written down with the command; a speed claim also names the machine and the data (which days, which files). Anyone else re-measures a number only when it looks wrong or a gate or a decision rests on it, never one whose code has not changed since.
20. **Trust the code over the docs.** Check a document's claim against the source before building on it. When they differ, settle it with the Authority table and correct the losing document once: before the code when the code depends on it, otherwise in the milestone's docs commit.
21. **The docs describe the code by the end of each milestone.** A milestone is not done until every document its changes trigger ("Updating the docs" below) describes what was built. Write them in one docs commit at the milestone's end; only a plan correction the code depends on goes first (rule 20). Never leave a document describing behaviour the code no longer has.

## Doing each thing once

The rules above say what correct work is. These say how to reach it without going round in circles.

- **Decide once.** A choice recorded in a decisions file, under a build log's "Decided", or by the Authority table is not reopened on opinion by a later step or agent. Evidence reopens it: when a failing test or a measurement shows a builder's choice wrong, correct it and record that under the build log's "Corrected"; when it shows a decision wrong, add a question row.
- **Record once.** Each fact has one home: a decision in `docs/records/decisions.json`; an open question in `docs/records/questions.json`; what was built, measured and corrected in the build log, `docs/records/buildlog.json`; the code as last verified in `docs/records/checks.json`; why, in the commit body. Other documents link to that home instead of copying it, so each number is checked in one place. [CLAUDE.md](CLAUDE.md)'s "Where the project stands" gives each milestone one line and a link, and tally writes the block between its `tally:standing` markers.
- **Read once.** Read what "Preparing context" lists, not every document. Hand a sub-agent this file and the paths and § numbers it needs, never "read everything".
- **Check once.** Before running any check, compare the code fingerprint with [docs/code-checks.md](docs/code-checks.md): while they match, the record is the verification, and nothing is re-run ("The code-check record"). While working, run the tests and clippy of the crate you changed; before each commit, `cargo test --locked` (rule 16). Run the whole sweep ("Verification") once before the milestone's last commit and before review.
- **Review once, against the plan.** A review is where gaps are caught, so it checks four things, in this order:
  1. **Completeness:** every "Delivers", "Tests" and "Evidence" item in the milestone's section of build-order, and every test its plans name, exists, by path and test name. A missing one blocks.
  2. **The rules that tests cannot see:** the diff read against rules 5, 6, 7 and 9, and every new test recorded as seen failing on its assertion (rule 12); where a record is missing for a rule 12 area, the reviewer breaks the code once and checks.
  3. **The sweep, once at HEAD,** in the shared target directory (a green CI run on HEAD counts). When the code fingerprint equals the record's, the record stands in for the sweep, and the review cites it.
  4. **The numbers a gate or a decision rests on,** re-measured, plus any that look wrong.

  It blocks only on a missing item, a failing check, a broken rule, behaviour that differs from a decision or a plan, or a wrong number. It fixes wording itself or lists it as non-blocking. A follow-up looks only at the fix commits.
- **Three attempts, then move on.** When the same failure survives three different attempts, stop that path: write what was tried and the error in the build log, add a question row if only the operator can unblock it, and go on with the next task that does not depend on it. The stopped task stays open: the milestone is not done, and its report names the task.

## The code-check record

`docs/records/checks.json` is the one record of the code as last verified (imported on 2026-11-04 from [docs/code-checks.md](docs/code-checks.md), frozen at that import; `tally checks get|render|fingerprint|set` read and replace it):
- the code fingerprint, the commit or CI run that verified it, and every check's result;
- every test suite's count, and coverage for every file;
- every module, with its files, tests, entry points and the gaps still open.

- **Only code changes it.** Code is every path the sweep checks except Markdown: `crates/`, `python/`, `ui/`, `tests/`, `migrations/`, `docker/`, `config/`, `release_manager/`, `.github/`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` and `.dockerignore`. The fingerprint is the last commit that touched any of them, and the record prints the command that finds it.
- **While the fingerprint equals the record's, the record is the verification.** Docs work, planning, reviews and gate reports cite it and run no test, coverage, clippy or CI check again.
- **When code changes, re-check only what changed,** using `git diff --stat <the record's commit>..HEAD` over the code paths, then the whole sweep before the milestone's last commit, as "Check once" says. A green CI run counts as the check for the code it ran on; record its run id.
- **The record is replaced, never appended to.** It is rewritten from measured output only (rule 19), in the milestone's docs commit, once the checks pass:
  - the new fingerprint (a commit on `main`), new numbers, the modules that changed rewritten;
  - a module whose files did not change keeps its section as it is;
  - nothing old is kept beside the new, because its history is in git and the build logs.

## Scratch space

- **Everything an agent writes that is not part of the repository goes under `.temp/`** at the root of the checkout it works in, which git and docker ignore. That covers plans, reviews and hand-off notes, scratch scripts, logs, copies of evidence, and throwaway registries and archives. Never write to `/tmp`, and never add another hidden folder.
- **In a track's worktree,** the track keeps its own folder, `.temp/<track>/`.
- **In the main checkout, `.temp/` is sorted into category folders** (the operator, 2026-12-09).
  - `.temp/README.md` is the index, and each category has a `README.md` with one row per folder. New work goes in its category as `.temp/<category>/<name>/` and gets a row there.
  - The categories: `strategies`, `studies`, `milestones` (by stage), `reviews`, `audits`, `ci-and-deploy`, `live-checks`, `e2e` (written by the journeys), `data`, `agents` and `scratch`.
  - The top holds only the categories, the index, `MOVED.tsv`, and the paths tools write: `tally/`, `closed/`, `main/`, `worktrees/`, `cargo-clean/`, `tracks/` and `rust-build.lock`.
- **A script lives where it is used again.** A reusable script stays beside the work it serves: a study's scripts, a report's commands, a tool run again. A one-time script goes to `.temp/scratch/scripts/<category>/<folder>/`: a poll, a peek, a numbered retry, a per-run copy, a single-use probe. An agent's own notes go to `.temp/scratch/`.
- **A move is logged** in `.temp/MOVED.tsv` (date, old path, new path), so the old paths in tally's records and in older notes can still be followed. A study moves only with its siblings, because studies read each other by relative path.
- **A scratch build** uses the checkout's own `target/`, or a folder inside it, so `cargo clean` removes it.
- **Nothing in `.temp/` is ever cited.** Evidence that a document relies on is committed under the group's `reports/<date>/`; the progress ledger, which lived in `.temp/tracks/board.json` for one day, is `docs/records/ledger.json` since 2026-11-03.
- **Workflow folders are kept, never deleted:** the operator keeps every folder in `.temp/`, its plans, reviews, hand-off notes, logs and evidence, as the project's record (2026-11-03). A milestone's landing deletes nothing; only a folder's `tmp/`, its throwaway copies and scratch builds, may be emptied.
- **A closed track's notes go to `.temp/closed/<track>/`** in the main checkout. tally's track close keeps the worktree's `.temp/` there, without its `tmp/` (`commands.tmpdir`), before it removes the worktree. A worktree removed any other way gets the same first: its `.temp/` without `tmp/` is copied to `.temp/closed/<name>/`.

## The progress ledger

- **`docs/records/ledger.json` is the authoritative record of where the build stands** (the operator, 2026-11-03; `.temp/tracks/board.json` held it that morning and is frozen as it stood): every milestone, its tasks, and the commit on `main` that landed each. `tally status`, the MCP tool `board_get` and the operator's board read it; progress is counted from nothing else. Beside it, `docs/records/config.json` names the tracks, their worktrees and branches, the stages and their weights, the test command and the code fingerprint's paths.
- **Change it only through tally** (`~/PROJECTS/tally`, a repository of its own beside this one since 2026-11-12). Since 2026-11-12 tally is the operator's service on `127.0.0.1:47560`, one for every repository: agents use its MCP tools at `http://127.0.0.1:47560/mcp`, opening a session with `session_open` on their worktree, and a shell uses `TALLY_URL=http://127.0.0.1:47560 node ~/PROJECTS/tally/packages/cli/dist/main.js --repo . <command>`. The scripts that wrapped it here (`.temp/tracks/ledger.py`, `status.py`, `.temp/stage-b-resume/land.py`, `tally-call.sh`) were removed on 2026-11-19. Without `TALLY_URL` the command writes the files itself beside the service, a second writer with locks of its own, so never leave it out. The service holds the ledger's and the landing's locks so tracks never overwrite each other; checks and landing scripts run in the agent's own shell, through the worktree's `.temp/tally/run` and `land_start`/`land_wait` (tally's GUIDE.md §10). Never edit the file by hand. Each change is written to `docs/records/` at once, so the board and every session see it, and waits there (`records.batch` in the config, the operator, 2026-11-04). All of them go on `main` as one docs-only commit prefixed `records:`, made by tally with the operator's identity under the landing lock, when the last open session closes or on `tally records commit`, which runs before any push while a session is open; the check and the status pass over those commits by their prefix (rule 16).
- **When a milestone's task list is written,** add its tasks, the milestone's close last: `tally task plan <milestone> --track <track> <task> ...` (a new milestone first: `tally milestone add <id> --stage S --name N --track T --weight W`). A task waiting on another track is marked with `tally task wait <milestone> <task> <what>`.
- **A commit names its task** (the operator, 2026-12-25; tally 0.14.0): the last paragraph of its message is `Task: <milestone>:<task>`, the task's whole id as planned, or `Task: other` for a commit that is no task's, such as a docs or rules commit. The service then records it when it reaches `main`, with no call, and the board shows a task on an open track as built, waiting. The line is not an attribution line. A landing is refused when one of its commits names a task its track may not write, and when its target is another track's task.
- **A commit without that line** is recorded by hand right after it lands, before the next task starts: `tally task land <milestone> <task> <commit>`, with `--also <commit>` for each follow-up (review fixes, a support fix), or `tally task other <commit> <note>`.
- **A landing is finished only when `tally ledger check` reports no commit missing.** Whoever lands a commit records it, the operator included.
- The ledger records progress, never evidence; the build logs and reports hold that.

## Preparing context

1. **At the start of a session:**
   - this file and [CLAUDE.md](CLAUDE.md) (where the project stands, the task map);
   - the three decisions files (see Authority), whole;
   - the newest section of the group's `build-log.md`, and `git log -20`.
2. **After a compaction:** this file and the task in hand (its plan's sections and the files it touches). Re-read anything else only when the task needs it.
3. **For the task:** the documents [CLAUDE.md](CLAUDE.md)'s task map names, and of a plan the sections the task names. When building a plan from a `next/` folder, read that plan first.
4. **Before editing a file:** read it and its tests. Read `git log` or `git blame` only for a line whose reason you cannot see.
5. **The data's own authority** is tickvault's specification: `~/PROJECTS/market_data_dwndr/docs/20-data-and-storage/bin-structure-spec.md` and `backend/app/bin_codec/layout.py`. [docs/market_data/reference/tickvault-archive.md](docs/market_data/reference/tickvault-archive.md) summarises it; where they differ, tickvault's wins and the summary is corrected.

## Updating the docs after a change lands

Touch a document only when its trigger fires, in the milestone's docs commit (rule 21). [docs/README.md](docs/README.md) maps every folder.

| when | update |
| --- | --- |
| the operator decides | `docs/records/decisions.json`, the same day, through tally: `tally decision add <id> --group <group> --text "..." --since "the operator, <date>" --status "..." --operator`. A changed decision is `tally decision replace <id> ... --why "..." --operator`, which puts the new row in the old one's place and keeps the old one as replaced with the date and the reason; when a decision is built, `tally decision setStatus <id> --group <group> --status "built in <milestone> (<commit>)"` names the commit. Only the operator makes or changes a decision (`--operator`); an agent records a status. Over MCP an operator session records the operator's decision with `decision_record`, their own words quoted in `said`, and it stays unconfirmed until they confirm it on the board; never for a decision an agent reached itself. The three `decisions.md` files are frozen at their import of 2026-11-04 (`tally decision list` and the MCP tool `decision_list` read the records). |
| a choice is the operator's (rule 10) | a question row in `docs/records/questions.json`, added with `tally question add --group <group> "<question>" "<conservative behaviour meanwhile>"` (or the MCP tool `question_add`), which takes the next row under the lock, so row numbers stay one sequence across every group and are never reused; when the operator answers, `tally question answer <row> "<decision id>"` (or the MCP tool `question_answer`, with their words in `said`) moves the row to the answered list and the decision cites it. The three `questions.md` files are frozen at their import of 2026-11-04 (`tally status` and `tally question list` read the records). |
| a milestone ends | a dated section of the group's build log, appended to `docs/records/buildlog.json` with `tally buildlog append --group <group> --milestone <M> --title "<title>" --date <YYYY-MM-DD> --file <body.md> [--commit <sha>]...` (or the MCP tool `buildlog_append`): what was built, verified (numbers and commands), decided and corrected, as Markdown; `tally buildlog render --group <group>` gives the log as a reader would have read it. The three `build-log.md` files are frozen at their import of 2026-11-04. Then one line in CLAUDE.md's "Where the project stands", and `tally views claude` for the block between its `tally:standing` markers. |
| code changed, and its checks passed | `docs/records/checks.json`, replaced whole from the measured output with `tally checks set --file <record.json>` (or the MCP tool `checks_set`), which is refused unless the record's fingerprint is what `tally checks fingerprint` prints for `main` ("The code-check record"); `tally checks render` gives the Markdown. [docs/code-checks.md](docs/code-checks.md) is frozen at its import of 2026-11-04. A docs-only change never touches it. |
| a plan is fully built | `git mv` it from its group's `next/` to the same group's `completed/<topic>/`, and set its status line to the commits. |
| a route, environment variable, command, deployment step or module path changes | `docs/manual/`. |
| a finding from the VPS or the data | a new `reports/<date>/` in the group it concerns; never rewrite an old one. |
| a new environment variable | both `config/env.example` and `release_manager/stacks/strategy_space/.env.example`, or the export refuses to ship. |
| a document is added, moved or finished | [docs/README.md](docs/README.md) and the group's front page. |
| a rule changes (the operator's call) | this file, and CLAUDE.md's "Rules at a glance". |

## Verification

Run the whole sweep once before a milestone's last commit and before review, never on code that [docs/code-checks.md](docs/code-checks.md) already records. While working, run `cargo test -p <crate>` and `cargo clippy -p <crate> --all-targets -- -D warnings` for the crate you changed, and `cargo test --locked` before each commit (rule 16). Coverage runs once per milestone (`cargo llvm-cov`, `pytest --cov`, Vitest's coverage).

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

## Where the rules came from

This is for the operator weighing a change; agents never need to read these projects. The rules are distilled from `env_home`, the broker login service on the same VPS (its rules 1 to 17), and `blackbox_trage`, the trading engine (its rules 1 to 18). By rule: 1 blackbox 1, narrowed to "never"; 2 env_home 1, blackbox 2; 3 env_home 2, blackbox 3; 4 new; 5 blackbox 4, adapted, with tickvault's bin-structure-spec §2.1 (tickvault mis-mapped 128,110 frames by position before its index schema v2); 6 new; 7 blackbox 7; 8 env_home 6; 9 env_home 7; 10 env_home 8, blackbox 8; 11 env_home 10, blackbox 9; 12 env_home 9 and 11, blackbox 10; 13 blackbox 11; 14 env_home 12, blackbox 12; 15 env_home 13, blackbox 13; 16 env_home 14, blackbox 14; 17 env_home 15, blackbox 15; 18 blackbox 16; 19 env_home 16, blackbox 17; 20 both projects' "Preparing context"; 21 env_home 17, blackbox 18. "Doing each thing once" and the Authority table were added on 2026-10-30, after A0 to A2 showed the plans and the code fast and the paperwork around them slow.

# The repo rate imported from RBI's figures: a plan

**Status: built in D76 (2026-12-08), `675ef42` to `74240b0`, with the Admin → Rates page `3709d31` and the mounts `98ff09f` by the track `ratestack`, and the evidence [d76-rate-import](../../reports/2026-12-08/d76-rate-import.md) (`f68c8a5`), under ENG-8 as replaced on 2026-12-08. As built, against the first plan: `check rates` exits 3, not 2, for findings (2 stays every check's usage error); an import's rewrite has no end date, since it enters only after the latest row; the summary also holds both files' text, so each read re-plans them. Open: the live folder's first files and one import of them on the test stack (the report).** The operator's answers of 2026-12-08 are in ENG-8. The fetch tool is [`tools/repo-rate`](../../../../tools/repo-rate/README.md) (`71a260c`). The fixtures are [`tests/fixtures/rates/`](../../../../tests/fixtures/rates/README.md).

## 1. The contract: what the app reads

The tool's output folder (`/srv/data/STRATEGY_SPACE/rates/repo/` on `beonedge`, `SSP_RATES_DIR` in the app, mounted read-only at `/data/rates`). The app reads two files and nothing else; the kept xlsx files under `files/` are the tool's evidence, never the app's input.

**`changes.json`**, written whole by the tool (a temporary file, then a rename): a JSON array, one entry for each week whose rate differs from the week before it, oldest first.

| field | type | meaning |
| --- | --- | --- |
| `rate_pct` | number | the new rate, in percent (5.5 is 5.50%) |
| `effective_from` | `"YYYY-MM-DD"` or `null` | the MPC decision's date; `null` exactly when `basis` is `unknown_date` |
| `basis` | `"mpc_decision"` or `"unknown_date"` | how the date was found |
| `evidence.previous_pct` | number | the rate in the week before |
| `evidence.last_week_before` | `{week_ended, sha256}` | the last week at the old rate, and the file it came from |
| `evidence.first_week_at_rate` | `{week_ended, sha256}` | the first week at the new rate, and its file |
| `evidence.mpc_decisions_between` | array of dates | the listed decisions between those two weeks |
| `evidence.mpc_source` | string or `null` | the cited press release of the one used |

**`observations.jsonl`**, appended one line per run: `{observed_on, week_ended, policy_repo_pct, source_url, fetched_at, sha256}`. `observed_on` and `week_ended` are dates, `policy_repo_pct` a number in percent, `fetched_at` an RFC 3339 instant, `sha256` the hex digest of the file read. Each line ends in a newline. A missing file means no observations, which is not an error.

## 2. Read whole or refuse

`ssp-core::rates::files::read(dir)` reads both files and refuses the folder as a whole, naming the file, the line or entry, and the field, for:
- no folder, or no `changes.json`;
- bad JSON, or a last line of `observations.jsonl` with no newline (torn: read while the tool appended);
- a missing field, a rate that is not a decimal percentage from 0 to 100 with at most 7 places, a date that is not one;
- an unknown `basis`, a `mpc_decision` with no date, or an `unknown_date` with one;
- one `effective_from` given two rates.

A refused folder enters nothing. A rate is held as `rate_ppb`, the table's unit (5.50% is 55,000,000).

## 3. The plan, a pure function

`ssp-core::rates::plan::plan(rows, files)` takes the table's rows (`id`, `effective_from`, `rate_ppb`) and the files read, and returns:

- **enter:** each dated change with no row on its date and after the latest row (forward only, the operator, 2026-12-08). With an empty table every dated change is entered.
- **agree:** each dated change a row on its date matches.
- **disagreements**, each naming the row and RBI's figure:
  - `same_date`: a row on the change's date with another rate;
  - `not_entered`: a dated change before the latest row, with no row on its date (the admin's "Enter this row");
  - `observed`: a week whose RBI rate differs from the table's rate in force on its `week_ended`, or with no rate in force. The weeks are each observation's and the two weeks each change's evidence names (`last_week_before` at `previous_pct`, `first_week_at_rate` at `rate_pct`), the builder's choice: an observation holds only a run's newest week, so the evidence's weeks are what catch a wrong row in the past, such as 5.50% where RBI's rate was 5.25% before 2026-10-07 (the 2026-12-08 finding, fixture `observed`). A week is listed once.
- **undated:** each `unknown_date` change with its evidence, never entered; resolved, with the row's id, once a row with its rate starts after its `last_week_before` and on or before its `first_week_at_rate`.

The same files planned again after their rows are entered enter nothing.

## 4. The import

**The job `rate_import`** is a system job, claimed alone among `transcode`, `registry_check` and `lot_refresh`. A job of its own rather than a step of `registry_check` (the builder's choice): its failure and summary stay its own, as `lot_refresh`'s do, and a refused folder never fails a market rewrite.

- **When.** With `SSP_RATES_DIR` set, the runner queues one after each close (once per closed session day), when the two files' SHA-256 differ from those of the last `rate_import` job, done or failed, so the same files are never read twice and a refusal never loops. Admin → Rates' **Import now** (`POST /api/v1/admin/rates/import`) queues one whatever the hashes: `202 {job_id}`, `409` with one waiting, `422 unconfigured` without the folder. A queued `rate_import` is claimed only while no session is open, so an import, and the market rewrite it queues, runs after the close (the operator, 2026-12-08). Each job's target holds the hashes as queued: `{"after_close": date}` or `{"asked_by": user id}`, with `"sha256": {"changes", "observations"}` (null for a missing file).
- **What, in one transaction:** read and plan; insert each `enter` change (`source 'rbi_import'`, `entered_by` null, `note` naming the import, `evidence` the change's evidence); the audit event `risk_free_rate_imported` (actor null) for each; one `registry_check` whose `market_days` run from the earliest entered date to the day before the next row's date (`write_days_again`'s span). The table is locked for the plan and the insert.
- **The summary** (`jobs.progress`): the two files' hashes, the newest observation, what was entered, the plan, and the files' text, so a later read re-plans them against the rows as they are then.
- **A refusal** fails the job with the reason, enters nothing, and records `rate_import_failed` (actor null).

## 5. The admin's actions and reads

- `GET /api/v1/admin/risk-free-rates` adds `source` (`admin` or `rbi_import`), `verified` with its user and time, and `evidence` to each row; `entered_by` is null on an imported row.
- `POST /api/v1/admin/risk-free-rates/{id}/verify` marks an imported row verified, audited (`risk_free_rate_verified`).
- A `PATCH` correction of an imported row makes it the admin's (`source 'admin'`, `entered_by` the admin, verified cleared), audited as today. A later import never changes it, and can only show a disagreement.
- `GET /api/v1/admin/rates/import`: `configured`; the last import (`job_id`, `status`, `finished_ts`, `error`, `summary`'s hashes, newest week and entered rows); `folder_changed` (the files on disk differ from the last import's); and `disagreements` and `undated`, planned from the last summary's files against the rows as they are now, so a correction clears its own line at once.
- **The reminder** `risk_free_rate_stale` (ENG-8): when no done import has read an observation fetched in the last 7 days and no admin row was entered in that time. `rate_import_failed` when the last import failed. Disagreements and undated changes are not reminders (the operator, 2026-12-08): they show on Admin → Rates and the Admin market card.

## 6. The schema (migration 0014)

`risk_free_rates` gains `source text not null default 'admin' check (source in ('admin','rbi_import'))`, `verified_by uuid null references users`, `verified_at timestamptz null` and `evidence jsonb null`; `entered_by` drops `not null`, with `check ((source = 'admin') = (entered_by is not null))`. `jobs_kind_check` adds `'rate_import'`. The previous release still reads every row and prices with it (rule 9); its admin list, an inner join on `users`, hides imported rows (the operator, 2026-12-08).

## 7. The mounts

`paths.json` `data.rates_root` (`/srv/data/STRATEGY_SPACE/rates/repo`) is bound `:ro` at `/data/rates` in `ssp-app` and `ssp-test-app` only, with `SSP_RATES_DIR=/data/rates`. A deploy with the folder missing is refused; a rollback only warns.

## 8. What is not done

Results carry no label for an unverified imported rate (the operator, 2026-12-08). A past change is never entered by the import. The app never visits RBI.

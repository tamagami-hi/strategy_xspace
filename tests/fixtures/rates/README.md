# Repo-rate fixtures

Each folder holds what `tools/repo-rate` writes into its output folder, `changes.json` and `observations.jsonl`, written by the tool itself at `71a260c` from RBI's own files in `tools/repo-rate/tests/fixtures/`. The tool's `files/` folder (each read xlsx kept by its sha256) is removed: the app never reads it. A folder with an `admin.json` also holds the table it is planned against, in `ssp-app check register --admin`'s format (`risk_free_rates` rows of `id`, `effective_from`, `rate_ppb`).

The commands, from `tools/repo-rate/` on 2026-12-08 (so `observed_on` is 2026-12-08 and `source_url` names the file's path on the machine that ran them):

| folder | command | hand edit |
| --- | --- | --- |
| `agree`, `history`, `same_date`, `observed`, `torn`, `badjson` | `node fetch.mjs --file tests/fixtures/dbie-wss5-export-2026-12-08.xlsx --out <folder>` | `torn`, `badjson`, below |
| `forward` | `node fetch.mjs --file tests/fixtures/wss-t5-2026-10-30.xlsx --out forward`, then the same with `wss-t5-2026-12-04.xlsx` | none |
| `undated` | `runOnce` from `run.mjs` over the DBIE export, with `decisionsFile` a copy of `mpc-dates.json` without 2026-10-07, so the change cannot be dated (exit 2) | none |

**Hand edits:**
- `torn/observations.jsonl`: the tool's one line, then its first half again with no newline: a second append read while it was being written.
- `badjson/changes.json`: cut to its first half.
- Every `admin.json` is written by hand; each is the case its folder is named for.

**The cases**, all over RBI's 5.25% to 5.50% from 2026-10-07 (the change between the weeks ended 2026-10-02 and 2026-10-09):

| folder | the table | what the plan gives |
| --- | --- | --- |
| `agree` | 5.25 from 2025-12-05, 5.50 from 2026-10-07 | the change agrees, and every week |
| `forward` | 5.25 from 2025-12-05 | 5.50 from 2026-10-07 is entered |
| `history` | 5.25 from 2025-12-05, 6.00 from 2026-12-04 | 2026-10-07 is `not_entered`; the week of 2026-11-27 is `observed` |
| `same_date` | 5.25 from 2025-12-05, 5.75 from 2026-10-07 | `same_date` |
| `observed` | 5.50 from 2025-12-05 and from 2026-10-07: the live table found on 2026-12-08 | the week of 2026-10-02 is `observed` (RBI 5.25, the table 5.50) |
| `undated` | 5.25 from 2025-12-05 | the change is `undated`, never entered |
| `torn`, `badjson` | none | the folder is refused |

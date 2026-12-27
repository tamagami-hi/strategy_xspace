# The rate import journey's folder

`changes.json` is `tests/fixtures/rates/history/changes.json` (written by `tools/repo-rate` at `71a260c`) edited by hand: the change is RBI's cut to 5.50% from 2025-06-06, with its weeks and previous rate, and `mpc_source` names this edit. It has no `observations.jsonl`, which the import reads as none.

The date is before every row that `serve.sh` (5.50% from today) and the other journeys enter (2026-01-01 and today), so the import finds it `not_entered` (and the week before it, at 6%, `observed` with no rate in force, from the change's own evidence), and entering it changes no rate in force on an archived fixture day. `rateImport.spec.ts` copies it into the app's rates folder, which `serve.sh` starts as `[]`.

# D64 closed: Dhan's lots stand with NSE's matched against them, and a deploy removes the old copies (2026-12-08)

Test stack 0.1.1-dev.1370.g74240b06c on `beonedge`. Each figure was read once, with the command given.

## Dhan's file stands, the day before it NSE's
`ssp_test.sh drive --file .temp/milestones/phase-d/d64close/lotdays.py -- study lotdays.py` (`GET /api/v1/admin/lot-days`):

| date | stands | Dhan | NSE | disagreements |
|---|---|---|---|---|
| 2026-12-08 | dhan | `api-scrip-master-detailed.csv`, 3,590 lots, sha256 `8e99c9a7…` | none | 0 |
| 2026-12-07 | nse | none | `NSE_FO_contract_07122026.csv.gz`, 723 lots, sha256 `a76d778c…` | 0 |
| 2026-12-04 to 2026-12-01 | nse | none | the day's `NSE_FO_contract_*.csv.gz`, 723 lots each | 0 |

2026-12-08 is the first day on which the 09:00 `lot_refresh` read Dhan's detailed master. Each day before it stands on NSE's file, and nothing disagrees.

## The deploy's removal of the old copies (DEP-13, DEP-14)
`ssp_test.sh old-copies` runs the live deploy's own `ssp_remove_old_copies` over the test's `rehearsal/app_data`, reporting only:
- `market`: it would remove 257 files, 872,421,370 bytes, keeping the folder as the mount point;
- `registry`: it would remove 2 files, 2,970,547 bytes, keeping the folder;
- `lots`: it holds no old copy, so nothing is removed.

Nothing was removed here; `--remove` was not run. The live removal shows in the next live deploy's log, which the operator ships (rule 2).

# D76: the repo-rate import's evidence (2026-12-08)

**What this records:** T10 of [the plan](../../completed/rate-import/rate-import-plan.md): (a) `ssp-app check rates` over RBI's figures and the table, and (b) the cost of the market rewrite a forward import queues. Both halves are partial; what is open is listed last.

## (a) `check rates` against the table as copied from live

**The live folder is not ready.** `/srv/data/STRATEGY_SPACE/rates/repo` was absent on `beonedge` at 10:58 IST (`ssh beonedge ls`), and was made empty on the operator's yes at about 11:20 IST. `tools/repo-rate` is not installed there, so the folder holds no `changes.json` yet, and `check rates` in `ssp-check-D76` over it waits (open).

**Meanwhile, RBI's own figures against the live rows.** The folder read is the fixture `tests/fixtures/rates/agree`: `tools/repo-rate --file` over DBIE's Table 5 export of 2026-12-08 (50 weeks, 2025-12-12 to 2026-11-27, sha256 `bc00960d…6f68`). The table is the test stack's copy of the live `risk_free_rates`, read through its admin API by the study's first run, at about 10:45 IST: 15 rows, from 4.00% on 2020-05-22 to 6.00% on 2026-12-04, with 5.25% on 2025-12-05 and 2026-07-23 and 5.50% on 2026-10-07 and 2026-11-16. Its ids were numbered 1 to 15 in date order for the admin-rows file (`.temp`, not kept).

```
ssp-app check rates --rates tests/fixtures/rates/agree --admin <the 15 rows>    # at 74240b06, on the laptop
exit 0: enter [], agree [2026-10-07, row 13], disagreements []
```

So the rows as copied agree with every week RBI's export holds. The 5.50% found wrong on 2026-12-08 is no longer in them: before 2026-10-07 they read 5.25% (fixture `observed` keeps that case). The rows of 2026-07-23 and 2026-11-16 repeat the rate in force and change nothing.

## (b) The rewrite a forward import queues, on the test stack

**How it was made.** The test stack's newest row is already 6.00% from 2026-12-04, RBI's newest change, so there was no forward change left to import. The admin's correction of that row to its own rate (`PATCH /admin/risk-free-rates/{id}`, 6.00 again, through `ssp_test.sh drive study`) queues the same `registry_check` an import of 2026-12-04 queues: `market_days` from 2026-12-04 with no end. The app was 0.1.1-dev.1358 (`e957e2a2`), whose rewrite is the code D76 queues (`jobs::market::write_again`). Read from the test database's `jobs` table (`docker exec ssp-test-postgres psql`, read only):

| queued (IST) | started | ended | wall | market rows | minute rows |
| --- | --- | --- | --- | --- | --- |
| 10:46:59.196 | 10:46:59.223 | 10:47:17.565 | 18.3 s | 12 | 4,650 |

- Its summary: 12 market rows and 4,650 minute rows written, none refused; 716 source-days already registered, none new.
- While it ran, no builder job could be claimed (`queue.rs` CLAIM), so a forward import holds backtests for about 18 s, after the close (the import is claimed only while no session is open).
- **Peak memory was not measured:** the `docker stats` sampler was stopped by mistake before the rewrite. Open.
- The correction left the row's note as the study's and audited `risk_free_rate_corrected` on the test stack only.

## Open

- (a) over the live folder, once `tools/repo-rate` is installed and has written `changes.json` (the operator's).
- (b) one import of a fixture folder through the D76 image on the test stack: the test stack binds the live folder, which no agent writes, so it waits for the tool's first run there. The rewrite's peak memory with it.
- With the folder empty, the first after-close import on any stack running D76 refuses it (`changes.json: no such file in the rates folder`) and shows `rate_import_failed` to the admin until the tool has written its files. That is the import's conservative reading, not a fault.

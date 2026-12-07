# D74's check: withdrawn source-days and the rebuild check on `beonedge` (2026-12-08)

D74 lets the registry's rebuild check take listed source-days as given ([security-id-plan](../../next/security-id-plan.md) §3). It landed at `e958ed9`. This is its check on `beonedge`, on the test stack and on a copy of the test stack's registry. It never wrote the live stack, the live registry or the test stack's own registry, and it moved nothing in the archive (rule 4).

## What ran

- **The build.** `./release_manager/status.sh --do export` of `main` at `e958ed98` gave `0.1.1-dev.1347.ge958ed988.dirty`. The `.dirty` comes from the uncommitted ledger files under `docs/records/` only. `ssp_test.sh load` shipped it, and `ssp_test.sh up` started the test stack on it at 01:35 IST. `/health` answered `{"archive_days":94,"db":"ok","status":"ok"}`. The previous build, `0.1.1-dev.1337.g9c62011a2`, is the "previous release" below.
- **The admin registry check, no list.** `ssp_test.sh drive --file registry_check_study.py -- study registry_check_study.py` signed in as the test admin, called `POST /api/v1/admin/market/registry-check` and read `GET /api/v1/admin/market` until the rebuild check finished (01:46:30 IST).
- **`check register` on a copy.** Each run used a throwaway container from the `ssp-app` image: `--rm --name ssp-check-d74 --network none --user 10001:10001 --read-only --cpus 1 --memory 2g`. The archive was mounted read-only at `/data/archive`. A copy of the test registry (`registry.v1.log`, 3,023,110 bytes, sha256 `345ee9a9…858dfe`) went in `/srv/backup/STRATEGY_SPACE/test/rebuildfix-d74/registry`. For the runs marked *without*, a separate folder held 81 of BANKEX's 82 archive files, all but `2026-08-10.bin.zst`, and was bind-mounted read-only over `/data/archive/INDICES/BANKEX`. `withdrawn.v1.json` listed `{"date":"2026-08-10","source":"INDICES/BANKEX"}` with a reason.

## Results

| run | image | archive | list | exit | rebuild | wall |
| --- | --- | --- | --- | --- | --- | --- |
| admin registry check (test stack) | 1347 | whole | none | done | reproduced over 716 source-days, 16,743 keys, 0 withdrawn | |
| previous release ignores the file | 1337 | whole | present | 0 | reproduced over 716 source-days, 16,743 keys (no `withdrawn` field) | 642 s |
| control | 1347 | without BANKEX 2026-08-10 | none | 1 | differs after 60 source-days, 3,453 keys: "the archive has no INDICES/BANKEX file for 2026-08-10" | 66 s |
| listed | 1347 | without BANKEX 2026-08-10 | present | 0 | reproduced over 715 source-days, 16,540 keys, 1 taken as withdrawn | 579 s |

- With the list, every batch after the withdrawn one was still checked against the ids the log gave. The batch's 203 keys (16,743 − 16,540) are BANKEX's first day.
- No run registered anything: 715 or 716 already registered, 0 refused. After all three runs the copy's log had the same sha256 as the test stack's.
- Peak RSS was 36,588 KiB for the previous release and 43,404 KiB for the listed run. stderr read: "rebuild reproduced over 715 source-days, 1 taken as withdrawn".
- The copy folder was deleted after the runs.

## What it means for live

Live's log holds 8 day records for 2026-11-24, whose files SRC-9 moved aside. Once a release with D74 is live, the admin lists them on `/admin/market` under **Withdrawn source-days**: From and To 2026-11-24, Every source, and the reason. The admin then queues a registry check ([the manual](../../../manual/containers-and-deployment.md#a-source-day-moved-out-of-the-archive-d74)). That check is the operator's.

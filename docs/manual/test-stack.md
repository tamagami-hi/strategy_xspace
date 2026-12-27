# The test stack

**A build is tested on `beonedge`, on the server's own data, in a stack of its own before it goes live (DEP-10).** The operator's words: "you can check from all the data that i have on my server, you can use the servers itself for testing but don't copy the data here, and don't touch the live space or deployed space use the /srv/backup folder as you like." The stack is compose project `ssp_test`, beside the live `strategy_space` and apart from it. Built in D46.

## What it is

| | The test stack | The live stack, for comparison |
| --- | --- | --- |
| Compose project | `ssp_test` | `strategy_space` |
| Containers | `ssp-test-postgres`, `ssp-test-app`, `ssp-test-worker` and `ssp-test-profile`, which sets the job settings by the clock (no feed) | `ssp-postgres`, `ssp-app`, `ssp-worker`, `ssp-feed` |
| Network | the host's, every listener on `127.0.0.1` | bridge networks, `127.0.0.1:47450` and `:47451` published |
| Ports | the app `127.0.0.1:47460`, Postgres `127.0.0.1:47462` | `47450`, `47451` |
| Caps | within 80% of `beonedge` (DEP-16): Postgres 0.5 CPU and 512 MiB, the app 6 and 6 GiB, the worker 6 and 5 GiB, the profile 0.1 and 64 MiB, so no container above 6.4 of 8 cores and 11.6 of 14.6 GiB in all; the app and the worker at CPU weight 256 (the live stack's is 1024) and first for the OOM killer (800 and 900); no swap beyond each memory cap; 256, 512, 512 and 32 processes | 7.5 cores and 9.25 GiB (DEP-6), unchanged (DEP-17) |
| Starts | only by `up`: restart `no`, so a reboot of the box leaves it stopped | by itself, `unless-stopped` |
| Postgres sign-in | its own `pg_hba.conf`: a password (SCRAM) on the loopback, none only on its own socket inside the container (the image's default trusts `127.0.0.1`, and the box is shared) | the image's default, on a bridge network with no published port |
| Data | named volumes `ssp_test_pg` (the database) and `ssp_test_data` (its results and scratch) | `ssp_pg_data`, `/srv/dev_stack/STRATEGY_SPACE/data` |
| Market data folders | `/srv/backup/STRATEGY_SPACE/test/data_home/{market,registry,lots}` (uid 10001), mounted over the volume at `/app/data/<name>`, the worker's `market/` read-only (DEP-12); `registry/` is left from before E9, unread | `/srv/data/STRATEGY_SPACE/{market,registry,lots}` |
| Market data | the archive, the SPAN folder and the repo-rate folder (`/data/rates`, D76; `up` refuses a missing one, which only the operator makes), read-only, never created if missing, the paths and the uid (10001) read from the live `paths.json` | the same mounts |
| FYERS candle files | the downloader's OHLC root, `/srv/data/DATA_DOWNLOADER/OHLC`, read-only at `/data/candles` in the app alone, `SSP_CANDLES_DIR=/data/candles`, never created by docker (D73) | the same root, from `paths.json` (E2 T4) |
| Running day | tickvault's `INDICES`, `INDICES_FnO` and `_instruments` of the live `paths.json`'s `recorder_root`, read-only in the app alone (PRJ-31); `up` refuses a missing one. The six `SSP_LIVE_…` values stand in the test's own `env/ssp_test.env`, written there by the operator ([live-prices.md](live-prices.md)) | the same mounts; the values in its own `.env` |
| Replay store | none: runs read the archive, the store's fallback | `/srv/backup/market_data_cache` |
| Sign-in | no Cloudflare Access: the development sign-in (`SSP_REQUIRE_ACCESS=false` on a loopback address, accounts-and-access §2) as `test@ssp-test.local`, then the app login as `ssp-test-admin` | Access, then the app login |
| Admin tables | copied once, at the first start, from the newest live pre-deploy dump | entered by the admin |
| Lots by day | NSE's contract file from the SPAN folder, and Dhan's public scrip master (`SSP_LOT_MASTER_URL` set in the compose file, no credential) downloaded by the app's own `lot_refresh` each market day from 09:00 IST into its `lots/`; Dhan's lot stands where it was read (SIM-8, D64). Before 2026-12-07 the test stack had no `SSP_LOT_MASTER_URL`, so it never read Dhan's file and showed NSE's days only | the same, `SSP_LOT_MASTER_URL` from the `.env` |
| Analysis limits | the live `.env`'s `SSP_WORKER_CPU_SECONDS` and `SSP_WORKER_WALL_SECONDS`, read at each `up` (DEP-11): 120 and 300 seconds on 2026-11-30; one unset on live stays unset, the worker's default | the same `.env` |
| Jobs | by the clock ([below](#resources-by-the-clock)): 2 builder, 2 per-user and 2 analysis jobs in market hours on a trading day; at every other time a builder job starts whenever the test app has room for it, with no per-user limit, and 2 analyses (DEP-20); the market-hours hold off | the admin's settings, counted (DEP-6, DEP-17) |
| Its folder | `/srv/backup/STRATEGY_SPACE/test` (`beonedge`, 750) | `/srv/dev_stack/STRATEGY_SPACE/strategy_space` |

The candle files are read-only and `beonedge`'s own; nothing here writes them. It never touches the live stack: no docker command of `ssp_test.sh` names the project `strategy_space` or a container that is not `ssp-test-*`, and none edits `/srv/dev_stack` or restarts anything it did not start. Of the live stack it reads only a copy of `paths.json`, for the archive and SPAN paths, the uid, the dump folder and the `.env`'s path; the newest pre-deploy dump, for the admin tables; and two keys of the live `.env`, the worker's CPU and wall-clock seconds per analysis (DEP-11, the operator's answer of 2026-11-30), nothing else of it. No market data leaves the server: the driver runs inside `ssp-test-worker`, and only its JSON answers come back over SSH.

## Where it lives

| What | Where |
| --- | --- |
| The compose file, the script, the gate, `pg_hba.conf`, `profile/profile.sql` and the admin-table SQL | `release_manager/stacks/strategy_space_test/` in the repository, with the deploy's `_shared/_ssp_data_home.sh`; copied to the server's folder by every command |
| The driver | `tools/teststack/driver.py`, with `straddle.json`, a one-day proof strategy |
| The env file, made on the server | `/srv/backup/STRATEGY_SPACE/test/env/ssp_test.env` (mode 600, the folder 700): the database owner's password, the seeded admin's and the development email, from `openssl rand -hex 24`; never printed and never in the repository |
| The test admin's password | `/srv/backup/STRATEGY_SPACE/test/env/admin_password` (mode 600), written by `admin-password` |
| The running version | `/srv/backup/STRATEGY_SPACE/test/version` |
| Its market data folders | `/srv/backup/STRATEGY_SPACE/test/data_home/` (`beonedge`, 770), holding `market/`, `registry/` (left from before E9, unread) and `lots/` (uid 10001) |
| What a rehearsed move reads | `/srv/backup/STRATEGY_SPACE/test/rehearsal/app_data` (uid 10001, 750), made by `seed-move` |
| Images shipped by `load` | `/srv/backup/STRATEGY_SPACE/test/images/<version>/{app,worker}.tar.gz` |

## Starting it

From the repository, on the operator's machine:

```bash
release_manager/stacks/strategy_space_test/ssp_test.sh up 0.1.1-dev.1075.g1eac4dce4.dirty
release_manager/stacks/strategy_space_test/ssp_test.sh status
```

`up VERSION` needs `ssp-app:VERSION` and `ssp-worker:VERSION` on the box (the live release's are; a new build's arrive with `load`). It:

1. copies the stack's files and a copy of the live `paths.json` to the folder;
2. makes the env file once, if it is missing, and writes into it the live `.env`'s two worker limits, each whole seconds or left unset (a recreated worker takes a changed one);
3. runs the gate: compose's own reading of the file (`docker compose config`), checked by `gate.jq` for the project's name, its four services only (Postgres, the app, the worker and the profile), every container named `ssp-test-*`, the host network with no published port, the app and Postgres on `127.0.0.1`, Postgres reading the test's own `pg_hba.conf`, a read-only root with every capability dropped and `no-new-privileges` as the only security option, nothing privileged and no host pid, ipc, devices, user namespace, added capability, host entry, group, sysctl, borrowed volume, build or replaced entrypoint, no command but Postgres's and the profile's, restart `no`, the images `ssp-app`, `ssp-worker` and the pinned Postgres (the profile's too), only the archive, the SPAN folder, the repo-rate folder, the candle root (the app's, at `/data/candles`, with `SSP_CANDLES_DIR` naming it), the test's `pg_hba.conf` and its `profile/` folder (the profile's, at `/etc/ssp-test/profile`) bind-mounted read-only, each at its own place, besides the test's own market data folders where the app reads them (the worker's `market/` read-only), none of them ever made by docker, every volume `ssp_test_*`'s own plain local volume (no other driver, no driver options), no swap beyond a memory cap, a process cap on each, no container's CPU cap above 80% of the box's cores (`nproc`), the memory caps within 80% of its `MemTotal`, and the app and the worker at CPU weight 256 or less. A file that breaks one is refused, and nothing starts. `pg_hba.conf` itself is read too: a network line without `scram-sha-256` is refused;
4. checks the candle files' modes ([below](#the-fyers-candle-files)) and stops at the first that the app cannot read;
5. removes a first start's container left by an interrupted `up`, then refuses when `127.0.0.1:47460` or `:47462` is held by anything that is not `ssp_test`;
6. makes its market data folders, or moves them, with the deploy's own code ([below](#the-market-data-folders-and-the-rehearsal));
7. starts Postgres (recreating it when `pg_hba.conf` has changed, since the bind mount keeps the file it started with), checks `pg_hba_file_rules` for any network rule without a password, and on the first start (no `market_hours_hold` in the settings yet):
   - runs the app once with no archive, so it migrates the database and seeds the test admin but starts no job runner. The runner claims a job within a second of starting, so the admin rows, the hold's setting among them, must be in place before it first runs;
   - copies the admin tables from the newest pre-deploy dump (`*-before-*.dump`) in `/srv/backup/STRATEGY_SPACE/backup/db/` (the rows file is removed on the script's errors and on a signal it receives; a local Ctrl-C does not reach it, since ssh runs it without a terminal; `pg_restore --data-only` of `brokerage_plans`, `charge_rates`, `market_sessions`, `lot_sizes`, `exchange_holidays`, `risk_free_rates`, `market_events` and `settings`, and `market_event_spans` and `full_weekend_sessions` when the dump holds them, into a schema of their own, then into the tables in one transaction; a dump from before migration 0015 holds no spans, so the test's own stay, and its events read as every underlying's, since it has no `underlying` column). Every live user a row names becomes the test admin, so a row keeps whether it was verified. The migrations' seeds are replaced; the test's own job limits stay; the store's budget is not copied; `market_hours_hold` is set off (DEP-17). Users, sessions, strategies, runs, jobs and the audit log are never copied;
8. starts the app and the worker, waits for `/health` to answer `ok`, and prints the status.

The app queues `market_scan` at its start, as live does: it writes a scan record in `source_days` for every archived source-day without an accepted one, the market rows of the accepted index days into the test's `market/`, and the EQUITY records of the candle root ([instrument-keys-plan](../market_data/next/instrument-keys-plan.md) §3). A builder run over a day not scanned yet waits for it (`awaiting_scan`), and a replay of one answers `409 awaiting_scan`.

**Across E9** the test stack is where the upgrade is rehearsed first: the database is backed up, the new build is loaded, and `ssp-app admin fresh-start` is run once with the app stopped, before it serves ([containers-and-deployment](containers-and-deployment.md#the-fresh-start-ssp-app-admin-fresh-start-rel-5)). The first `market_scan` after it scans the whole archive afresh, since `source_days` starts empty.

### Resources by the clock

The test stack is the operator's own and has no fixed job caps after market hours (DEP-16, DEP-17, DEP-20); the live stack's caps, settings and figures are its own and never apply here. The caps above are fixed, so a deploy or an `up` keeps them, and only the job settings change with the clock. `ssp-test-profile` runs `profile/profile.sql` every minute through the app's own database login and writes the settings the claim reads:

| When | `job_room` | Builder jobs | Per user | Analyses |
| --- | --- | --- | --- | --- |
| A trading day, 09:00 to 16:00 IST, and a special session from 15 minutes before it opens to 30 minutes after it closes | false | 2 | 2 | 2 |
| Every other moment: evenings, nights, weekends and holidays | true | by room | no limit | 2 |

A day is a trading day as the app's calendar says: NSE or BSE holds a session, a special F&O session that day (`special_sessions`) or a weekday not in its holidays (`exchange_holidays`, Admin → Holidays). The holidays the admin enters are what make a weekday a holiday, so enter each exchange's year there. A row is written only when its value changes, and each change is printed in `logs profile`. A job running when `job_room` turns off finishes; no new builder job starts above the day's counts.

While `job_room` is true, `ssp-app` judges each builder job (a run, sweep, walk-forward or market read) at its claim, and starts it only when all three hold:

| Gate | Holds when | Read from |
| --- | --- | --- |
| The app's memory | its limit less what it uses holds the budgets of every builder job claimed or running and of this one | the app's cgroup: `memory.max`, less `memory.current` without `memory.stat`'s `inactive_file` (the page cache the kernel reclaims first) |
| The box's memory | `MemAvailable` less those budgets stays at or above a fifth of `MemTotal` (DEP-16's floor) | `/proc/meminfo`, which in the container is the box's own (no lxcfs; on `beonedge` both read `MemTotal: 15275612 kB`) |
| The app's cores | fewer builder jobs run than its CPU quota's cores | the cgroup's `cpu.max`, `600000 100000` for the app's 6 |

The budget is `builder_job_memory_mib`, which the profile writes. A job claimed a second ago has not reached its peak, and a run's peak can come on any day of its range, so every builder job keeps its whole budget reserved until it ends; the app cannot see one job's own memory. An unlimited or unreadable figure (`max`), or a budget that is unset, holds every builder job (rule 7). `profile.sql` sets it to 1,024 MiB, measured on this stack on 2026-12-19 (1.4.1, mimalloc): a whole candle sweep on 6 threads peaked at 688 MiB and a per-second one on 5 threads at 540. Measure again when the threads or the engine's memory change: with no budget, no builder job starts after hours. The builder and per-user counts are not read while `job_room` is true. Admin → Settings' list (`GET /api/v1/admin/settings`) carries `job_room` and the budget where the profile wrote them, and refuses a change to either (`404`); the page shows both read-only ("Written by the test stack's profile") and, while `job_room` is on, reads each of the two counts as "2, not used: builder jobs start by free room"; on this stack it never holds a count to the live app's figure (`config::resources`), which binds the live stack only. The app is given no `SSP_MAX_BUILDER_JOBS` or `SSP_MAX_JOBS_PER_USER`, so its start has nothing of the test's to refuse. The live stack writes no `job_room`, so its claim counts as before.

The profile is mounted as its folder, `profile/`: every `ssp_test.sh` command ships the file anew, as a new inode, which a container that mounts the file itself never sees until it is recreated. Through the folder a shipped profile is read at the next minute. `tests/release/test_stack_profile.sh` checks the clock, the compose file, that a profile shipped again reaches a running container, and the gate.

`status` prints the containers, the version, `/health`, the two volumes' sizes, the worker's two limits, the hold and the last three `market_scan` jobs; `logs [postgres|app|worker]` the last 200 lines.

## The FYERS candle files

The test's own root is `CANDLES_ROOT=/srv/data/DATA_DOWNLOADER/OHLC` in `ssp_test.sh`, never the live `paths.json`'s `candles_root`. The compose file binds it read-only at `/data/candles` in `ssp-test-app` with `create_host_path: false`, so a missing folder stops the start instead of being made by docker as root, and sets `SSP_CANDLES_DIR=/data/candles`. The worker mounts none. The gate refuses a candle mount that is writable, from another source, at another place, in another service, or absent, and a `SSP_CANDLES_DIR` that is not `/data/candles`.

The files are `beonedge`'s, written under its umask 0002 (folders 775, files 664), and the app reads them as uid 10001, so as other. `up` checks first, before anything is moved or started: the root, `1MIN` and every folder under it need `o+rx` and every `.bin.zst` `o+r`; the first that lacks it stops `up`, named with its mode ("refusing the candle files: <path> is mode <mode>…"). Only `1MIN` is walked, and a `.partial` or another name is never read. A cold walk of `1MIN` took 78 s on 2026-12-07 and a warm one 1 s. `tests/release/candle_mount.sh` holds the mount, the refusal and the gate (CI's Release scripts job), and the script now sits in `ssp_test.sh`, `_ssp_test_up.sh` and `_ssp_test_ops.sh`, each under 400 lines, with every command it had.

With the mount, the test stack opens a candle day through the app as any user does: `candle-days` lists a name's days and a replay with `"source": "candles"` opens one ([http-api](../plans/next/http-api.md) §7). `tools/teststack/candle_replay.py`, a study for `drive`, opens one candle day, steps and plays it, reads its series and chain and checks that no candle shows before its close; with `--source archive` it opens the same date from the archive to compare an overlap day both ways:

```bash
$T drive --file tools/teststack/candle_replay.py -- study candle_replay.py --underlying NIFTY --date 2019-03-01
```

## The market data folders and the rehearsal

The test's `market/`, `registry/` and `lots/` sit in `/srv/backup/STRATEGY_SPACE/test/data_home`, mounted where the app reads them as the live ones are (DEP-12). At each `up`, before Postgres starts, `ssp_test.sh` runs the live deploy's own `ssp_prepare_data_home` (`_ssp_data_home.sh`) with `rehearsal/app_data` in the place of the live app data: when a folder is missing it stops the app and the worker, then moves the folder from there, or makes it empty when there is nothing to move, in a one-off `ssp-test-move-<name>` container as uid 10001 with the parent's group added. A folder that exists is never touched. `registry/` is still made and moved as the other two, for a rollback to the release before E9; this release reads nothing in it.

`seed-move VERSION` makes `rehearsal/app_data` once, as the live app data is (uid 10001, mode 750, which `beonedge` cannot read), with a copy of the test volume's `market/` and `registry/`, the test app and worker stopped. So a move is rehearsed on the test's own data:

```bash
T=release_manager/stacks/strategy_space_test/ssp_test.sh
$T down
$T seed-move <version>
$T up <version>     # moves market/ and registry/, makes lots/, then starts
$T up <version>     # moves nothing
$T old-copies       # what the live deploy's code would remove of rehearsal/app_data (DEP-13, DEP-14)
$T old-copies --remove
```

`old-copies` runs the live deploy's own `ssp_remove_old_copies` on `rehearsal/app_data` through the running test image, as `ssp-test-old-copy-<name>`: it reports, or with `--remove` empties, `market/`, `registry/` and `lots/` there when each carries `.ssp-moved`, its folder in `data_home` carries `.ssp-whole` and nothing in it is newer than the mark, keeping the folders ([containers-and-deployment](containers-and-deployment.md#the-market-data-folders-dep-12)). The test keeps no rollback releases, so no release holds them back.

**Rehearsed on 2026-12-02** with the live release's images (`0.1.1-dev.1178.g890f294aa`), before D59's first live deploy:

- `seed-move` copied 259 files, 875,391,917 bytes, from `ssp_test_data` in 4.0 s.
- The first `up` (12.6 s in all, HDD to HDD) moved `market/`, 257 files and 872,421,370 bytes, and `registry/`, 2 files and 2,970,547 bytes, each "every entry checked", and made `lots/` empty, mode 750; the three folders are `10001:10001`, and no `.moving` copy was left. The listing digest of every entry's type, size and path was the same for the volume before, the rehearsal folder after, and the moved folders.
- The app's `registry_check` at its start read the moved folders: "0 source-days registered on 0 dates, 0 new keys, 692 already, … 0 market rows written", so every registered day's per-day and per-minute rows were found in `market/`. `GET /api/v1/admin/market` gave 16,529 ids and 692 registered source-days, as before the move, and 232 underlyings. A one-day `drive … run straddle.json` (2026-12-01) finished `done`. In `ssp-test-worker` `/app/data/market/daily` listed 6 files and refused a write (read-only file system).
- The second `up` stopped nothing and copied nothing (one line: the three folders belong to uid 10001), and the digests were unchanged.
- **The rollback's case:** `up` from the previous `ssp_test.sh` and compose file, which mount the volume alone, started the app on the volume's old copies: `registry_check` again read 692 source-days and wrote 0 market rows, and the admin route gave 16,529 ids. `up` from this change's files then copied nothing back and mounted the folders again, with the same answers.

**Rehearsed again on 2026-12-02 for the two marks** (D59 task 6, the same images):

- The folders the first rehearsal had moved carried no `.ssp-whole`, so `up` stopped before it stopped anything, naming each of the three and the `mv -T` that sets it aside; `ssp-test-app` and `ssp-test-worker` kept their start times.
- Set aside as `beonedge`, the next `up` (7.6 s) moved `market/` (257 files, 872,421,370 bytes) and `registry/` (2 files, 2,970,547 bytes) again and made `lots/`, each with its `.ssp-whole`, and wrote `.ssp-moved` in both old copies; `registry_check` read 692 source-days and wrote 0 market rows. A further `up` stopped nothing and moved nothing.
- A one-off container as uid 10001 then touched `registry/registry.v1.log` and `market/daily/NIFTY.parquet` in the old copies, as a rolled-back release's append and rewrite would. `up` stopped with nothing changed and named both files, with the two ways for each. Running the printed `touch` for `registry/` let its write go; setting `market/` aside with `mv -T` kept its write, and the next `up` moved the old copy anew (257 files, the same bytes). The `up` after that stopped nothing and moved nothing, and `registry_check` again read 692 source-days and wrote 0 market rows.

## Loading a new build

```bash
./release_manager/status.sh --do export
release_manager/stacks/strategy_space_test/ssp_test.sh load release_manager/build/strategy_space/<version>-<stamp>
release_manager/stacks/strategy_space_test/ssp_test.sh up <version>
```

`load BUNDLE_DIR` checks the bundle's `checksums.sha256`, reads each image's digest from its archive's `index.json`, and asks the box about the tag. A tag already there as the same image is left alone; a tag there as another image is refused, since loading would move a tag the live stack may run on. Otherwise it ships `app.tar.gz` and `worker.tar.gz` to `images/<version>/`, checks their SHA-256 on arrival, refuses a tag that is not `ssp-app` or `ssp-worker` and an archive that carries any tag but its own (its `manifest.json`, its OCI index's image names and reference names, and `repositories`), runs `docker load` and checks the tag now names the digest. A bundle's version must be a plain tag. The feed's image is not shipped. A live deploy's prune removes `ssp-*` tags it does not keep; when `up` then says an image is missing, load the bundle again.

A release with migration 0018 enters its stock option rows as live does, once `up` has answered `ok` (ENG-13, [containers-and-deployment](containers-and-deployment.md#the-stock-option-rows-ssp-app-admin-seed-stock-options-eng-13)): `docker exec ssp-test-app ssp-app admin seed-stock-options`.

## Driving it

Once, after the first start:

```bash
release_manager/stacks/strategy_space_test/ssp_test.sh admin-password
```

It makes a new password on the server, sets it with `ssp-app admin reset-password` inside `ssp-test-app` (from stdin, so it is never an argument) and keeps it only in `env/admin_password`.

Then `drive` runs `tools/teststack/driver.py` inside `ssp-test-worker`, which is on the host network and reaches the app at `http://127.0.0.1:47460`:

```bash
T=release_manager/stacks/strategy_space_test/ssp_test.sh
$T drive whoami
$T drive --file tools/teststack/straddle.json -- validate straddle.json
$T drive --file tools/teststack/straddle.json -- run straddle.json --from 2026-11-27 --to 2026-11-27 --capital-paise 50000000
$T drive --file my-sweep.json -- sweep my-sweep.json --from 2026-10-12 --to 2026-11-27 --capital-paise 50000000
$T drive wait run <run_id>
$T drive metrics <run_id>
$T drive trades <run_id>
$T drive trials <sweep_id>
$T drive --file my_study.py -- study my_study.py <its arguments>
```

`drive` sends the driver and each `--file` as a tar on stdin, unpacked into a folder of its own in the worker's tmpfs (`mktemp -d /tmp/ssp-test-drive.XXXXXX`, removed after, so two drives never meet), and runs `python3 -I driver.py --username ssp-test-admin --password-file /dev/stdin ...` with `env/admin_password` on stdin. The driver signs in through the development sign-in and `POST /api/v1/auth/login`, keeps the `ssp_session` cookie and sends the CSRF token as `X-SSP-CSRF` on every change, retries a `429` up to 40 times, and prints one JSON answer on stdout, its progress on stderr:

| Command | What it does |
| --- | --- |
| `whoami` | `GET /api/v1/auth/me` (without the CSRF token) and `GET /api/v1/market/status` |
| `validate SPEC` | `POST /api/v1/strategies/validate` |
| `run SPEC --from D --to D` | validates (a document that is not valid stops here), saves the strategy (a name already taken gets a new version), `POST /api/v1/runs`, waits, then reads its metrics and every trade |
| `sweep SPEC --from D --to D` | the same through `POST /api/v1/sweeps` (`--kind grid` or `random`, `--objective`, `--samples`, `--seed`), then every trial |
| `wait run\|sweep ID` | polls every 5 s until `done`, `failed` or `cancelled`, saying when a job is held and until when |
| `metrics RUN`, `trades RUN`, `trials SWEEP` | the run's metrics, every trade, every trial, page by page |
| `study FILE [ARGS]` | loads `FILE`, a Python file defining `study(client, args)`, and prints what it returns. Inside it the driver is `driver`, and its functions are the toolkit: `driver.validate`, `save_strategy`, `start_run`, `start_sweep`, `wait_for`, `pages`, `metrics`, `trades` and `trials`, each taking the signed-in `client` first, and `client.get(path, **query)` and `client.post(path, body)` for any other route. `docs/engine/reports/2026-11-30/one-book.js` and `exits-create.js` did the same through the live API in a browser |

A run's settings are the driver's arguments: `--capital-paise`, `--fill-model` (`next_touch` unless given), `--fill-delay`, `--plan` (a brokerage plan's id), `--untrusted`, `--accept CODE`. One left out is left to the app, which applies its own or refuses the run, naming the field; the driver invents none.

## Claude through MCP

The MCP server works here without Cloudflare (E28). Access is off on the test stack, so the app takes the connection's Client ID from the request's `CF-Access-Client-Id` header, unchecked, and needs no `SSP_MCP_ACCESS_AUD`.

1. As the admin, on Admin, Claude connections: turn "Claude may connect" on and add a connection for the test user, with any Client ID that looks like one (`ssp-test-laptop.access`).
2. Reach the app through the SSH tunnel, as for the dashboard, and point Claude Code at `http://127.0.0.1:47460/api/mcp` with the header `CF-Access-Client-Id` set to that Client ID. No secret is checked here.

**What that means:** a registered Client ID alone opens the MCP server to anyone with a login on the box, as that connection's user. That is accepted for test data. Turn the switch off, or revoke the connection, when the session ends. The live stack is different: there Cloudflare checks the token's secret before a request reaches the app ([claude.md](claude.md)).

## Proven on 2026-11-30

On `beonedge`, with the live release's images (`0.1.1-dev.1075.g1eac4dce4.dirty`):

- **The first start** (`up`, 11:39 IST, 9.4 s): `/health` answered `ok`, and the admin tables came from `20261128T215857Z-before-0.1.1-dev.1075.g1eac4dce4.dirty.dump`: 1 brokerage plan, 75 charge rows (none verified on live), 9 sessions, 3,116 lot sizes, 2 risk-free rates and 8 settings; live holds no holidays and no events. A second `up`, and `down` then `up`, changed nothing and copied nothing again.
- **The registration** waited for the hold and ran from 15:40:00 to 16:01:29 IST: 668 source-days on 88 dates, 16,227 keys, 504 market rows, on about one core (96 to 99% in three samples) and 35 to 79 MiB. The after-close `registry_check` then added the day's 8 source-days in 16 s.
- **The driver** (`drive ... run straddle.json --from 2026-11-27 --to 2026-11-27 --capital-paise 50000000`, 7 s): the run finished `done` with two trades, NIFTY 25850 CE and PE of the 1 December expiry sold at 09:20:01 for ₹165.35 and ₹169.50 and bought back at 15:15:01 for ₹58.40 and ₹316.70. Gross ₹-2,616.25, charges ₹52.79, net ₹-2,669.04, without brokerage (no plan was given) and from charge rows live has not verified. A two-trial sweep of the entry time over the same day finished too, its 09:20 trial at the run's net to the paisa and its 09:30 trial at ₹-313.33. Run again, the taken name gave the strategy its version 2 and the same net.
- **`load`** of the 1075 bundle found both tags on the box as the same images (`8fea5003daac`, `68b885e4489e`) and shipped nothing, and the box answers `other` for a tag under another digest. Shipping and `docker load` wait for a new build's bundle to be proven.
- **The live containers** `ssp-app`, `ssp-worker`, `ssp-postgres` and `ssp-feed` kept their ids and start times throughout.
- **After the safety review** (review-59; `down` then `up` at 16:25 IST): `pg_hba_file_rules` in `ssp-test-postgres` holds only `local trust` and `scram-sha-256` for `127.0.0.1` and `::1`; `psql -w -h 127.0.0.1 -p 47462` with no password is refused (`fe_sendauth: no password supplied`); `/health` answered `ok` with `db` `ok`; every container's restart policy is `no`, its swap its memory cap and its pids 256 or 512; the gate refused six bad copies of the compose file (restart `unless-stopped`, a privileged service, another `hba_file`, another bind, no swap cap, the wrong image); `drive -- whoami` answered; and the live containers kept their ids and start times.
- **After its follow-up review** (`down --volumes` then `up` at 16:31 IST, 10.4 s): a first start on new volumes ran `initdb` with the test's `pg_hba.conf` in force, copied the admin tables again (the same counts as at 11:39), and left only `local trust` and `scram-sha-256` rules; the owner's password is stored as SCRAM-SHA-256, a passwordless `psql` on the loopback is refused, and `registry_check` started at once, the market being closed. The gate also refused a `seccomp=unconfined` option, a replaced entrypoint, a volume with bind `driver_opts`, a worker command, and a `pg_hba.conf` line with `trust` or `md5`; the live containers kept their ids and start times.
- **The worker's limits** (DEP-11, `up` again): `ssp-test-worker` was recreated with `SSP_WORKER_CPU_SECONDS=120` and `SSP_WORKER_WALL_SECONDS=300` from the live `.env`, and `ssp-test-app` was left running, its registration unbroken; no other key was read. The live containers kept their ids and start times.

## Removing it

```bash
release_manager/stacks/strategy_space_test/ssp_test.sh down            # stops it; the data stays
release_manager/stacks/strategy_space_test/ssp_test.sh down --volumes  # also deletes ssp_test_pg and ssp_test_data
```

`down` runs the gate first, so a compose file naming another volume is refused before `--volumes` could delete it. After `down --volumes` the next `up` is a first start again, with the admin tables copied from the newest dump; the market data folders stay, as the live ones do, so the first `market_scan` scans every day again into the new database and finds each market row already there. The folder `/srv/backup/STRATEGY_SPACE/test` (the env file, the shipped images) is removed by hand when the stack is down; its market data folders and `rehearsal/app_data` belong to uid 10001, so they go first, from a one-off container as that uid:

```bash
ssh beonedge 'docker run --rm --pull never --name ssp-test-clean --network none --user 10001:10001 --group-add 1000 --entrypoint rm --mount type=bind,src=/srv/backup/STRATEGY_SPACE/test,dst=/test ssp-app:<version> -rf /test/data_home/market /test/data_home/registry /test/data_home/lots /test/rehearsal/app_data'
ssh beonedge rm -rf /srv/backup/STRATEGY_SPACE/test
```

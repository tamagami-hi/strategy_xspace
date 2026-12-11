# strategy_space on the VPS

This guide is shipped with every release into `/srv/dev_stack/STRATEGY_SPACE/strategy_space`. Everything below works with nothing but SSH.

```bash
ssh beonedge
cd /srv/dev_stack/STRATEGY_SPACE/strategy_space
```

## What runs

| Container | Image | CPUs | Memory | Network | Reachable from |
| --- | --- | --- | --- | --- | --- |
| `ssp-app` | `ssp-app:<version>` (shipped) | 3 | 3 GiB | `default`, `internal` | `127.0.0.1:47450` on the host; cloudflared → host nginx (`edge/`) → here |
| `ssp-worker` | `ssp-worker:<version>` (shipped) | 3 | 5 GiB | `internal` | nothing: it claims `analysis` jobs from Postgres |
| `ssp-feed` | `ssp-feed:<version>` (shipped) | 0.5 | 256 MiB | `default`, `internal` | `127.0.0.1:47451` on the host; host nginx's `/api/feed/` → here |
| `ssp-postgres` | `postgres:17.11-alpine`, pinned in the compose file, pulled here | 1 | 1 GiB | `internal` | `ssp-app`, `ssp-worker` and `ssp-feed` only |

The caps add up to the stack's 7.5 cores and 9.25 GiB (DEP-6); work runs through the session, inside them. `internal` has no way out; `default` is what lets `ssp-app` fetch Cloudflare's keys and the lot master from `images.dhan.co`, and `ssp-feed` fetch the keys.

| Mount | In | Host path | Access |
| --- | --- | --- | --- |
| `/data/archive` | `ssp-app`, `ssp-feed` | `/srv/data/DATA_DOWNLOADER/ARCHIVE` (tickvault's) | read-only |
| `/data/span` | `ssp-app` | `/srv/data/STRATEGY_SPACE/span` (NSE's SPAN and exposure margin files, from the operator's script) | read-only |
| `/data/candles` | `ssp-app` | `/srv/data/DATA_DOWNLOADER/OHLC` (the FYERS candle files, `tools/fyers`'s, `beonedge`'s) | read-only, never made by docker |
| `/data/store` | `ssp-app` | `/srv/backup/market_data_cache` (the replay store) | read-write, uid 10001 |
| `/data/store` | `ssp-feed` | the same | read-only |
| `/app/data` | `ssp-app`, `ssp-worker` | `/srv/dev_stack/STRATEGY_SPACE/data` (every user's results, the app's scratch) | read-write, uid 10001 |
| `/app/data/market` | `ssp-app` | `/srv/data/STRATEGY_SPACE/market` (the compact SPAN tables, the per-day and minute market tables) | read-write, uid 10001 |
| `/app/data/market` | `ssp-worker` | the same | read-only |
| `/app/data/registry` | `ssp-app` | `/srv/data/STRATEGY_SPACE/registry` (the security ids) | read-write, uid 10001 |
| `/app/data/registry` | `ssp-feed` | the same | read-only |
| `/app/data/lots` | `ssp-app` | `/srv/data/STRATEGY_SPACE/lots` (the lot files the app downloads) | read-write, uid 10001 |
| `/var/lib/postgresql/data` | `ssp-postgres` | named volume `ssp_pg_data` | its image's `postgres` user |

No container mounts a capture folder. The candle files are `beonedge`'s (folders 775, files 664), so the app reads them as other: a deploy or a reload refuses a missing root, one with no `1MIN` folder, a folder or day file under `1MIN` without `o+rx` or `o+r`, and a mount that is writable, elsewhere or in another service; a rollback never checks them (E2 T4). `ssp-app`, `ssp-worker` and `ssp-feed` run as uid 10001, the uid tickvault writes the archive with (mode 0600). The `beonedge` user can list the archive but cannot read its files, and cannot enter `/srv/dev_stack/STRATEGY_SPACE/data`; that is expected.

**The market data folders** (DEP-12) live on the market-data drive, under `/srv/data/STRATEGY_SPACE` beside `span/`, and are mounted where the app always read them, so no path inside a container changed. The deploy makes them for uid 10001 in a one-off `ssp-move-data-<name>` container, with no sudo. The first deploy that mounts them moved `market/` and `registry/` out of the app data with the app stopped, and checked every entry. The copies it left in `/srv/dev_stack/STRATEGY_SPACE/data/market` and `/registry` are what a rollback to the release before reads, as they stood at the move; a later release removes them. Users' results, sweeps, analyses and Postgres stay on the SSDs.

**The feed's read-only role.** `ssp-app` makes the role `ssp_feed` at every start, with the password in `SSP_FEED_DATABASE_URL` and `SELECT` on `risk_free_rates`, `market_sessions`, `lot_sizes` and `charge_rates` and nothing else. Compose hands each container only the keys its service names, so `ssp-feed` holds neither the owner's password nor the admin's.

**The market-hours hold** (PRJ-6 as replaced on 2026-11-23). Backtests, sweeps, walk-forwards, analyses, replays with a strategy, transcodes and the system jobs run through the F&O session; the operator measured a backtest and the store's decompression at 15 to 20% of the CPU. The hold stays as the admin's setting **Settings → market_hours_hold**, off: turned on, nothing runs while either exchange's F&O session is open (PRJ-8), work waits in the queue, and a job still running at the open (or when the hold is turned on) is stopped and queued again; turned off, the queue starts at once, with no restart. Signing in, building strategies, reading results and the market data API are never held. A deploy restarts the jobs that are running, so deploy outside the session and when none is.

## Everyday commands

```bash
./strategy_space_deploy.sh                 # deploy the staged release (asks first)
./strategy_space_deploy.sh --reload        # recreate the containers after editing .env
./strategy_space_rollback.sh --list        # releases and dumps available
./strategy_space_rollback.sh               # back to the newest archived release
./strategy_space_rollback.sh --to <ver>    # back to a specific release
cat app-version.json                       # what is live, and what was before it
docker logs --tail 100 ssp-app             # likewise ssp-worker, ssp-feed, ssp-postgres
curl -fsS http://127.0.0.1:47450/health
curl -fsS http://127.0.0.1:47451/health
docker exec -it ssp-app ssp-app admin reset-password
```

`status` in a `/health` reads `unconfigured` when `.env` lacks something, and that container's log names it. The deploy warns and carries on, since a rollback cannot fix a `.env`. `ssp-feed` reads `unconfigured` until `SSP_FEED_ACCESS_AUD` is set, which waits for the feed's first consuming application.

## The first start

- **The deploy stops and removes `ssp-placeholder`** just before it starts the stack. If that first deploy fails there is no release to fall back to, so the hostname answers 502 until it succeeds. Its log is under `/srv/backup/STRATEGY_SPACE/logs/app`.
- **`ssp-app` needs `SSP_ADMIN_USERNAME` and `SSP_ADMIN_PASSWORD`** while no admin exists, and stops without them. Once the admin exists both are ignored, and the password may leave `.env`. No account holds an email (ACC-1): an `SSP_ADMIN_EMAIL` still in `.env` is not read, and every teammate signs in to Access with the company's one Google account, then with their own user id and password.
- **`POSTGRES_USER`, `POSTGRES_PASSWORD` and `POSTGRES_DB` count only when `ssp_pg_data` is first made.** Editing them later changes no role.
- **`ssp-feed` starts beside `ssp-app`, before its role exists,** so the first start logs one `the feed's sources were not reloaded` in `ssp-feed` and one failed sign-in for `ssp_feed` in `ssp-postgres`. It tries again each minute, and that clears it.
- **The first `registry_check` is a long job.** It registers the whole archive and writes the market table (`check register` took 689 s over it on 2026-10-31), and with the hold on it waits for the close like every job. Until it ends, a day it has not reached cannot be backtested. With `SSP_CACHE_BUDGET_GIB` set it queues a `transcode` for the days it added; unset, nothing is transcoded and every day replays from the archive.
- **`risk_free_rates` starts empty, and is never seeded or fetched** (ENG-8). See below.

## Until the repo rate is entered

Fills, charges and P&L need no rate, so runs work. A day with no rate row in force has **no IV and no Greeks**, and each of these reads unknown, never a default:

| Where | What it reads |
| --- | --- |
| a chain, in the dashboard, a replay and `/api/feed/v1` | IV and Greeks null, `risk_free_rate_ppb` null |
| a strike chosen by delta | not resolved: the run logs `no_risk_free_rate` for the day and enters nothing on that rule; strikes by ATM, offset, exact value or premium are unaffected |
| the market table | `atm_iv_open` and `atm_iv_close` null, so `iv_rank` is unknown and a `filters.regimes` keeps no entered day |
| the analyses | attribution's days say `no_risk_free_rate`, the smile's `no_rate` |
| ratios on capital | computed with no rate deducted, and the metrics say so |

The admin enters the rate on the risk-free rates page, from the archive's first day on (`/api/v1/admin/risk-free-rates`). The days it covers have their market rows written again, and `ssp-feed` reads it within a minute. A run keeps the rate table it ran with, so a run made before the rate has to be run again to use it.

## Backups and the way back

Every deploy dumps the database to `/srv/backup/STRATEGY_SPACE/backup/db` before it changes anything, and keeps the newest 14. A rollback swaps the images and the compose file and leaves the database, the replay store, `/app/data` and the market data folders as they are: the previous release starts on a schema a later one migrated, because `ssp-app` and `ssp-worker` accept migrations they do not know and a schema only adds (RULES.md rule 9). So a rollback needs no dump.

A dump is for a migration that went wrong, and restoring one **discards everything written since**. It is your decision and it is not scripted:

```bash
docker stop ssp-app ssp-worker ssp-feed
docker exec -i ssp-postgres sh -c 'pg_restore --clean --if-exists --username="$POSTGRES_USER" --dbname="$POSTGRES_DB"' \
    < /srv/backup/STRATEGY_SPACE/backup/db/<dump>
docker start ssp-app ssp-worker ssp-feed
```

Roles are not in a dump: `ssp-app` makes `ssp_feed` again at its start.

## The replay store

`/srv/backup/market_data_cache` holds what the app derives from the archive to replay it fast. It is a cache: every byte in it can be rebuilt from the archive, which is never modified. A rollback leaves it as it is, so its format stays readable by the release before.

To rebuild it from scratch, stop what reads it, empty the directory **as uid 10001**, and start them again:

```bash
docker stop ssp-app ssp-feed
v="$(jq -r .version app-version.json)"
docker run --rm --name ssp-clear-store --user 10001:10001 --network none --entrypoint sh \
    -v /srv/backup/market_data_cache:/c "ssp-app:$v" -c 'rm -rf /c/* /c/.[!.]*'
docker start ssp-app ssp-feed
```

Never delete or chmod anything under `/srv/data/DATA_DOWNLOADER/ARCHIVE`: it belongs to tickvault.

## The SPAN files

A margin analysis reads NSE's files under `/srv/data/STRATEGY_SPACE/span` (`SSP_SPAN_DIR`, which compose sets; the `.env` needs no line for it). Nothing here writes or deletes them. What the app parses out of them, about 3.7 MB a file, is kept in `/srv/dev_stack/STRATEGY_SPACE/data/market/span` and made again when missing or damaged, so it may be deleted while no job runs. A day with no file reads unknown, with its reason, on the analysis's page; a folder or file uid 10001 cannot read reads `unreadable`, and the deploy warns of it. A margin that cannot keep its parsed table (a full disk) is worked out all the same and says so once in the log.

## The `ssp-app check` runners

`ssp-app check decode`, `check register`, `check run`, `check store` and `check signature`, and `ssp-feed check`, read the finished archive with no `.env`, database or network, at any time (PRJ-10). Run them in a throwaway container named `ssp-check-<name>` as uid 10001 with the archive read-only and no network, within the app's caps; `docs/manual/containers-and-deployment.md` has each command line. Never point one at the live `/app/data`.

## Sharing the box

The box also runs the `boe-*`, `market-data-*`, `cbl-*` and `aie-*` stacks, and `market-data-*` captures the session every trading day. The caps above keep a backtest from starving that capture: never raise one unasked. Every docker command here is scoped to project `strategy_space`, the `ssp-*` containers and the `ssp-*` images. Never prune globally, and never restart `cloudflared`.

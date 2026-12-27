# Containers and deployment

Everything needed to put StrategySpace on `beonedge` behind `strategyspace.beonedge.in`. The release pipeline itself is in [release_manager/README.md](../../release_manager/README.md); this page is the one-time setup around it, adapted from env_home's `docs/manual/deployment.md`, which did the same for the broker login service. **Step 0 is done** (2026-10-28, provisioned the same evening). **Done 2026-10-29:** step 1.1 (the tunnel rule) and 1.2 (the DNS record), by the session over SSH with no sudo, step 1.3 (the nginx site), 1.4 (the `cloudflared` restart), the data directory of step 0, and step 2's dashboard application. **Still the operator's:** step 3.

## The box (verified 2026-10-28)

| Fact | Value |
| --- | --- |
| SSH | `ssh beonedge` (Tailscale, user `beonedge`, in the `docker` group, no passwordless sudo) |
| Size | 8 cores, 14.9 GiB RAM, 3 GiB swap |
| Disks | `/srv/dev_stack` SSD (434 G free); `/srv/data` HDD (`sdc`, ext4: the archive, the SPAN files and the app's market data folders, 1.7 T free); `/srv/backup` HDD (1.7 T free, read 98–193 MB/s) |
| Edge | tunnel **beus**, `cloudflared` as a systemd service, **locally managed**: routes live in `/home/beonedge/.cloudflared/config.yml`. Every hostname goes to the host nginx on `localhost:80`, which routes by name |
| Neighbours | `boe-*`, `market-data-*` (tickvault), `cbl-*` (broker login, 47440), `aie-*`; ports 47410–47434 and 47440 taken. This stack uses **47450** (the app) and **47451** (the market data API) |
| Deploy root | `/srv/dev_stack/STRATEGY_SPACE` (`beonedge`, 750, provisioned) |
| Backup root | `/srv/backup/STRATEGY_SPACE` (`beonedge`, 750, provisioned) |
| Archive | `/srv/data/DATA_DOWNLOADER/ARCHIVE`, uid 10001, files mode 0600 |
| SPAN files | `/srv/data/STRATEGY_SPACE/span` (`beonedge`, 775; one folder a trade date under `nse/`, 755, files 644), fetched by the operator's script (`tools/span-fetch/`, ANA-20), read-only to `ssp-app`. A margin analysis reads them; compose sets `SSP_SPAN_DIR`, so the `.env` needs no line for it |
| Repo-rate files | `/srv/data/STRATEGY_SPACE/rates/repo` (`beonedge`, made by the operator for uid 1000, who runs `tools/repo-rate`), RBI's weekly figures and their dated changes (`changes.json`, `observations.jsonl`, `files/`), read-only to `ssp-app` at `/data/rates`; the import reads it within a minute of a change while no session is open, and otherwise after the close (ENG-8, D76). Compose sets `SSP_RATES_DIR`, so the `.env` needs no line for it |
| Candle files | `/srv/data/DATA_DOWNLOADER/OHLC` (`beonedge`, folders 775, files 664), the FYERS candles `tools/fyers` writes, read-only to `ssp-app` and `ssp-feed` alone at `/data/candles`, read as other and never made by docker (E2 T4). Compose sets `SSP_CANDLES_DIR`, so the `.env` needs no line for it |
| Running day | `/srv/dev_stack/DATA_DOWNLOADER/MARKET_DATA/{INDICES,INDICES_FnO,_instruments}` (uid 10001), tickvault's unfinished files of the day and its instrument lists, read-only to `ssp-app` alone, for What if on the running day (PRJ-31, [live-prices.md](live-prices.md)). Never the folder above them, never made by docker; a deploy refuses a missing one |
| Market data folders | `/srv/data/STRATEGY_SPACE/market`, `registry` and `lots` (uid 10001), mounted at `/app/data/<name>` and made by the deploy (DEP-12, [below](#the-market-data-folders-dep-12)) |
| Replay store | `/srv/backup/market_data_cache` (uid 10001, 750, empty) |
| Source boundary | finished files under the archive only (FEED-3, FEED-4), but for What if on the running day, which reads the row above (PRJ-31) |
| Until the first deploy | `ssp-placeholder` (an unprivileged nginx, read-only, serving `release_manager/stacks/strategy_space/placeholder/`) holds `127.0.0.1:47450`, so the hostname shows a page instead of a 502; `status.sh --diagnose` sees 47450 in use while it runs, and the first deploy stops and removes it before `ssp-app` binds the port (step 3) |

## Step 0: the three directories (once, needs your sudo password; done 2026-10-28)

```bash
ssh -t beonedge sudo install -d -o beonedge -g beonedge -m 750 /srv/dev_stack/STRATEGY_SPACE /srv/backup/STRATEGY_SPACE
ssh -t beonedge sudo install -d -o 10001 -g 10001 -m 750 /srv/backup/market_data_cache
```

The replay store belongs to uid 10001 because the app runs as that uid to read tickvault's archive (SRC-4). Then `./release_manager/status.sh --do provision` and `--diagnose`: it should report only the missing `.env`.

**The data directory** the app and the analytics worker share ([architecture](../plans/next/architecture.md) §4), on the SSD, owned by the uid every container runs as. **Done 2026-10-29** by the operator (made as root 755 first, then `chown 10001:10001` and `chmod 750`; checked: `10001:10001 750`):

```bash
ssh -t beonedge sudo install -d -o 10001 -g 10001 -m 750 /srv/dev_stack/STRATEGY_SPACE/data
```

Since D59 it holds every user's results and the app's scratch; the market data folders are on the market-data drive ([below](#the-market-data-folders-dep-12)).

**No capture-folder setup:** StrategySpace reads finished archived days only (FEED-3, FEED-4). There is no live mount, tailer or broker request to configure; today's data comes from the broker API in the operator's other applications. This documentation correction changes no environment example or deployment code.

## Step 1: the subdomain and the tunnel (DEP-2)

The route follows every other `beonedge.in` site: tunnel → host nginx on `:80` → the app on `127.0.0.1:47450`, and `/api/feed/` → the market data API on `127.0.0.1:47451` (both unbuffered for server-sent events). Both files are in [`release_manager/stacks/strategy_space/edge/`](../../release_manager/stacks/strategy_space/edge/).

**1. The tunnel rule** (no sudo; the file belongs to `beonedge`). **Done 2026-10-29** (backup `config.yml.bak-20261029-154637`; validated, the rule matches `strategyspace.beonedge.in`). Back up `~/.cloudflared/config.yml`, add the rule from `cloudflared-ingress.yml` **above** the final `- service: http_status:404`, and check it:

```bash
ssh beonedge 'cp ~/.cloudflared/config.yml ~/.cloudflared/config.yml.bak-$(date +%Y%m%d-%H%M%S)'
ssh beonedge 'cloudflared tunnel ingress validate && cloudflared tunnel ingress rule https://strategyspace.beonedge.in'
```

**2. The DNS record** (no sudo; uses the tunnel's `cert.pem`). **Done 2026-10-29:** the proxied CNAME `strategyspace.beonedge.in` to the tunnel `beus`. It creates the proxied CNAME to the tunnel. Check the reply names `strategyspace.beonedge.in` exactly, not the name with another zone appended:

```bash
ssh beonedge 'cloudflared tunnel route dns beus strategyspace.beonedge.in'
```

**3. The nginx site** (your sudo). It admits only `127.0.0.1` and `::1`, so nothing but cloudflared reaches the app through nginx. **Done 2026-10-29** by the operator (`nginx -t` passed; checked from the box: `/` answers 200 from the placeholder, `/api/feed/` 502 until the feed exists). The file was staged at `beonedge:/tmp/nginx-strategy-space.conf` on 2026-10-29; the `scp` repeats that:

```bash
scp release_manager/stacks/strategy_space/edge/nginx-strategy-space.conf beonedge:/tmp/nginx-strategy-space.conf
ssh -t beonedge 'sudo install -m 644 /tmp/nginx-strategy-space.conf /etc/nginx/sites-available/strategy-space && sudo ln -sfn /etc/nginx/sites-available/strategy-space /etc/nginx/sites-enabled/strategy-space && sudo nginx -t && sudo systemctl reload nginx'
```

**4. Load the tunnel rule** (your sudo). **Done 2026-10-29 at 15:57 IST** by the operator, after the close: all four tunnel connections registered again, and every `beonedge.in` site answered afterwards. A locally managed tunnel reads its config only at start, so this restarts it, and **every `beonedge.in` site drops for a few seconds**. Never during market hours: tickvault and the broker login depend on the box being reachable.

```bash
ssh -t beonedge 'sudo systemctl restart cloudflared && systemctl is-active cloudflared'
```

Until the app is deployed, `https://strategyspace.beonedge.in` shows the placeholder page (or 502 from nginx when no placeholder runs), behind Access. Never publish 47450 or 47451 any other way.

## Step 2: Cloudflare Access (DEP-3)

Google is already an identity provider on this Cloudflare account (env_home's deployment manual, step 2), and the reusable policy **only me** already exists.

Zero Trust → Access controls → Applications → **Create new application → Self-hosted and private**:

| App | Destination | Policy | Sign-in |
| --- | --- | --- | --- |
| `strategy-space` | `strategyspace.beonedge.in`, whole host | a policy of its own, **strategy-space team** (Allow, the company's one Google account; ACC-1) | Google only, instant authentication on, 24 h session. **Done 2026-10-29**, the policy admitting `beonedgellp@gmail.com`, the account everyone signs in to Google with (ACC-1, 2026-11-22) |
| `strategy-space-feed` | `strategyspace.beonedge.in/api/feed` | one policy with the action **Service Auth** naming each consuming application's token, not "any service token" (ACC-4, FEED-2) | a service token per consuming application, named after it (`feed-research-scripts`); a token lives one year unless another duration is chosen, and an expired one stops without a word from here. **Deferred** until it is set up with the operator, for their own research scripts first (FEED-6, E29 T14); until then `/api/feed` falls under the team policy, so no application reaches it, and `ssp-feed` refuses everything but `/health` while `SSP_FEED_ACCESS_AUD` is empty |
| `strategy-space-mcp` | `strategyspace.beonedge.in/api/mcp` | one policy with the action **Service Auth** naming each Claude connection's token, not "any service token" (E28) | a service token per Claude connection ([claude.md](claude.md)). With any other action Cloudflare asks for a Google sign-in. For claude.ai and the Claude apps, the application's `read_service_tokens_from_header` is set to `Authorization`, through Cloudflare's `cf` command line or API only. **Deferred** until the operator's go (E28 T12); until then `/api/mcp` falls under the team policy, and the app refuses it anyway while `SSP_MCP_ACCESS_AUD` is empty |

**Why a policy of its own:** the reusable **only me** policy also guards the broker login and the `gtsalgoresearch.online` console, so anyone admitted to it would reach those too. Access matches the most specific path first, so the order of the two applications does not matter.

Each application's Overview page shows its *Application Audience (AUD) Tag*: the first is `SSP_ACCESS_AUD`, the second `SSP_FEED_ACCESS_AUD`, the third `SSP_MCP_ACCESS_AUD`. The app refuses to start when the third equals the first, since a person's sign-in would then open the MCP door. `SSP_ACCESS_TEAM_DOMAIN` is `https://summer-wave-bff1.cloudflareaccess.com`, and the dashboard application's AUD tag is `57aa5b1b1a3b97ac51012e688d5596db27a5fd44e5cb91056a7ac570b342ca23` (public: it appears in every login redirect; it goes in the `.env` with the rest). Check from outside that `/` and `/health` redirect to the Access login; once the feed's application exists, that `/api/feed/v1/days` without a service token gets 403 from Cloudflare.

**A service token per application** (when one is connected): Access controls → Service credentials → **Create service token** (e.g. `charts-app`). Cloudflare shows the secret once; it goes straight into that application's own configuration, never into this repository or this stack's `.env`. Name the token in the feed application's policy, and revoke it when the application is retired: that application stops at once. Emptying `SSP_FEED_ACCESS_AUD` and reloading stops every one.

**After Access, the app's own login** (ACC-1): the admin seeded from the `.env` signs in first and creates each teammate's account by username; a teammate signs in to Google with the same company account, then with their own user id and password. No account holds an email ([accounts-and-access](../completed/accounts/accounts-and-access.md)).

## Step 3: `.env` and the first deploy

1. `./release_manager/status.sh --do provision`: it stages the current `.env.example`, makes the dump folder and reports on the data folders. No sudo is left to do; Diagnose names any that is.
2. Write `/srv/dev_stack/STRATEGY_SPACE/strategy_space/.env` from `.env.example`, then `chmod 600` it. Compose hands each container only the keys its service names, and sets the paths and addresses itself, so these are the values to set. **Passwords are letters and digits only** (`openssl rand -hex 24`): two of them sit inside URLs, and Compose expands a `$` in any value, silently cutting it short.

   | Variable | Value |
   | --- | --- |
   | `POSTGRES_USER`, `POSTGRES_PASSWORD` | the owner role: a name and a password of your choosing. They count only when `ssp_pg_data` is first made |
   | `POSTGRES_DB` | `strategy_space` |
   | `SSP_DATABASE_URL` | `postgres://<POSTGRES_USER>:<POSTGRES_PASSWORD>@ssp-postgres/strategy_space` |
   | `SSP_FEED_DATABASE_URL` | `postgres://ssp_feed:<a second password>@ssp-postgres/strategy_space`; `ssp-app` gives the role that password and nothing but `SELECT` on the risk-free rates, the sessions, the special sessions, the lot sizes, the charge rates and the scan records ([architecture](../plans/next/architecture.md) §7), the last three for what can be backtested ([underlyings.md](underlyings.md)) |
   | `SSP_ADMIN_USERNAME`, `SSP_ADMIN_PASSWORD` | the admin `ssp-app` seeds at its first start (ACC-3); it stops without them while no admin exists. The password is 12 to 256 characters and not the username, and may then leave the file. An `SSP_ADMIN_EMAIL` from an earlier `.env` is not read (ACC-1) |
   | `SSP_ACCESS_TEAM_DOMAIN` | `https://summer-wave-bff1.cloudflareaccess.com` (step 2) |
   | `SSP_ACCESS_AUD` | the dashboard application's AUD tag (step 2) |
   | `SSP_MCP_ACCESS_AUD` | the MCP application's AUD tag (step 2), once it exists; empty, `/api/mcp` refuses everyone and the app logs so at its start |
   | `SSP_CACHE_BUDGET_GIB` | the replay store's budget, your number (CACHE-3); empty, nothing is transcoded and every day replays from the archive |
   | `SSP_LOT_MASTER_URL` | as `.env.example` holds it |

   `SSP_SPAN_DIR` stays empty like the other paths: compose sets it to the mount, `/data/span`. A deploy refuses to start when the folder is missing, because docker would create it as root and the script that fetches the files could no longer write there. It warns when uid 10001 cannot list the newest day or read its first file, as Diagnose does from the modes, and a rollback is never refused for the folder: a release before it mounts none.

   `SSP_RATES_DIR` stays empty too: compose sets it to `/data/rates`. **Make the folder before the deploy** (`mkdir -p /srv/data/STRATEGY_SPACE/rates/repo` as the user that runs `tools/repo-rate`, its README): a deploy refuses to start without it, since docker would make it as root and the tool could no longer write there, and a rollback only warns. Until the tool has written `changes.json`, the import is refused, once, and the admin sees `rate_import_failed`.

   `SSP_CANDLES_DIR` stays empty as well: compose sets it to `/data/candles`. A deploy or a reload refuses to start when `candles_root` is missing from `paths.json`, the root or its `1MIN` folder is missing, a folder under `1MIN` lacks `o+rx` or a `.bin.zst` lacks `o+r` (the first is named with its mode), or the candle mount is anything but read-only in the app alone. A rollback never checks the candle files, since a release before E2 T4 mounts none.

   `SSP_INSTRUMENTS_DIR` and `SSP_RUNNING_DIR` stay empty: compose sets them. The six `SSP_LIVE_…` values are for live prices, all or none; [live-prices.md](live-prices.md) says what each is and what the app does without them.

   Leave `SSP_FEED_ACCESS_AUD` empty until the feed's Access application exists (step 2): `ssp-feed` then reads `unconfigured` and refuses every request but `/health`. Leave `SSP_MCP_ACCESS_AUD` empty until the MCP application exists: then nothing reaches the MCP server, and the admin's Claude connections page says so. A Claude connection also needs the admin's switch on and its Client ID registered there ([claude.md](claude.md)). The rest stay empty or as `.env.example` holds them.
3. `./release_manager/status.sh --diagnose`: no blockers, and 47450 held by the placeholder.
4. `./release_manager/status.sh --do export`, then `--do deploy` (or the menu). The first deploy stops and removes `ssp-placeholder` before `ssp-app` binds 47450. **A deploy need not wait for the market to close (DEP-7):** it goes out as soon as the push's CI is green, with the operator's go. It restarts only the `ssp-*` containers, never the tunnel, so tickvault and the other `beonedge.in` sites stay up. Since D8 jobs run through the session (PRJ-6, the admin's hold off), so a deploy stops any job running then; check Admin, Jobs first.

[`APP_GUIDE.md`](../../release_manager/stacks/strategy_space/APP_GUIDE.md) has what to expect at the first start, what reads unknown until the repo rate is entered, and how a dump is restored.

## The market data folders (DEP-12)

What the app keeps of the market lives on the market-data drive, under `/srv/data/STRATEGY_SPACE` beside `span/`; users' results, sweeps and analyses, the app's scratch, the release images and Postgres stay on the SSDs. Every raw file is kept: nothing is reduced to its extract (the operator, 2026-12-02).

| On the host | In the containers | What |
| --- | --- | --- |
| `/srv/data/STRATEGY_SPACE/market` | `/app/data/market`: read-write in `ssp-app`, read-only in `ssp-worker` | `span/` (the compact SPAN tables), `daily/` and `minutes/` (the per-day and per-minute market tables, Parquet) |
| `/srv/data/STRATEGY_SPACE/registry` | `/app/data/registry`: still mounted, read-write in `ssp-app`, read-only in `ssp-feed`, and read by neither since E9 | the retired security-id registry (`registry.v1.log` and its lock), left on disk, unread, until the local session removes it; the mount stays for a rollback to the release before E9 |
| `/srv/data/STRATEGY_SPACE/lots` | `/app/data/lots`: read-write in `ssp-app` | the lot files the app downloads (SIM-8) |
| `/srv/dev_stack/STRATEGY_SPACE/data` | `/app/data`: read-write in `ssp-app` and `ssp-worker` | `users/` (every run, sweep and analysis) and `tmp/` |

Each folder is mounted over the app data's own name, so no path inside a container changed and no setting with it. `paths.json` names them `market_root`, `registry_root` and `lots_root`, and `paths_validate` refuses one that nests with another, the app data, the stack directory, the archive, the SPAN folder or the replay store. The worker reads the underlying's per-day market table for an analysis and writes nothing there, so its mount is read-only.

**Owned by uid 10001, with no sudo.** `/srv/data/STRATEGY_SPACE` belongs to `beonedge` (775), which cannot make a folder of uid 10001's. The deploy makes each missing one in a one-off container, `ssp-move-data-<name>`, from the incoming `ssp-app` image: uid 10001 with the parent's group added (`--group-add`), whose write on the parent is what lets it make the folder, with no network, a read-only root and every capability dropped. ACLs set by `beonedge` were the other way; they leave the folder `beonedge`'s, with a mask and default entries to keep right. A deploy whose parent folder is missing stops at its checks, before anything changes, and says to run `mkdir -p` as `beonedge`.

**The move, once.** The first deploy that mounts the folders moves `market/` and `registry/` out of `/srv/dev_stack/STRATEGY_SPACE/data`:

1. after the database dump and the new images' load, it asks each folder what it is, in one-off `ssp-move-data-check-<name>` containers that read everything read-only, and stops there, with nothing stopped or changed and the running release untouched, when a folder needs a decision (below);
2. it stops `ssp-app`, `ssp-worker` and `ssp-feed`, so nothing holds or writes the folders during the copy;
3. for each missing folder it writes the mark `.ssp-moved` (the time of the move) in the app data's copy, copies it (mounted with `--mount`, so docker never makes it) into `.<name>.moving` beside the folder, leaves the mark out, compares every entry's path, type and size with the original, writes the mark `.ssp-whole` (what was moved, and when) in the copy, and only then renames it into place, logging `moved … to …: N files, B bytes, every entry checked`. A folder the app data lacks, `lots/` the first time, is made empty, mode 750, with its `.ssp-whole`;
4. it makes the mount points in the app data as uid 10001, since docker would make a missing one as root, and starts the release.

A copy that fails or differs is removed, no folder is made from it, and the deploy starts the release before on the app data as it was (its automatic rollback). A copy a killed deploy left as `.<name>.moving` is begun again. Nothing is deleted from the app data.

**A folder there without `.ssp-whole`** was not made whole by a deploy: made by hand, or left by an older tool, it may be empty or partial, and the app would start on it. Nothing is moved into a folder that is there, so the deploy stops at step 1 and says so, with the way on: set it aside as `beonedge`, `mv -T <folder> <folder>.aside-<time>`, and deploy again, which moves the app data's copy into place (or makes the folder empty when there is none).

**A second deploy changes nothing.** A folder that is whole, with nothing in its old copy newer than the move, is never touched: the next deploy asks each folder in three short read-only containers, stops nothing and copies nothing (it logs only that the three folders belong to uid 10001), and older data never replaces newer.

**A rollback, and what it means for data written after it.** The old copies stay in `/srv/dev_stack/STRATEGY_SPACE/data/market` and `/registry`, marked `.ssp-moved`. A release from before the move mounts only `/app/data`, so a rollback to it starts on them as they stood at the move, and everything it writes while it runs goes there, never to the drive: the security ids of each day it registers and their market rows, and compact SPAN tables. The same holds after a deploy that fails part-way, once a folder has moved: its automatic rollback starts the release before on the app data. The drive's folders keep what the newer release wrote up to the rollback, and the old copies what the older one wrote after it. Users' results are in `users/`, which neither release moves, and see both.

So the next deploy looks in each old copy for a file newer than its `.ssp-moved` (or, in an old copy the move never marked, any file at all) and, finding one, stops at step 1 with nothing changed and names the files. It is your decision, per folder, and the deploy prints both ways with their exact commands:

- **keep them:** set the drive's folder aside as `beonedge` (`mv -T /srv/data/STRATEGY_SPACE/<name> /srv/data/STRATEGY_SPACE/<name>.aside-<time>`) and deploy again, which moves the old copy anew, its later writes with it. What the newer release wrote to the drive before the rollback stays in the set-aside folder, which you delete once satisfied (it belongs to uid 10001, so from a one-off `ssp-*` container).
- **let them go:** mark the old copy again (a one-off container that runs `touch` on `<name>/.ssp-moved` as uid 10001) and deploy again. The drive's folder stays as the newer release left it, and its `market_scan` scans from the archive the days the older release added since, with their market rows, and a compact SPAN table is made again when it is next read.

Without a rollback in between nothing is written to the old copies, and nothing stops. A reload, or a rollback to a release that mounts the folders, refuses to start while one is missing; two releases that both mount them share the drive's folders, so a rollback between them writes no old copy. Until they go they keep the size of `market/`, `registry/` and `lots/` on the SSD, and nothing reads them but a rollback to a release from before the move.

**A rollback past E9, the release that names instruments by key** (REL-5) is not an image swap: the release before refuses store v2 and every run file at `ssp_schema` 2, and cannot start on the migrated database, since it queues a `registry_check` at start and the jobs' constraint refuses that kind. The local session backs the database up before the upgrade, and a rollback restores that backup with the older images. `registry/` is left as the release before wrote it last and is still mounted, so that release reads its log again and registers the days added since; the replay store's `v1` folder is likewise left, and results made after the upgrade are lost to it ([the fresh start](#the-fresh-start-ssp-app-admin-fresh-start-rel-5)).

**A rollback past the release that adds the `stock_option` kind** (migration 0018, Q186, ENG-13). The migration only widens the kind checks of `lot_sizes`, `lot_days` and `charge_rates`; it writes no `stock_option` row, so the release before starts on that schema and reads every table as it did. The rows come only from the seed step below, run after the health gate. From then on the lot jobs keep a `stock_option` lot in `lot_sizes` for every held stock, and the admin may enter `stock_option` rows of their own. The release before knows no `stock_option` kind, so its reads of `lot_sizes`, `charge_rates` and `brokerage_plans` refuse such rows as an unknown instrument kind: its catalogue would not be rebuilt and its runs and replays would fail. The release before reads the 4 `stock_future` delivery rows but charges only their stamp duty at a stock future's expiry, not their STT. **So a rollback below this release first deletes them all, and the settings the seed step sets**, while this release still runs, before `--do rollback`:

```bash
docker exec -i ssp-postgres psql -U <POSTGRES_USER> -d strategy_space -v ON_ERROR_STOP=1 <<'SQL'
begin;
delete from lot_sizes where instrument_kind = 'stock_option';
delete from charge_rates where instrument_kind = 'stock_option';
delete from charge_rates where instrument_kind = 'stock_future' and basis = 'settlement_value';
delete from brokerage_plans where instrument_kind = 'stock_option';
delete from settings where key in ('stock_option_rows_seeded', 'nse_lots_reread');
commit;
SQL
```

`lot_days` keeps its `stock_option` rows, which the release before skips. When this release is deployed again, the seed step enters the charge rows again and the next look of the lot jobs plans the lots again from those day rows and from Dhan's next files.

**A rollback past the release that adds freeze quantities** (migration 0019, SIM-29) needs no step. The release before reads no `freeze_quantities` row, so its runs charge each fill one order as they did; it ignores a run's `brokerage_orders.json` and its job's `progress.freeze_rows`, and reads every other file and column as before. The table and its rows stay for the next deploy of this release. **A rollback past the release whose lot import fills the table** (SIM-30) needs no step either: the release before reads the imported rows as it reads rows entered by hand, and stops adding new ones; the setting `nse_freezes_read` stays, so the next deploy does not read the stored days again.

**A rollback past the release that adds tick sizes** (migration 0022, SIM-35) needs no step. The release before reads no `tick_sizes` row, never reads `sale_floors.json` (`0.1.1-dev.1281` and `1380` predate it) or a view's `fill_ticks.json`, and keeps the table and the setting `nse_ticks_read` for the next deploy.

**A rollback past the release that refuses overlapping charge rows** (migration 0020) needs no step either. The trigger stays on `charge_rates`, so the release before is refused such a row too, as a unique violation, which its admin page answers with its 409 "a row for … exists"; it picks the newest of two rows from one date by row order, as it always did, where this release charges that component as unknown.

**The old copies go once no kept release reads them** (DEP-13, DEP-14). Every release from D59 (`0.1.1-dev.1187`) on mounts the drive's folders over them, so at its retention step, after the rollback archives are pruned to `keep_releases` (3), a deploy whose kept rollback releases are all D59 or later empties `/srv/dev_stack/STRATEGY_SPACE/data/market`, `/registry` and `/lots` (Dhan's kept files under `lots/dhan`, when the move found any), in one-off `ssp-old-copy-<name>` containers from the incoming `ssp-app` image: uid 10001, the parent's group added, no network, the app data writable and the drive's parent read-only. It empties an old copy only when it carries `.ssp-moved`, its folder on the drive carries `.ssp-whole`, and nothing in it is newer than the mark, and removes the mark last, logging `removed … : N files, B bytes`. Otherwise it leaves that copy and says why (no mark, so no deploy moved it; a drive folder not marked whole; or the newer files, by name). The folder itself stays, empty: it is the mount point the running release's folder from the drive is mounted on, and a mount point removed under running containers takes their mount with it; the next deploy finds it whole, as an empty old copy is. While a kept release is older than D59, the deploy names it, says a rollback to it reads the old copies, and leaves all three. A failure here only warns, after the health gate, and the next deploy tries again. No `sudo` is used, and nothing outside `strategy_space` and `ssp-*` is touched.

**What the next deploy would remove, removing nothing:**

```bash
ssh beonedge 'cd /srv/dev_stack/STRATEGY_SPACE/strategy_space && ./strategy_space_deploy.sh --old-copies'
release_manager/stacks/strategy_space_test/ssp_test.sh old-copies            # the test stack's rehearsal
release_manager/stacks/strategy_space_test/ssp_test.sh old-copies --remove   # and its removal
```

The first asks each old copy read-only through the running release's image, against the releases the next deploy would keep (the running one and the newest archived, `keep_releases` in all), and says `would remove …: N files, B bytes`, or what keeps them. The test stack's old copies are `rehearsal/app_data`'s, which `up` moved; no release the test can start reads them, so only the marks decide.

**Rehearsed on the test stack first** (DEP-10, [test-stack](test-stack.md#the-market-data-folders-and-the-rehearsal)). `tests/release/data_home.sh` holds the move, its checks and where each release script asks for the folders, and `tests/release/old_copies.sh` the old copies' removal, its report and the release rule.

## The admin's account (`ssp-app admin`)

`ssp-app` seeds the admin at its first start from `SSP_ADMIN_USERNAME` and `SSP_ADMIN_PASSWORD`, and refuses to start without them while no admin exists. A later start with other values changes nothing, so the password may then leave the `.env` ([accounts-and-access](../completed/accounts/accounts-and-access.md) §4). Afterwards one subcommand of the same binary changes the admin's password, against `SSP_DATABASE_URL`; it revokes every session of the admin and writes an audit event:

```bash
docker exec -it ssp-app ssp-app admin reset-password      # prompts twice, with echo off
```

`reset-password` never takes the password as an argument: given one, it is a usage error. The password must be 12 to 256 characters long, and not the username. It exits 0 when done; 1 when it cannot or may not (no `SSP_DATABASE_URL`, no admin yet, an empty or mismatched entry, a password the rule refuses); and 2 on a usage error, `admin set-email` among them since D1 (ACC-1). Locally: `cargo run -q -p ssp-app -- admin reset-password`.

## The stock option rows (`ssp-app admin seed-stock-options`, ENG-13)

Migration 0018 holds no `stock_option` row (ENG-13, Q215), since the release before refuses every one. The 19 unverified `stock_option` charge rows and the 4 that charge a stock future held to expiry as a delivery (Q228, [data-model](../plans/next/data-model.md) §5) are entered by a one-off step instead, **run by the operator after the deploy has passed its health gate**, in the live deploy window and on the test stack after its own deploy:

```bash
docker exec ssp-app ssp-app admin seed-stock-options
```

In one transaction it enters the rows from `crates/ssp-app/src/admin/stock_option_rows.sql` and `stock_future_rows.sql` (the audit event counts both), sets the admin settings `stock_option_rows_seeded` and `nse_lots_reread` to `true` and writes the audit event `stock_option_rows_seeded`. Until that setting is set, the lot refresh and NSE's day lots still record Dhan's and NSE's stock option lots in `lot_days`, but write no `stock_option` row to `lot_sizes`, and the `fo_mktlots.csv` import enters each stock's lot for its futures alone; once it is set, the import enters the same lot for the stock's options too (Q217). The lot jobs see the setting at their next look, within a minute, and keep the stock option lots in `lot_sizes` from the day rows already recorded. **At that look they also read every stored NSE contract file once more** (Q227, ENG-13), since a day the release before read holds no `OPTSTK` lot: each file whose `lot_files` row was read without error and whose SHA-256 is unchanged is read again, and only the `lot_days` rows it lacks are added (a row already written is never changed, and the day's `lot_files.lots` counts the added ones). A file the reader now refuses changes nothing. The look writes one audit event `nse_lots_reread` (each day's `added`, the `refused` days with why, and the `lot_sizes` plan) and deletes `nse_lots_reread` in the same transaction, so the re-read happens once. A second run changes nothing and says the setting is already set. It exits 0 when done or already done, 1 when it cannot (no `SSP_DATABASE_URL`, a database error), and 2 on a usage error. Locally: `cargo run -q -p ssp-app -- admin seed-stock-options`. The setting is not one Admin → Settings lists or changes. A rollback below this release deletes the rows and the setting first (above).

## The fresh start (`ssp-app admin fresh-start`, REL-5)

E9's release names every instrument by its key and stores every run file at `ssp_schema` 2, so it starts the results afresh (REL-5): rule 9's one exception, this release only. The local session backs up the database before the upgrade; a rollback is that backup, not an image swap, since the release before cannot start on the migrated database (it queues a `registry_check` at start, which the jobs' constraint refuses).

- **The database part** is migration `0024_fresh_start.sql`, which runs at the new release's first start (or at the command below, whichever connects first). It deletes every run, adjustment, hold-out, analysis, sweep (walk-forwards included), share, run notification, and every `builder_run`, `sweep`, `walk_forward`, `analysis`, `market_read` and `registry_check` job, and writes one audit row `fresh_start` with the counts, only when it removed something. Replays live in memory and end with the old process.
- **Kept:** users, strategies and their versions, the admin tables, settings, audit rows, the market table, the market data, the scan records, **the trial ledger and the family trial counts** (VAL-1), so later significance figures still count every variant tried before.
- **The files** are the command's, `ssp-app admin fresh-start`, run once **after the upgrade, before the app serves**: with `ssp-app` stopped, from the new image, with the app's `SSP_DATABASE_URL` and `SSP_APP_DATA_DIR` and its data folder mounted read-write as uid 10001. The local session runs it, on the test stack first.

  It runs the migrations, then takes the app's serving lock (a Postgres advisory lock every serving `ssp-app` holds) and **refuses while an app serves this database**, since it removes folders a running app may write. Under each `users/<owner>/` it first copies each kept trial's daily series to `trials/<trial id>.parquet`, pointing its `trial_ledger` row there, and rewrites every kept series not at `ssp_schema` 2 (a series it cannot read is listed and left as it was). Then it removes each `runs/<id>` and `runs/.<id>.partial`, `sweeps/<id>`, `analyses/<id>` and `trials/<id>.parquet` that no row names, and everything in `.deleted/`; a folder a row names is kept and counted, and a name that is no id, or anything else under `users/`, is left and listed by path. Nothing outside `users/` is touched: `registry/` and the replay store's `v1` folder stay on disk, unread.
- **It prints one line of counts** (the series kept, already gone and rewritten; the run, partial, sweep, analysis and trial folders and `.deleted` entries removed; those kept because a row names them; the paths left; the series unreadable) and writes the audit row `fresh_start_files` with the same counts. A second run copies and removes nothing and says so. It exits 0 when done, 1 when it cannot or may not (no `SSP_DATABASE_URL`, no `SSP_APP_DATA_DIR`, an app serving, a database or file error), and 2 on a usage error (it takes no argument). Locally: `cargo run -q -p ssp-app -- admin fresh-start`.

## Checking the archive (`ssp-app check decode`)

`ssp-app check decode` decodes every index chain file of an archive, and every stock and index F&O matrix file under `STOCKS/` and `INDICES_FnO/` (B1), and reports each day and file as JSON on stdout: the frames kept, refused and duplicated, the schema-1 days (`axis_untrusted`), the torn tails, the counts tickvault's `scan_frames` gives, and the decode rate. The matrices are under `matrix_days`, each file with its header's rows and futures. One summary line goes to stderr. It exits 0 when no file or day was refused whole, 1 when one was (or the folder has no `INDICES/`), and 2 on a usage error. It needs no `.env`, database or network ([architecture](../plans/next/architecture.md) §2). Locally:

```bash
cargo run -q -p ssp-app -- check decode --archive tests/fixtures/archive [--underlying NIFTY] [--from 2026-09-01] [--to 2026-09-01]
```

`--underlying` takes an index's folder name under `INDICES/`, of capital letters and digits, 1 to 31 bytes; with it, only that index's chain days are decoded, and no matrix file. A name of another form, or one with no folder, is a usage error. `--from` and `--to` apply to the matrix files too.

**On `beonedge`, at any time** (PRJ-10): a check reads only the finished archive, and tickvault only saves data, so nothing waits for the close. PRJ-6's hold on the app's jobs is not touched. Build the image locally, load it with `docker save ssp-app:<tag> | ssh -o BatchMode=yes beonedge docker load`, and run it as uid 10001 with the archive read-only and no network, within the app's share of the box:

```bash
docker run --rm --pull never --name ssp-check-a1 --user 10001:10001 --network none --read-only --tmpfs /tmp \
  --cap-drop ALL --security-opt no-new-privileges:true --cpus 1.5 --memory 1280m \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro ssp-app:<tag> check decode --archive /data/archive > decode.json
docker image rm ssp-app:<tag>
```

On 2026-10-30 it read all 386 index chain files (214.8 GB raw) in 66 s ([the report](../market_data/reports/2026-10-30/a1-decode.md)), and on 2026-10-31 all 518 files of the archive, the 69 STOCKS and 57 INDICES_FnO files among them (611.4 GB raw), in 211 s ([the report](../market_data/reports/2026-10-31/b1-decode.md)). Use only `ssp-*` names, and remove the image afterwards (RULES.md rule 8).

## Scanning the archive (`ssp-app check scan`)

`ssp-app check scan --archive <dir> [--candles <dir>]` (E9 T6) runs the `market_scan` job's scan over the folders as if no scan record existed ([instrument-keys-plan](../market_data/next/instrument-keys-plan.md) §3), and writes nothing: no scan record, no file, and no database (it reads no `SSP_DATABASE_URL`). It lists the archive and scans each source-day: an index chain day of an index the exchange classifier has no row for is left out as `unclassified` and not decoded, a day whose axes fail to decode is refused with the error, a matrix row no key can hold refuses its day, and every other source-day is accepted with its frame counts. With `--candles`, it lists the FYERS candle root by folder name and reads only the header of each 1MIN EQUITY day file; no other candle file is opened. Then it builds the catalogue over what it found, with no admin rows, as the app does after a scan.

It prints one JSON line on stdout: the job's summary (`new_dates`, `indices_found`, `scanned`, `accepted`, `already`, `refused` and `left_out`, each a list of `{source, date, reason}`, and `candles`: the root, its dates, the refused files, the sources left out with their reason, days and first and last dates, the files skipped and the folders that could not be listed), the record fields summed per source (`sources`: accepted, refused, left out, frames, refused frames, duplicates, untrusted days and the lowest schema), the catalogue's counts (`underlyings`, `instruments`), and `vm_hwm_kib`, the process's peak resident memory (`VmHWM`) once the scan and the catalogue build are done. One summary line goes to stderr. It exits 0 when it could list and report, whatever it refused; 1 when the archive could not be listed or the report could not be written; 2 on a usage error (`--archive` is required). `check register` and its registry are gone: `ssp-app check register` is an unknown check. Locally:

```bash
cargo run -q -p ssp-app -- check scan --archive tests/fixtures/archive [--candles tests/fixtures/candles]
```

**On `beonedge`**, under the same conditions as `check decode` above (uid 10001, the archive and the candle root read-only, no network). It is the measure of a scan's memory:

```bash
docker run --rm --pull never --name ssp-check-scan --user 10001:10001 --network none --read-only --tmpfs /tmp \
  --cap-drop ALL --security-opt no-new-privileges:true --cpus 1.5 --memory 1280m \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro -v <candle root>:/data/candles:ro \
  ssp-app:<tag> check scan --archive /data/archive --candles /data/candles > scan.json
docker image rm ssp-app:<tag>
```

Use only `ssp-*` names, and remove the image afterwards (RULES.md rule 8). A source-day whose files leave the archive needs no step: its scan record stays as it was and nothing checks it again, so the rebuild check and the withdrawn list of D74 are gone with the registry.

**The market rows a scan writes (E27 T17).** The `market_scan` job writes the market and minute rows by date: on a date with any underlying but NIFTY it opens one NIFTY day with no columns and lends its VIX to the others, while NIFTY reads its own, and it merges each underlying's rows into its daily and minute files once per chunk of 30 dates, at the end and on a stop. Its summary's `market` holds `rows`, `minute_rows`, `refused` (each day that failed to open or to merge, with its error; the other days are written) and `merges`, the merges made, and its closing log line ends `… market rows written in M merges`. `check scan` writes no market rows.

## Checking the candle files (`ssp-app check candles`)

`ssp-app check candles --candles <root> [--underlying <name>] [--from <day>] [--to <day>]` decodes the FYERS day files of a root and reports them as one JSON line: the files and frames, the refusals by kind with each refused file, the names skipped, the bytes, the decode time and `vm_hwm_kib`. It writes nothing. It exits 1 when a file is refused and 2 on a usage error ([candles-plan](../market_data/next/candles-plan.md) §3, §4).

## Measuring the volatility rule (`ssp-app check whatif`)

`ssp-app check whatif` measures how NIFTY's option volatility answers the index (E34, [measure.md](../plans/next/board/e34-what-if/measure.md)). It reads the candle root and an admin rows file, needs no database, and writes one folder. **What it measures stays off the repository (ENG-31).** The code decides which days it may read: 2024, every day from 1 September 2026 and all of SENSEX are locked, and `measure` never opens their files.

```bash
ssp-app check whatif measure --candles <root> --admin admin-rows.json --underlying NIFTY \
  --out <folder> --commit <git hash of the build> --threads 2 [--choose]
```

- **`--out`** must not exist yet, and may not lie in the candle root or the archive. Its files are written into `.<name>.partial` beside it, which is renamed when complete; a run that was cut off leaves that folder, and the next one names it, to be removed by hand once no run is writing: `measure.json` (every dial with its range, days and group, those whose drift lies at an end of its search listed once more under `drifts_at_the_edge`, every error by form, year, group, side (falls and rises), time, distance and event, every mark with `passed` and its checks: the set, the side, the number and what is `needed`, its range, its days, and `judges`, false for a check that is only shown; what was left out and why, each reason with its dates, the checksum of the marks, the commit and the build's own version, and under `inputs` one checksum over the names and sizes of the files read, not over what they hold, with the admin rows file's own as `admin_sha256`) and `days.csv` (one row a day, side and time, and one for the judged start of a fast day). `gaps.csv` holds one row a day: how far the options' forward stood from the index at 09:20 and at the close, where the options of an auction month look to an auction the index has not made yet. `own.csv` holds what the rule leaves over, for every minute the step over the five before it: the ratio of the smile's height to the predicted one and the difference of the tilts, with the index's move; a day older than every rule is read with the first one, and its `rule_year` is then later than its date. `measure.json` sums it up under `own`, over `both` sides and for `fall` and `rise` apart: a rule that treats the two as mirror images shows no link over both, and a mean left over on each. `own_missed` counts the steps that are not there, by their cause: `start_…` and `end_…` a minute without a frame, an index or a smile, `pair_no_dial`, and `smile_outside_the_rule_s`. `nights.csv` holds one row a night, from the last minute to 09:20 of the next session, where that day is free and has the same expiry. With `--choose` also `rule.json`, version 1, the chosen form and its dials for each year of use.
- **Options that have settled carry no mark:** at the close of an expiry day every rule gives the same price, so such a day says nothing about any of them. An expiry day's close carries none in the months of the closing auction either, though its options live 15 minutes longer than the index. The marks have one checksum, `marks_sha256`, in every report and in the rule.
- **`--threads`** is 1 when absent, and never more than the machine's processors. The files are the same to the byte on any number.
- **No marks without every test year.** The plan tests each year from 2020 on. When one of them has no tested day, `marks` is null, `test_years_without_a_rule` names it, the summary's `no_marks` says so, and `--choose` writes no `rule.json` and exits 1. Every day that tests nothing is named under `no_rule_for_its_year`; 2018's and 2019's always are, since no rule is made for a year before 2020.
- It exits 0 when it finished, whatever the marks say; 1 when it could not measure, naming why (no day it could judge, a folder already complete, `--candles` that is no folder, a year's folder that cannot be listed); 2 on a usage error. Its summary on stdout holds the days, the form, each mark and `vm_hwm_kib`.

**The admin rows** are the file `check run` takes (below), here with `market_sessions`, `risk_free_rates`, `exchange_holidays`, `full_weekend_sessions` and `market_events` (the days shown apart: rows of the index or of no underlying). A day needs a `cm` row (the index's hours) and an `fo` row (the expiry's) of its exchange in force: the seeded rows start at 2024-10-01, so for earlier days add rows to the **file**, not to the table, with an earlier `effective_from`. A day without them is left out as `no_session`. **The clock counts the index days before a day, so it needs the `cm` hours from the first index day held, 2017-12-07 for NIFTY, and not only from the first option day:** with hours from October 2018 on, the first clock stands in July 2019, and most of the days that should make 2020's rule have none.

**Special sessions.** A weekday counts as a trading day unless `exchange_holidays` lists it, and a weekend day only when `full_weekend_sessions` does; days left and the clock count trading days alone. So the file must list as holidays the weekdays on which only an evening or an hour was traded (Diwali: 2018-11-07, 2021-11-04, 2022-10-24, 2025-10-21, and 2024-11-01 for the exam). A held day the table does not know is left out as `no_trading_day`. A trading day whose index is held for less than half of its session is left out as `short_session`, of the judging and of the clock: one named there is a day to look up. A day on which the index shows no new level for 15 minutes on end, the exchange's shortest halt, teaches the clock nothing either and is named under `clock` as `index_stood_still` (2020-03-13 and 2020-03-23, when the market was halted for 45 minutes; 2021-02-24): its jump at the reopening would be learnt as a busy minute of every day after it. Fifteen minutes missing from the file count the same. The day itself is still judged. **A weekday with no file that the table does not list is `day_not_held`,** and it takes its neighbours with it: the day after it (`evening_not_held`) and the days whose way to the expiry crosses it (`path_not_held`). So every weekday holiday from the first index day on (December 2017 for NIFTY) must be in the file, all of 2018's as well, which the table does not hold: the clock learns a holiday's night only from a listed holiday. Look at the dates under `day_not_held` first, the clock's and the days', and add those that were holidays. India VIX of the evening before is its last minute held, and only if that lies near the close: in the last five minutes of the index's hours of that day, or after them, on a day mostly held; otherwise the next day is left out as `no_vix`. From 2026-08-03 to 2026-12-06 the clock needs the closing auctions of 10 days before it: the first ten sessions of August 2026, and the last days of July whose expiry lies among them, are left out as `no_auction_weight`. A night needs 10 nights of its kind (ordinary, weekend, holiday) before the day in the same way; with fewer, the days whose way crosses one are `no_night_weight`.

```bash
psql "$DATABASE_URL" -tAc "select json_build_object('market_sessions', coalesce((select json_agg(t order by id) from market_sessions t), '[]'), 'risk_free_rates', coalesce((select json_agg(t order by id) from risk_free_rates t), '[]'), 'exchange_holidays', coalesce((select json_agg(t order by id) from exchange_holidays t), '[]'), 'full_weekend_sessions', coalesce((select json_agg(t order by id) from full_weekend_sessions t), '[]'), 'market_events', coalesce((select json_agg(t order by id) from market_events t), '[]'))" > admin-rows.json
```

**The spreads** come from the per-second archive, which holds a bid and an ask beside each price, on the days from 1 September 2026 to the year's end:

```bash
ssp-app check whatif spreads --archive <archive> --candles <root> --admin admin-rows.json --underlying NIFTY \
  --out <folder> --commit <git hash of the build> --threads 2
```

- It writes `spreads.json` and `spreads.csv`: one row for each cell (part, out of the money or in it, group of time left, speed, distance) with its days, its quotes, and the middle, the mean and the 90th of 100 of the spread, as a share of the mid and in rupees a unit. Each cell stands once over both kinds of option and any minute (`option` `both`, `minute` `any`), and then apart for a `call` and a `put` in a minute in which the index fell (`fall`) or did not (`rise`). The part `made` is September and October, `checked` is November and December; no day is in both.
- A minute is read at its last second held, from 09:20 to the index's close. **Distance** is |x| over the smile's height, `to_half`, `to_1`, `to_2`, `beyond_2`; **speed** is the index's move over that minute alone against the usual one, `below_1`, `1_to_2`, `above_2`.
- `days` gives, for each part, its days, those with 0 or 1 left, the fast falls and rises among them, its minutes and quotes, and under `uncounted` every minute without an index or a smile and every quote that is one-sided, crossed, empty or whose bid is its ask.

**What time alone takes** is proven on the free days with 0 or 1 day left, with a command of its own that opens nothing locked:

```bash
ssp-app check whatif time --candles <root> --admin admin-rows.json --underlying NIFTY \
  --out <folder> --commit <git hash of the build> --threads 2
```

- `time.json` holds under `parts`, for the four parts of an expiry day and for the day before it and the night between them, the options at the money and further out, and the rules M and K, two figures: `over_many_days`, the days as they went, and `back_where_it_was`, what is left when the index ends where it began after its usual ups and downs (`a_fall_adds` and `a_rise_adds` are taken out, a height moved). Each has `real_less_predicted_over_time` (the error with the forward put back, over what time took by our clock), its `range` and its `outcome`: **`trusted`** within 10% either way, **`failed`** outside it with a range that does not hold nothing, **`not_known`** otherwise, and within 10% too where the range reaches past it on both sides, or past 20% (`range_at_most`) on either. `rule_used` is the rule the page will take; the outcomes that count are that rule's.
- `parts_with_drift` is the second try on the same days: the time dial and the drift of the rule, made from the years before (`time_and_drift` lists them), so the first year and the night have none. `taken` says which one each part takes, by `back_where_it_was` alone (`by`: `clock`, `clock_and_drift`, or nothing); a part with neither is not shown, and no third try is foreseen.
- Beside each part, shown and judging nothing: `same_contract_over_time`, `forward_moved` with `on_falls` and `on_rises`, and `lean`, what reading a bent smile between two strikes adds by itself. `still_hours` are the hours in which the index hardly moved.
- `missed` counts what a part did without: `start_…` and `end_…` a minute without a frame, an index or a smile, `no_pair_at_the_money` and `nothing_further_out`; and options by the contract: `contract_outside_the_smile`, which traded at the first minute but cannot be read from its smile, and so is not judged; `contract_moved_outside_the_smile`, missing only from `same_contract_over_time`; `contract_without_a_lean`, missing only from `lean`. The same names after `with_drift_` are the second try's and after `still_hour_` the still hours'; a part whose first or last minute could not be read is counted once, for both tries. A night that is not there is named by its cause: `next_day_not_judged`, `no_smile_at_the_close`, `no_frame_at_09_20`, or `morning_…` when the next morning has no index or smile. `time.csv` has one row a day, part and place, with the same figures in points.

**How fast the smile bends as the time left runs out** is read from NIFTY's free days with 0 or 1 day left, once for each year from the years before:

```bash
ssp-app check whatif bend --candles <root> --admin admin-rows.json --underlying NIFTY \
  --out <folder> --commit <git hash of the build> --threads 4
```

- `bend.json` holds under `asked` the `answer`: `judged` (large enough to be tried in the rule), `dropped`, or `not_known`, where only the noise of single strikes may have pulled it down; and each year's number with its range and its parts. `bend.csv` has one row a day.
- `by_the_mean` holds for each year, from all days before it, what the rule uses: `usual`, the usual smile at twelve places, with how much it gains as the time left shrinks (`gain`, its `ranges`, the `days` behind it) and where it stands with one usual day left (`level`, for 0 and for 1 day left). `number` is the one with which the bends of those days grow on average as they really did; it is told and drives nothing.
- `time` takes it with `--bends <folder>/bend.json` and says under `with_the_bend` whether time's part is right on average with the usual smile: `passed`, `failed`, or `not_read` where there was no day to judge.
- `measure` takes it with `--bends <folder>/bend.json --rule <today's rule.json>`: the same rule with the usual smile in it, its form kept and its other numbers made anew. `beside_the_rule_named` says whether single predictions got worse than with the rule named (`passed`, `failed`, `not_read`), and by how much less or more each kind of option is missed. A `bend.json` without a usual smile is refused.
- The usual smile enters the rule only where both say `passed`.
- `bend`, `measure` and `time` take `--finer`: the bend's number and the drift in steps of 0.01 instead of 0.05 and 0.1. The report then names the step.

**NIFTY's rule is tested on BANKNIFTY and FINNIFTY** (ENG-47) by a command that makes nothing: it lays today's rule and the one with the usual smile on the days of the other index, each day with NIFTY's numbers of the years before and the index's own clock. First the days alone, then the test:

```bash
ssp-app check whatif laid --underlying FINNIFTY --rule <today's folder>/rule.json --new-rule <bent folder>/rule.json \
  --candles <root> --admin admin-rows.json --out <folder> --commit <git hash of the build> --threads 4 --count
```

- **With `--count`** it reads the names and headers of the option files and no price, and writes `count.json`: the days that will judge and those that will only be shown, by kind, week and year, and every day left out with its reason. Without it the same command writes `laid.json`, `laid.csv`, `time.csv` and `days.csv`.
- **Only the dates in `judged_between` judge,** and no flag moves them. BANKNIFTY says `stopped` or `not_stopped`, FINNIFTY `passed` or `failed`; `not_read` where a condition had no day. `conditions` names the three (`time_alone`, `single_predictions`, `no_mark_lost`), and `marks_lost` the marks that only the new rule misses. All other days stand under `shown`, without a word of judgement.
- It needs the index minutes of the index from the first day held, India VIX, the option files of the index, and NIFTY's option files of the same days, whose headers alone say which day NIFTY expires on.
- Rules that were not both made on NIFTY, in the same form and from the same files, are refused, and so are the two the wrong way round.

**An exam opens locked days, once for each question.** Asked without `--open`, it opens nothing: it lists how many of the question's days are ready and why the others are not, from the names of the files and the admin rows alone, and checks everything that could refuse it.

```bash
ssp-app check whatif exam --question rule_2024 --rule <chosen folder>/rule.json --candles <root> \
  --admin admin-rows.json --out <folder> --commit <git hash of the build> --threads 2 \
  --openings /app/data/whatif/openings.json [--open]
```

- **The record of openings is one file, for every question and every rule:** `/srv/dev_stack/STRATEGY_SPACE/data/whatif/openings.json` on `beonedge`, `/app/data/whatif/openings.json` in the container, beside the place of the installed rule. No other may be used: a copy of it, or a new one, would open the days again. `--open` needs `--openings`, and refuses when the file is not there. It is made once, by hand, before the first exam:

  ```bash
  docker run --rm --pull never --network none --user 10001:10001 -v /srv/dev_stack/STRATEGY_SPACE/data:/app/data \
    --entrypoint /bin/sh ssp-app:<tag> -c 'cd /app/data && mkdir -p whatif && { [ -e whatif/openings.json ] || echo "[]" > whatif/openings.json; }'
  ```

- The questions are `rule_2024`, `rule_sensex` and `rule_quotes`. The last one judges the days from 1 September 2026 against the mid of bid and ask where the spread is at most 10% of it; it takes the per-second archive as `--archive <archive>` as well, reads those days from there, and gives counts and errors but no mark (`marks` is null, and `missed` counts the quotes that were wide, one-sided, crossed, empty or whose bid was the ask). `about_the_close` says what to hold against the errors at the close in the months of the closing auction, and `about_the_auction` how rough the auction's weight in the clock is there.
- **With `--open`** it first checks everything that can refuse it, and opens every file it will read without reading it; then it writes the opening into the record (the time, the commit and the build's version, the checksums of the rule, the marks, the files' names and sizes and the admin rows), and only then reads a locked file.
- **The same question again** is allowed only when all of that is as it was recorded, and gives the same answer; each attempt is added to the record. With anything changed it is refused for good, and the message names what changed.
- It is refused, with nothing opened, when `rule.json` is missing, changed by hand, chosen by other marks, or **failed a mark on the free days**; when no day is ready; while a day is not ready for `no_session` or `no_rate`, which one row in the admin rows file mends (`refused` says which day); when a file cannot be opened; or when `--out` stands already. Look at the dates under `day_not_held` before opening: a holiday the table lacks shows itself there.
- **Damage inside a file shows only when it is read,** after the opening, and a mended file is another file: the question would then be shut for good. So let `ssp-app check candles --candles <root> --underlying NIFTY --from 2024-01-01 --to 2024-12-31` (or `check decode` for the archive) read them first; it counts frames and refusals and shows no price.
- **When it judged no day** it exits 1 with `judged` 0 and the reasons, writes no folder and gives no mark; the record stands, and the same question may be asked again.
- **After a crash:** a `.openings.json.partial` left beside the record means that the exam was cut off before it opened anything. The record itself is whole, because it is replaced in one step. Make sure that no exam is running, remove that file by hand, and ask again. A crash later, while days were read, leaves the opening in the record and `.<name>.partial` beside `--out`: remove that folder and ask the same question again, with the same files, rows, rule and build.
- It writes `exam.json`, `days.csv` and `gaps.csv`, judged by the marks the rule was chosen with. `admin_rows_are_the_rule_s` says whether the admin rows file is the one the rule was made with: another repo rate or another hour gives other errors.

## Running a strategy headless (`ssp-app check run`)

`ssp-app check run` runs a builder document through `backtest::run_with`, the function the `builder_run` job calls, over an archive with no database (A7). It takes a strategy of an index alone: it reads no table of splits, so it refuses a stock by name. It scans the document's underlying's source-days in process, as `check scan` does, and builds the catalogue from what it found, writing no scan record (E9 T6b); it takes no `--registry`. `--admin <file>` names an admin rows file: a JSON object of admin tables by their names in [data-model](../plans/next/data-model.md) §2, each row an object of that table's columns by name, so a dump of the tables reads as it stands; audit columns are read and left, a table left out has no rows, and a file that cannot be read or holds no object of tables is a usage error. `check run` reads its `market_sessions`, `risk_free_rates`, `lot_sizes`, `charge_rates`, `exchange_holidays` and `full_weekend_sessions`. It runs the document's own underlying from `--from` to `--to`, per second, with the fill model `next_touch` at its own fill delay of one second (SIM-12), no capital, no brokerage plan and no schema-1 day (row 28), and writes the run's files under `<out>/run/`, which must not exist yet. `--candles <root>` runs it on the FYERS candles instead, an `ohlc` run at `1m`, and then `--path` and `--slippage-paise` are required and `--iv` and `--delta` (`black76` when absent) optional; `--hybrid` beside it runs each day per second where the archive holds it and on candles elsewhere, or with `--minutes-first` the other way round. `--adjustment <file>` names one adjustment's settings as `run_adjustments.settings` stores them, for example `{"slippage_pct_ppb": 15000000, "slippage_scope": "every_fill", "vix": {"op": "above", "value_x100": 1500, "at": "entry"}}`, applied to the finished run as `POST /runs/{id}/adjustments` applies it. `--data <dir>` names a data folder whose `market/daily/<UNDERLYING>.parquet` gives the run its market rows and `market/minutes/<UNDERLYING>.parquet` its minutes: without it `iv_rank` and `spike()` are unknown and any `filters.regimes` keeps no entered day. `--cache <dir>` names a replay store, read before the archive: a day it holds says `data_source` `store`, and a day it lacks reads the archive. The JSON on stdout gives the underlying, the range, `days_total`, `days_traded`, the days `left_out` with why, `base.metrics`, the adjustment's `settings` and `metrics`, the `rows` used, the `largest_day` (the date and heap bytes of the largest day the run's clock held, its chain and matrices together, read from the run itself with no second decode, D71) beside `day_budget_bytes`, the engine's budget for one day, `days_opened_cold` (the days the run's clock opened without their prefetch, 0 when every day after the first was read ahead, E9 T10), `archive_days` (null without `--cache`, else the per-second days the run read from the archive because the store did not hold them, E27 T3; the `builder_run` job logs the same count, as `n of N per-second days read from the archive`, when it is above 0, and a sweep logs it once), `scanned` (`{"chain_days","matrix_days"}`, the source-days the run's own scan read: an index strategy with no matrix leg reads no matrix day, and only the range's chain headers are read for the catalogue, with the first day's of an underlying that has none in the range, E27 T4), each phase's time (`run_ms`, `adjust_ms`, `wall_ms`) and `peak_rss_kib` (`VmHWM`). A run the engine refuses is reported under `refused`, with its code (`not_backtestable` with the catalogue's reasons, `invalid` with the document's issues, `over_budget`, …). One summary line goes to stderr. It exits 0 when the run finished; 1 when the engine refused it or a file could not be written; 2 on a usage error, a missing folder, an `<out>/run/` that exists, and a strategy, rows or settings file that cannot be read or is not one. One way to make the admin rows file from a database's rows:

```bash
psql "$DATABASE_URL" -tAc "select json_build_object('market_sessions', coalesce((select json_agg(t order by id) from market_sessions t), '[]'), 'risk_free_rates', coalesce((select json_agg(t order by id) from risk_free_rates t), '[]'), 'lot_sizes', coalesce((select json_agg(t order by id) from lot_sizes t), '[]'), 'charge_rates', coalesce((select json_agg(t order by id) from charge_rates t), '[]'))" > admin-rows.json
```

Locally, over the examples fixture:

With `--attribution` it also reads the run's base view at 60, 300 and 900 seconds in one walk of the days, and reports under `attribution` each step's residual by DTE, the days opened and the time they took ([analytics-plan](../engine/next/analytics-plan.md) §7). It reads the `risk_free_rates` of the `--admin` file: with none in force, each day says so.

```bash
cargo run -q -p ssp-app -- check run --archive tests/fixtures/examples --admin admin-rows.json \
  --strategy example-a.json --from 2026-10-19 --to 2026-10-28 --out "$(mktemp -d)" --adjustment settings.json
```

**On `beonedge`** (Stage A's gate evidence, build-order A7), under the same conditions as above, with the three input files on its stdin and everything written on its tmpfs:

```bash
tar -c example-a.json admin-rows.json settings.json | docker run -i --rm --pull never --name ssp-check-a7 --user 10001:10001 \
  --network none --read-only --tmpfs /tmp:rw,size=256m --cap-drop ALL \
  --security-opt no-new-privileges:true --cpus 1.5 --memory 1280m -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro \
  --entrypoint /bin/sh ssp-app:<tag> -c 'tar -x -C /tmp && exec ssp-app check run --archive /data/archive \
  --admin /tmp/admin-rows.json --strategy /tmp/example-a.json --from <first> --to <last> --out /tmp --adjustment /tmp/settings.json' > run.json
docker image rm ssp-app:<tag>
```

## Measuring the store (`ssp-app check store`)

`ssp-app check store` transcodes and publishes every source of each archived day of `--underlying` from `--from` to `--to` into a cache of its own, one encoding per run, then reads the first day back the ways [replay-store-plan](../market_data/completed/replay-store/replay-store-plan.md) §4's targets name (B2). It scans the days' source-days in process, as `check scan` does, and writes no scan record; it takes no `--registry`. It publishes into the cache's `v2` folder, store v2's ([instrument-keys-plan](../market_data/next/instrument-keys-plan.md) §2). Every flag is required, so no encoding passes as a default: `--capacity` 1024 or 3600, `--codec` `lz4` or `zstd1`, `--orientation` `security` or `second`, and `--limit-mib`, the transcode's byte limit, from 1 to 96. `--cache` is a folder that exists, outside the archive; each run takes a fresh one, since a day already stored is refused, and what it fills stays yours to remove. The `transcode` job's own choice is `ENCODING` and `LIMIT_BYTES` in `crates/ssp-app/src/jobs/transcode.rs`.

The JSON on stdout gives the encoding and `limit_bytes`; each day's `generation`, `publish_seconds` and, per source, `seconds`, `frames`, `slots` (the day's key table's length), `files`, `bytes` and `peak_rss_kib` (`VmHWM`); and `reads`, over the first day's chain: `seek_mean_ms`, `seek_max_ms`, `one_security_day_ms`, `stored_open_ms`, `stored_walk_ms`, `archive_open_ms`, `crossing_ms`, `crossing_replayed_ms` and `peak_rss_kib`. The two crossings need a second day in the range, and are null without one. `crossing_ms` joins the next day's prefetch straight after a no-op walk, so it is that day's whole open; `crossing_replayed_ms` holds the first day for 2 s first, as a replay at a person's pace does, and is the one §4's target reads. No page cache is dropped, so reads are warm unless it runs after a restart. It exits 0 when the run finished, 1 when a transcode, a publication or a read was refused, and 2 on a usage error. It needs no `.env`, database or network. Locally:

```bash
cargo run -q -p ssp-app -- check store --archive <archive> --cache <empty dir> --underlying NIFTY \
  --from <day> --to <next day> --capacity 1024 --codec zstd1 --orientation security --limit-mib 64
```

**On `beonedge`**, under the same conditions as `check decode` above (uid 10001, the archive read-only, no network), on one capped core, with a fresh cache in a folder of its own on the store's disk:

```bash
docker run --rm --pull never --name ssp-check-b2 --user 10001:10001 --network none --read-only --tmpfs /tmp \
  --cap-drop ALL --security-opt no-new-privileges:true --cpus 1 --memory 1280m \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro -v /srv/backup/market_data_cache:/data/store \
  --entrypoint /bin/sh ssp-app:<tag> -c 'mkdir -p /data/store/check-b2/cache-<encoding> && exec ssp-app check store \
  --archive /data/archive --cache /data/store/check-b2/cache-<encoding> --underlying NIFTY \
  --from <day> --to <next day> --capacity 1024 --codec zstd1 --orientation security --limit-mib 64' > store.json
```

A last container with the same mounts removes `/data/store/check-b2`, and the image goes afterwards. [B2's report](../market_data/reports/2026-11-04/b2-store.md) has the run of 2026-11-04, its encodings and its targets. Use only `ssp-*` names (RULES.md rule 8).

## Measuring the signature plot (`ssp-app check signature`)

`ssp-app check signature` measures how much microstructure noise 1-second sampling of an index's spot carries ([analytics-plan](../engine/next/analytics-plan.md) §6). It walks every archived index chain day one at a time, opening each with no column but its frames' seconds and spots, and reports the realised variance at 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900 and 1,800 seconds, averaged over the days. It writes nothing. `--admin` is `check run`'s rows file: only `market_sessions` is read, for the day's window. `--underlying`, `--from` and `--to` narrow it as they do `check decode`.

The JSON on stdout gives `form`, the estimator in words; `underlyings`, each with `days_used`, `left_out` (each day's `date`, `reason` and `detail`: `axis_untrusted`, `refused`, `no_session` or `no_returns`) and `points` (`interval_seconds`, `days`, `returns`, `realised_variance`); `elapsed_ms` and `peak_rss_kib`. Every point of an index averages the same days; `returns` counts the whole returns of that interval, and a point with none is still read from the runs' stub returns. An index with no usable day reads `realised_variance: null`, with `days: 0`. The exit is `0`, `1` when no day was used or the archive could not be listed, or `2` for a usage error.

```bash
cargo run -q -p ssp-app -- check signature --archive tests/fixtures/archive --admin admin-rows.json --underlying NIFTY
```

**On `beonedge`**, as `check decode` above (uid 10001, the archive read-only, no network), at any time, since a check may read the finished archive (PRJ-10), the admin rows given on stdin:

```bash
docker run --rm --pull never --name ssp-check-signature --user 10001:10001 --network none --read-only --tmpfs /tmp \
  --cap-drop ALL --security-opt no-new-privileges:true --cpus 1 --memory 512m -i \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro --entrypoint /bin/sh ssp-app:<tag> \
  -c 'cat > /tmp/admin-rows.json && exec ssp-app check signature --archive /data/archive --admin /tmp/admin-rows.json' \
  < admin-rows.json > signature.json
```

The image goes afterwards. [The report](../market_data/reports/2026-11-05/signature.md) has the run of 2026-11-05: the whole archive in 148 s at 30 MiB. Use only `ssp-*` names (RULES.md rule 8).

## Checking RBI's repo-rate figures (`ssp-app check rates`)

`ssp-app check rates --rates <dir> --admin <file>` reads `tools/repo-rate`'s folder (`changes.json` and `observations.jsonl`, whole, or refuses it naming the file, line or entry and field) and plans it against the `risk_free_rates` rows of an admin-rows file (the format of `check run --admin`), as the import would ([rate-import-plan](../engine/completed/rate-import/rate-import-plan.md) §3). It writes nothing. The JSON gives the files' `sha256`, the counts, the newest observation and the `plan`: `enter`, `agree`, `disagreements` (`same_date`, `not_entered`, `observed`) and `undated`. The exit is `0` when the table agrees, `1` when the folder or the table is refused, `3` when anything would be entered, disagrees or is undated and unresolved, and `2` for a usage error.

```bash
docker run --rm --pull never --name ssp-check-D76 --user 10001:10001 --network none --read-only --tmpfs /tmp \
  -v /srv/data/STRATEGY_SPACE/rates/repo:/data/rates:ro --entrypoint /bin/sh ssp-app:<tag> \
  -c 'cat > /tmp/admin-rows.json && exec ssp-app check rates --rates /data/rates --admin /tmp/admin-rows.json' \
  < admin-rows.json > rates.json
```

## Checking the SPAN files (`ssp-app check span`)

`ssp-app check span` reads the SPAN and ELM files the operator's script stores (`tools/span-fetch/`, ANA-14, ANA-20), whole, and reports them ([the plan](../engine/next/span-margin-plan.md) §6). It writes nothing, not even the compact tables. `--span` is the folder that holds `nse/`; `--from` and `--to` narrow the days, and `--kind` (`i1` to `i5`, or `s`) the files. Each `--leg` adds a contract and its signed units to a book, `<UNDERLYING>:<YYYY-MM-DD>:<strike>:<CE|PE>:<units>` or `<UNDERLYING>:<YYYY-MM-DD>:FUT:<units>`, and the book is margined on every file read, valued as of that file's day; a contract a file does not hold is named, and no other stands in for it.

The JSON on stdout gives `totals`; `days`, each with `partial`, `missing`, its `files` (`created` and `zipped`, the two times as they are stamped, `in_force_from`, the second the file counts from, `bytes`, `sha256` checked against the manifest, `underlyings`, `contracts`, `read_ms` and any refusal) and its `elm` files; and `books`, one a file and underlying: `legs` with each price, composite delta and ELM percentage, `tiers`, each a table of the 16 scenarios in plain lines (what moves, each leg's loss, the book's), and `scan`, `calendar`, `net_option_value`, `span`, `elm` and `span_and_elm` in rupees. The exit is `0`, `1` when a file, a day or a book was refused or the folder holds no day, or `2` for a usage error.

**On `beonedge`**, as `check decode` above (uid 10001, the folder read-only, no network), at any time (PRJ-10):

```bash
docker run --rm --pull never --name ssp-check-span --user 10001:10001 --network none --read-only --tmpfs /tmp \
  --cap-drop ALL --security-opt no-new-privileges:true --cpus 1 --memory 512m \
  -v /srv/data/STRATEGY_SPACE/span:/data/span:ro ssp-app:<tag> check span --span /data/span \
  --from 2026-11-05 --to 2026-11-05 --leg NIFTY:2026-11-09:23950:CE:-65 --leg NIFTY:2026-11-09:23950:PE:-65 \
  --leg NIFTY:2026-11-09:25050:CE:65 --leg NIFTY:2026-11-09:22550:PE:65 > span.json
jq -r '.books[] | .file, .tiers[].scenarios[], "SPAN \(.span)  ELM \(.elm)  both \(.span_and_elm)"' span.json
```

## Checking the market data API (`ssp-feed check`)

`ssp-feed check` answers a file of request paths through the service's own router, with no database and no listener: [feed-api](feed-api.md) has its flags and its JSON. The admin rows are `check run`'s file, `--cache` is left out to read every day from the archive, and `--candles` names the candle root for the requests that read the FYERS files.

**On `beonedge`**, under the same conditions as above, at the feed's own caps, with the store read-only and the requests on stdin:

```bash
docker run -i --rm --pull never --name ssp-check-b10 --user 10001:10001 --network none --read-only --tmpfs /tmp \
  --cap-drop ALL --security-opt no-new-privileges:true --cpus 0.5 --memory 256m \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro -v /srv/backup/market_data_cache:/data/store:ro \
  -v /srv/data/DATA_DOWNLOADER/OHLC:/data/candles:ro \
  --entrypoint /bin/sh ssp-feed:<tag> -c 'cat > /tmp/requests.txt && exec ssp-feed check --archive /data/archive \
  --admin /data/store/check-b2/admin-rows.json --requests /tmp/requests.txt \
  --cache /data/store/check-b2/cache-<encoding> --candles /data/candles' < requests.txt > feed.json
docker image rm ssp-feed:<tag>
```

[B10's report](../market_data/reports/2026-11-04/b10-feed.md) has the run of 2026-11-04, from the archive and from the store.

**The feed's image sets `MALLOC_ARENA_MAX=1` and `MALLOC_MMAP_THRESHOLD_=131072`** (`docker/feed.Dockerfile`), because freed memory otherwise stays in each thread's arena. They exist only in the image: an `ssp-feed` started any other way does not have them, and its 256 MiB is measured with them.

## The daily lot refresh (SIM-8)

`ssp-app` keeps each day's lots (SIM-8, D59) from two files and keeps `lot_sizes` current from them. **Dhan's lot stands** (D64): on a day Dhan's file was downloaded, for every contract it lists; NSE's file is matched against it, and stands on a day with no Dhan file or for a contract Dhan does not list. The first start of a release re-derives `lot_sizes` from the stored days (the audit's `lot_days_planned` counts what it added or corrected), and **Lots by day** says which source stands each day. **NSE's contract file** needs nothing new: each stored day's `NSE_FO_contract_DDMMYYYY.csv.gz` under `SSP_SPAN_DIR` (`/data/span`) is read once, and again only if the file changes, the first start after this release filling every stored day back to 2026-09-01 (each file hashed once at every start) and each new day read within a minute of the 21:00 SPAN fetch storing it; a day still being copied (`.partial`) is waited for, never refused; unset, no NSE day is read. **Dhan's master needs HTTPS out to `images.dhan.co`,** and `SSP_LOT_MASTER_URL` in the `.env` (`.env.example` holds the value): unset, no download is queued. The file needs no credential and no broker account (SAF-1). `ssp-app` sits on compose's `default` network for this and for Cloudflare's keys; `ssp-worker` and `ssp-postgres` have no way out.

The download is queued from 09:00 IST on each market day (a weekday that is not both exchanges' holiday), held like every job while either exchange's session is open only when the admin's market-hours hold is on. It downloads the file (37,357,567 bytes on 2026-12-02) to `/app/data/tmp/lot-master.csv`, removed whatever happened, and **keeps it whole, zstd-compressed, at `/app/data/lots/dhan/<date>.csv.zst`** (on `beonedge` `/srv/data/STRATEGY_SPACE/lots/dhan/`, its own mount, [above](#the-market-data-folders-dep-12)), written as `.partial` inside that folder and renamed there, since a rename from `tmp/` would cross devices, never deleted (2026-12-02's file is 3,760,950 bytes at level 9: `zstd -9 -c api-scrip-master-detailed.csv | wc -c` on `falcon`). A file that cannot be kept is said in the job's summary (`kept_error`) and the audit log (`lot_file_unkept`), and the day's lots are recorded all the same. A failure changes nothing: it is tried again every 15 minutes until one succeeds that day, after the close too (a cancelled one is not), and the admin sees a `lot_refresh_failed` reminder, `GET /api/v1/admin/market` names the error, and `POST /api/v1/admin/market/lot-refresh` (**Queue a lot refresh** on `/admin/market`, **Download Dhan's file now** on `/admin/lot-days`) asks for one at once. A failed job's reason is also in the audit log as `lot_refresh_failed`; an NSE file read is `nse_lots_read`, a refused one `nse_lots_refused`, and a lot the two files give differently `lot_sources_disagree`. **Each NSE file read also fills `freeze_quantities`** (SIM-30): an underlying and kind whose contracts share one `MaxTradQty` get `MaxTradQty − 1` from that day where it differs from the row in force (NSE freezes an order above the freeze quantity, circular 53/2021, and the file's `MaxTradQty` is one above circular 168/2026's figures), entered verified with `source` `nse <file> <date>`; `nse_lots_read` counts them under `freezes` (`added`, `unknown` for contracts that disagree or give none, `hand_rows_stand` for a row entered by hand on that date, which the import never changes). The first start of this release reads every stored day once for its freeze quantities (`nse_freezes_read`, then the setting `nse_freezes_read` stops it reading them again).

**The first real refresh is the check of the file's shape.** It has been run only against a fixture written from the columns the operator gave. If a real row differs, the job says which line and changes nothing.

`POST /api/v1/admin/lot-sizes/import` stays: the master lists live contracts only, and the import is the way in when it is down.

## The replay store's budget (CACHE-3)

`SSP_CACHE_DIR` is set by compose. `SSP_CACHE_BUDGET_GIB` seeds `cache_budget_gib` at first start, and `PUT /api/v1/admin/storage/budget` changes it after, evicting at once when lowered. With no budget nothing is transcoded and every day replays from the archive. A `market_scan` that accepts new dates queues a `transcode` for them; older days are the admin's request, `POST /api/v1/admin/store/transcode`. `GET /api/v1/admin/storage` shows what is stored, each disk's free space and the app's memory ("Memory figures" below). The store's folder is `v2` under `SSP_CACHE_DIR` since E9 (store v2, `keys.bin` per day); the `v1` folder of the release before is left on disk, unread; the budget counts `v2` alone.

## Memory: the allocator, its arenas and the figures (E9 T10)

**`MALLOC_ARENA_MAX` on `ssp-app`.**
- The live compose sets 1 on `ssp-app`, and the feed's image and compose set 1 on `ssp-feed`, because glibc otherwise keeps memory a thread freed in that thread's own arena (D4).
- The test stack sets 8 (E24), so that each of a sweep's trial threads (`sweep_threads_candles`, `sweep_threads_seconds`) allocates without waiting. On one arena, 6 candle threads ran only 1.3 times as fast as one.
- It changes no result. The mimalloc image that ships ignores it, as a jemalloc image does; it is kept for an app built with glibc's allocator by hand.

**The app's allocator is mimalloc** (E24 T6, the operator's choice of 2026-12-19 after the bake-off below).
- `docker/app.Dockerfile`'s build argument `SSP_APP_FEATURES` defaults to `mimalloc`, so every export, and CI's image, builds `ssp-app` with the Cargo feature `mimalloc`. `tests/release/app_allocator.sh` checks it.
- `cargo build`, `cargo test` and the journeys keep the system allocator.
- The feature `jemalloc` builds it with jemalloc instead, and `SSP_APP_FEATURES=""` with glibc's; the two features cannot be built together.

**The bake-off** (2026-12-19, the test stack on `beonedge`, 1.4.0's code, `.temp/studies/alloc-bench/`): the same sweep under each allocator, on a copy of the delta-sell strategy.
- The candle sweep was 18 trials over 2019 to 2025 on 6 threads; the per-second sweep was 9 trials over 1 September to 12 December on 5 threads.
- mimalloc and glibc on 8 arenas ran twice; the figures are their means.

| Allocator | Candle sweep | Per-second sweep | Peak anonymous memory (candle / per-second) | Kernel CPU, candle |
| --- | --- | --- | --- | --- |
| glibc, `MALLOC_ARENA_MAX=1` | 446.5 s | 262.8 s | 629 / 669 MiB | 569 s |
| glibc, `MALLOC_ARENA_MAX=8` | 205.9 s | 53.6 s | 828 / 888 MiB | 20 s |
| jemalloc | 236.4 s | 45.8 s | 534 / 434 MiB | 173 s |
| mimalloc | 202.9 s | 41.8 s | 690 / 540 MiB | 24 s |

On one arena every thread waits on glibc's arena lock. jemalloc gives memory back to the kernel so often that a fifth of its candle sweep's CPU was the kernel's. mimalloc was the fastest on both sweeps and used less memory than glibc on 8 arenas.

An image with another allocator is built by hand, to measure:

```bash
docker build --build-arg SSP_APP_FEATURES=jemalloc -f docker/app.Dockerfile -t ssp-app:<tag>-jemalloc .
```

CI runs clippy over `ssp-app` with each feature too (`cargo clippy -p ssp-app --features jemalloc --all-targets --locked -- -D warnings`, and the same with `mimalloc`), so both keep building.

**The figures on Admin → Storage.** `GET /api/v1/admin/storage` carries `memory`, and the Storage page's Memory panel shows it: `current_bytes` and `peak_bytes`, read from the container's cgroup v2 files `memory.current` and `memory.peak`; `allocator`, `system`, `jemalloc` or `mimalloc`; and, for a jemalloc build only, `allocated_bytes` and `resident_bytes` from jemalloc's own statistics. A figure that cannot be read is null beside its reason, never 0: `current_unknown` and `peak_unknown` are `cgroup_v1` (the host has cgroup v1), `no_cgroup`, `no_container_cgroup` (no `memory.current`, outside a container), `no_memory_peak` (a kernel before `memory.peak`) or `unreadable`, and `allocator_unknown` is `jemalloc_unread`. The system allocator has no figures of its own, so those two stay null.

**Measuring a scan or a run.** `ssp-app check scan` reports `vm_hwm_kib`, the process's peak resident memory once the scan and the catalogue build are done; `check run` reports `peak_rss_kib`, `largest_day` and `days_opened_cold`. No process holds a table of every contract any more, so a scan's peak does not grow with the contracts the archive holds (`tests/integration/app/scan_memory.rs`).

## Continuous integration and `tools/ci/local.sh`

**What CI runs.** `.github/workflows/ci.yml` runs on a push to `main` and on a pull request, never on a push to another branch. A newer push to the same pull request cancels the run before it; runs on `main` are never cancelled, so each push to `main` keeps its own result. Every job has a time limit. A first job, What changed, lists the paths the push or pull request changed, and `tools/ci/changes.sh` picks the jobs they need: a job is skipped only when every changed path is one it cannot read, so a docs-only change runs only the release scripts (one under `docs/manual/`, which the Docs page builds in, also runs the dashboard, its journeys and, on `main`, the app's image), a Rust test runs only the Rust job, and a path the script does not know runs every test job. A change to the workflow or to `tools/ci/` runs everything, and so does a push with no earlier commit to compare with. A skipped job reads as skipped, not pending. The release and CI scripts job always runs; it also runs ShellCheck over `tools/ci/` and the script's tests in `tests/ci/`.

- **Rust:** fmt, clippy, then `cargo llvm-cov` runs the tests once, instrumented, with the 80% line gate; there is no separate `cargo test`, and the workspace has no doc-tests to lose. Then `cargo audit`.
- **Images:** on `main` an image is built when a path its Dockerfile copies changed (the app: `crates/`, `migrations/`, `ui/`, `docs/manual/`; the feed: `crates/`; the worker: `python/`); on a pull request only when its Dockerfile or `.dockerignore` changed, so a broken Dockerfile is caught before it lands and a code change that breaks only an image is caught on `main`. There is no layer cache: the cargo build uses cache mounts, which GitHub's cache does not keep.
- **End to end:** the Playwright browser is cached by Playwright's version in `ui/package-lock.json`.
- **Steps that need sudo** (freeing the disk before coverage, Chromium's system libraries) run only on GitHub's own runners, never on a self-hosted one.

**The same checks on your machine.** `tools/ci/local.sh` runs CI's jobs: rust, python, dashboard and release by default; `--e2e` adds the Playwright journeys, `--images` the three images, and `--only rust,python` picks jobs. Rust, python, dashboard and release run side by side, each writing its own log, and the run's `summary.txt` gives each job's result and time; e2e and images follow when they pass. `--serial` runs every job in order in the terminal instead. The journeys run as shards, 6 by default (`--shards <n>`, 1 to 16): each shard is a Playwright run with its own app, worker, database and ports (`SSP_E2E_PORT` 31450, 31460, ...). The runner takes fewer when the free memory would leave under 1,400 MiB a shard after keeping 2,048 MiB, measured on `falcon` on 2026-12-17 (4 shards took about 5.4 GB), and says so. A run's logs go to `.temp/ci-and-deploy/localci/<date>-<time>-<commit>/` (`--logs <dir>` to choose). `--plain` runs the Rust tests with `cargo test`, without coverage; `--no-audit` skips the two audits, which need the network; `--jobs <n>` limits cargo's build jobs, the image builds' included. The tests get their own Postgres (`postgres:17-alpine`, the credentials CI uses, with `max_connections` 300 for the side-by-side jobs and the shards) in a container named `ssp-ci-postgres-<pid>` on a free port from 54330, and the images are built and started as `ssp-ci-<image>:local-<pid>` and `ssp-ci-<image>-<pid>`. Each of them is removed when the script ends, however it ends, and it touches no other container (rule 8). It refuses to run as root or under sudo unless given `--allow-root`. ShellCheck is run when installed and otherwise named as skipped. `tools/ci/local.sh --help` lists the options.

**A self-hosted runner**, if one is ever used, needs:

- a dedicated user that is not root and has no sudo, so no step can change the system;
- a separate machine, or strict CPU and memory limits on the runner's service that keep it away from the live stack and tickvault on `beonedge` (an instrumented Rust build roughly doubles the target folder, and one runner runs the jobs one after another, well over an hour for all of them);
- no runs during market hours (09:15 to 15:30 IST on trading days), for example by keeping the runner's service stopped then;
- a scheduled cleanup of its build folders (`_work`, the cargo target folders, `ssp-ci-*` images and Docker's build cache), since nothing removes them by itself.

## Hardening (when the app exists)

- **Security → Bots:** Bot Fight Mode on. Access already keeps everything else out.
- **SSL/TLS:** Full. The tunnel carries TLS to Cloudflare, so there is no origin certificate.

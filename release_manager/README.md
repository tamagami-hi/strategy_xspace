# release_manager

The deployment pipeline for the `strategy_space` stack on the home VPS (`beonedge`). It is ported from `env_home`'s pipeline (the broker login service, itself adapted from `blackbox_trage`'s), with the `cbl` prefix renamed `ssp`, the login sidecar taken out, and the market data mounts added. It ships three images (`ssp-app`, `ssp-worker`, `ssp-feed`) and runs them with `ssp-postgres`.

**Run one script:**

```bash
./release_manager/status.sh
```

`status.sh` shows a dashboard, then a menu: **Provision → Export → Ship + Deploy**. Every operation in the menu also exists as a non-interactive command, which is what an agent or a phone session uses:

```bash
./release_manager/status.sh --status                 # dashboard, then exit
./release_manager/status.sh --diagnose               # readiness; exit 1 on blockers
./release_manager/status.sh --do validate            # check the path contract
./release_manager/status.sh --do provision
./release_manager/status.sh --do export              # CARGO_BUILD_JOBS=4 in front caps the Rust builds
./release_manager/status.sh --do deploy --yes         # --bundle DIR ships a bundle other than the newest
./release_manager/status.sh --do rollback --list
./release_manager/status.sh --do rollback --latest --yes
./release_manager/status.sh --do reload --yes        # pick up an edited .env
./release_manager/status.sh --do logs
```

Without a terminal, any operation that would prompt needs `--yes`.

## Where things live on the VPS

| What | Path |
| --- | --- |
| Stack directory (compose, scripts, images, `.env`) | `/srv/dev_stack/STRATEGY_SPACE/strategy_space` |
| Rollback archives | `/srv/backup/STRATEGY_SPACE/backup/rollback/images/<version>` |
| Deploy and app logs | `/srv/backup/STRATEGY_SPACE/logs/{deploy,app}` |
| Market data archive (tickvault's, read-only) | `/srv/data/DATA_DOWNLOADER/ARCHIVE` |
| SPAN files (the operator's script's, read-only) | `/srv/data/STRATEGY_SPACE/span` |
| Replay store (the cache, uid 10001) | `/srv/backup/market_data_cache` |
| App data (users' results and scratch, uid 10001) | `/srv/dev_stack/STRATEGY_SPACE/data` |
| Market data folders (`market/`, `registry/`, `lots/`, uid 10001; DEP-12) | `/srv/data/STRATEGY_SPACE/{market,registry,lots}` |
| Database dumps | `/srv/backup/STRATEGY_SPACE/backup/db` |
| Compose project and containers | `strategy_space`: `ssp-app`, `ssp-worker`, `ssp-feed`, `ssp-postgres` |
| Ports (loopback only) | `127.0.0.1:47450` and `127.0.0.1:47451`, reached through cloudflared and the host nginx vhost in `stacks/strategy_space/edge/` |

The layout follows the sibling stacks on this box (`CENTRALISED_BROKER_LOGIN`, `BOE_APP`): code and state under `/srv/dev_stack/<PROJECT>`, backups on the separate backup disk under `/srv/backup/<PROJECT>`. The replay store sits beside them at the path the operator chose.

[`stacks/strategy_space/paths.json`](stacks/strategy_space/paths.json) is the **only** authority for these paths. No script derives a remote path, and the compose file takes its mounts and uid from it through the deploy script. To change a path, edit the contract, validate it (`--do validate`) and re-export.

## Before the first deploy

1. **Ownership (once, needs your sudo password; done on `beonedge`, and Diagnose reports it).** `/srv/backup` is `root:root 755`, so the stack's backup root and the replay store need creating. The deploy roots belong to `beonedge`; the replay store and the app data belong to uid 10001, the containers' user, which is the uid tickvault writes the archive with:

   ```bash
   ssh -t beonedge sudo install -d -o beonedge -g beonedge -m 750 /srv/dev_stack/STRATEGY_SPACE /srv/backup/STRATEGY_SPACE
   ssh -t beonedge sudo install -d -o 10001 -g 10001 -m 750 /srv/backup/market_data_cache /srv/dev_stack/STRATEGY_SPACE/data
   ```

   `install -d` creates a missing directory and sets the owner and mode of an existing one, without touching anything inside it. The scripts never run sudo. `/srv/data/STRATEGY_SPACE`, which holds the SPAN files and the market data folders, belongs to `beonedge` (mode 775); on a new box make it once with `sudo install -d -o beonedge -g beonedge -m 775 /srv/data/STRATEGY_SPACE`, and the deploy makes the folders inside it.
2. **Provision:** `status.sh` → Provision → Provision the VPS. This creates the tree (the dump folder among it), stages `.env.example`, and reports on the archive, the SPAN folder, the replay store and the app data.
3. **`.env`:** place it yourself at `/srv/dev_stack/STRATEGY_SPACE/strategy_space/.env` with mode 600. `.env.example` beside it lists every variable. No script reads, writes or removes it.
4. **The edge:** the tunnel rule, the DNS record, the nginx site and the Access application ([docs/manual/containers-and-deployment.md](../docs/manual/containers-and-deployment.md)). Create the Access application **before** the first deploy.
5. **Diagnose:** `status.sh --diagnose` should report no blocking issues. It reports 47450 as held by the placeholder until the first deploy removes it.

## The three stages

```
Export          BUILD   this computer   builds the images, proves they start, stages a bundle
Ship + Deploy   SHIP    this computer   uploads the bundle over Tailscale, invokes the VPS script
<stack>_deploy  RUN     the VPS         every docker command lives here, under a lock
```

- **The version advances in one place.** Export labels the build from the root `Cargo.toml`'s `[workspace.package]` version, which every crate inherits. A clean tree exactly on tag `vX.Y.Z` gives `X.Y.Z`; anything else gives `<next>-dev.N.gSHA[.dirty]`. A tag on HEAD that names another version than `Cargo.toml` stops Export.
- **Release moves `Cargo.toml`, the tag and the remote together.** `status.sh --do release patch|minor|major [--yes] [--no-push]`, or Export → *Cut a release*. It needs a clean tree on a branch that is not behind its remote, sets the version in `Cargo.toml` and `Cargo.lock`, commits only those two files as `chore(release): vX.Y.Z`, tags it, and pushes the branch and the tag in one atomic push. `--no-push` stops after the tag.
- **All docker work happens on the VPS**, in `strategy_space_deploy.sh` and `strategy_space_rollback.sh`. Given only SSH, the stack directory can be deployed or rolled back by hand.
- **Checksums are verified three times:** locally, after upload, and on arrival inside the VPS script.
- **Each image must prove itself before it ships.** Built one at a time from `docker/<key>.Dockerfile`, each is started under the compose file's hardening with no `.env` and no market data mounted, and must log the two lines of [`lib/stacks.sh`](lib/stacks.sh)'s `stack_image_accept` (CI's images job checks the same), stay running, and run as uid 10001.

## The deploy, step by step (on the VPS)

Lock → release dir → backup tree → disk space → version reconcile → checksums → docker, `.env` and **the data mounts** present → confirm → **database dump** → archive the outgoing images → load the new images, pull Postgres if missing → **make or move the market data folders** as uid 10001 (the first time, with the app stopped) and their mount points in the app data → **remove `ssp-placeholder`** → `compose up` → **health gate** (`http://127.0.0.1:47450/health`, `http://127.0.0.1:47451/health`, then all four containers running) → record the version → prune → report on cloudflared.

If the health gate fails, the deploy **rolls back the images automatically** to the previous release. Neither the database nor the replay store is rolled back, so their formats must stay readable by the release before (RULES.md rule 9): `ssp-app` and `ssp-worker` start on migrations they do not know. A `/health` reading `unconfigured` passes with a warning, since a rollback cannot fix a `.env`. The first deploy has nothing to fall back to.

## The market data

- The archive is mounted **read-only** and never created, pruned or removed by a script. It belongs to tickvault (`market_data_dwndr`).
- The SPAN folder is mounted **read-only** into `ssp-app` and never created: `tools/span-fetch/` writes it as `beonedge`, and a deploy or a reload of a release that mounts it refuses to start without it, since docker would make a missing one as root. A rollback only warns. The deploy warns when the containers' uid cannot list the newest day or read a file of it, Diagnose says the same from the modes, and `tests/release/span_folder.sh` holds all of this (CI's Release scripts job).
- The replay store and the app data are checked, never created: Provision and Diagnose print the `sudo install` line when either is missing or owned by anyone but uid 10001, and the deploy refuses to start without them.
- **The market data folders** (DEP-12, `_shared/_ssp_data_home.sh`): `market/` (the compact SPAN tables, the per-day and minute market tables), `registry/` and `lots/` live under `/srv/data/STRATEGY_SPACE` and are mounted at `/app/data/<name>`, where the app always read them; the worker reads `market/`, the feed `registry/`, both read-only. Their parent belongs to `beonedge`, so no sudo is needed: a one-off `ssp-move-data-<name>` container runs as uid 10001 with the parent's group added and makes each missing folder. The first deploy that mounts them stops the app, the worker and the feed and copies each folder out of the app data into `.<name>.moving` beside its root, compares every entry's path, type and size with the original, marks it `.ssp-whole` and only then renames it into place, saying the files and bytes; a failure starts the release before on the untouched app data. The old copies stay in the app data, marked `.ssp-moved`: the release before mounts only `/app/data` and a rollback to it starts on them and writes there. Before it stops anything, every deploy asks each folder read-only and stops with nothing changed when a folder there lacks `.ssp-whole`, or when an old copy holds a file newer than its `.ssp-moved`, naming the files and printing the two ways on (set the drive's folder aside and move again, or mark the old copy again). Otherwise a folder that is there is never copied over, so a second deploy changes nothing. Once every rollback release a deploy keeps is D59 (`0.1.1-dev.1187`) or later, its retention step, after the pruning, empties the old copies of `market/`, `registry/` and `lots/` in one-off `ssp-old-copy-<name>` containers as uid 10001 (DEP-13, DEP-14): only a copy marked `.ssp-moved` whose drive folder is marked `.ssp-whole`, with nothing newer than the mark, the mark removed last; the folder stays as the running release's mount point. A kept release from before D59 leaves all three, named with the reason, and a failure only warns. `./strategy_space_deploy.sh --old-copies` says what the next deploy would remove and removes nothing, and `ssp_test.sh old-copies [--remove]` does the same for the test stack's rehearsal; `tests/release/old_copies.sh` holds all of it. A reload, or a rollback to a release that mounts the folders, refuses to start without them, since docker would make a missing one as root. `tests/release/data_home.sh` holds all of this.
- The live stack mounts the FYERS candle files (E2 T4): `candles_root` is `/srv/data/DATA_DOWNLOADER/OHLC`, bound read-only at `/data/candles` in `ssp-app` and `ssp-feed` alone (the feed since E29 T1), each once, never made by docker, with compose setting `SSP_CANDLES_DIR` in both. Before a deploy or a reload, `_shared/_ssp_candles.sh` refuses a contract with no root, a missing root, one with no `1MIN` folder, the first folder or `.bin.zst` under `1MIN` the app cannot read as other (a cold walk took 78 s on 2026-12-07), and, from compose's own reading of the file, a candle mount that is writable, from elsewhere, at another place, made by docker or in a service other than the app and the feed, the app without it, the feed naming `SSP_CANDLES_DIR` or mounting the root without the other, or an `SSP_CANDLES_DIR` that is not the mount. A release from before E29 mounts them in the app alone, and a reload after a rollback to one asks its feed nothing. A rollback never checks it, so an older release still rolls back. Diagnose reports the root from the modes three folders deep. `tests/release/live_candles.sh` holds all of this; the test stack mounts the same root from its own `CANDLES_ROOT` (D73, [the test stack](../docs/manual/test-stack.md#the-fyers-candle-files)).
- `paths_validate` refuses a contract whose archive and cache nest inside each other, whose SPAN folder sits inside the cache, whose app data sits outside the root or inside the stack directory, whose market data folders nest with each other, the app data, the stack directory, the archive, the SPAN folder or the cache, or whose uid is 0.

## This box is shared

The VPS also runs the `boe-*`, `market-data-*`, `cbl-*` and `aie-*` production stacks. Every docker command here is scoped to this compose project, its container name or its own `ssp-*` image tags. Nothing prunes globally. `cloudflared` is only reported on, never restarted, because a restart would drop every other site it carries. Deploys use the Tailscale alias `beonedge`, never the public SSH alias. The four containers' caps in compose add up to 7.5 cores and 9.25 GiB (DEP-6), used only after the close, since no job runs during the session (PRJ-6).

## The test stack (DEP-10)

`stacks/strategy_space_test/` is compose project `ssp_test` on the same box: `ssp-test-postgres`, `ssp-test-app`, `ssp-test-worker` and `ssp-test-profile` on the host network at `127.0.0.1:47460` and `:47462`, within 80% of the box and with job limits by the clock (DEP-16, DEP-17), with volumes of their own, the archive and SPAN folders read-only, and market data folders of its own under `/srv/backup/STRATEGY_SPACE/test/data_home`, made or moved by the deploy's own code at each `up` (`seed-move` sets up a move to rehearse). A build is tested there, on the server's own data, before it goes live. `status.sh` never touches it, and `ssp_test.sh` (`up`, `seed-move`, `down`, `status`, `logs`, `load`, `admin-password`, `drive`) touches nothing else: it refuses a compose file that names a live container, volume or mount, and a bundle whose tag already names another image. See [docs/manual/test-stack.md](../docs/manual/test-stack.md).

## Layout

```
status.sh                the only entry point: dashboard, menu and --do
lib/
  ui.sh                  output helpers
  version.sh             version labels from Cargo.toml and the vX.Y.Z tags
  stacks.sh              stack identity, its images and their acceptance lines, ssh plumbing (no paths)
  hosts.sh               host identity: which box, which ssh alias (no default host)
  paths.sh               path contract validation and lookup, the data mounts included
  remote_state.sh        one read-only SSH round trip for the dashboard
  ops_provision.sh       create the VPS tree; print the sudo fix when blocked
  ops_release.sh         bump Cargo.toml and Cargo.lock, commit, tag vX.Y.Z
  ops_export.sh          build, accept, save and stage the three images in a bundle
  ops_ship.sh            upload and invoke the VPS-native deploy
  ops_operate.sh         rollback, reload, logs, containers, diagnose, resources
stacks/
  _shared/               the VPS-native runtime (_ssp_lib, _ssp_data_home, _ssp_deploy, _ssp_rollback)
  strategy_space/        paths.json, compose, entry points, .env.example, APP_GUIDE.md, edge/
  strategy_space_test/   the test stack: compose, ssp_test.sh, its gate and the admin-table SQL
build/                   staged bundles (gitignored)
state/                   local ship ledger (gitignored)
```

The shell scripts here carry comments on purpose. Each safety gate encodes a reason that is expensive to rediscover during an incident.

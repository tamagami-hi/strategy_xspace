# release_manager

The deployment pipeline for the `strategy_space` stack on the home VPS (`beonedge`). It is ported from `env_home`'s pipeline (the broker login service, itself adapted from `blackbox_trage`'s), with the `cbl` prefix renamed `ssp`, the login sidecar and the database dump taken out of the default path, and the market data mounts added.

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
./release_manager/status.sh --do export
./release_manager/status.sh --do deploy --yes
./release_manager/status.sh --do rollback --list
./release_manager/status.sh --do rollback --latest --yes
./release_manager/status.sh --do reload --yes        # pick up an edited .env
./release_manager/status.sh --do logs
```

Without a terminal, any operation that would prompt needs `--yes`. Export stops at the version check (the root `Cargo.toml` is a virtual workspace since A0) until C3 extends it ([architecture](../docs/plans/next/architecture.md) §7); Provision and Diagnose work today.

## Where things live on the VPS

| What | Path |
| --- | --- |
| Stack directory (compose, scripts, images, `.env`) | `/srv/dev_stack/STRATEGY_SPACE/strategy_space` |
| Rollback archives | `/srv/backup/STRATEGY_SPACE/backup/rollback/images/<version>` |
| Deploy and app logs | `/srv/backup/STRATEGY_SPACE/logs/{deploy,app}` |
| Market data archive (tickvault's, read-only) | `/srv/data/DATA_DOWNLOADER/ARCHIVE` |
| Replay store (the cache, uid 10001) | `/srv/backup/market_data_cache` |
| Compose project and container | `strategy_space`: `ssp-app` |
| Port (loopback only) | `127.0.0.1:47450`, reached through cloudflared and the host nginx vhost in `stacks/strategy_space/edge/` |

The layout follows the sibling stacks on this box (`CENTRALISED_BROKER_LOGIN`, `BOE_APP`): code and state under `/srv/dev_stack/<PROJECT>`, backups on the separate backup disk under `/srv/backup/<PROJECT>`. The replay store sits beside them at the path the operator chose.

[`stacks/strategy_space/paths.json`](stacks/strategy_space/paths.json) is the **only** authority for these paths. No script derives a remote path, and the compose file takes its mounts and uid from it through the deploy script. To change a path, edit the contract, validate it (`--do validate`) and re-export.

## Before the first deploy

1. **Ownership (once, needs your sudo password).** `/srv/backup` is `root:root 755`, so the stack's backup root and the replay store need creating. The deploy roots belong to `beonedge`; the replay store belongs to uid 10001, the container's user, which is the uid tickvault writes the archive with:

   ```bash
   ssh -t beonedge sudo install -d -o beonedge -g beonedge -m 750 /srv/dev_stack/STRATEGY_SPACE /srv/backup/STRATEGY_SPACE
   ssh -t beonedge sudo install -d -o 10001 -g 10001 -m 750 /srv/backup/market_data_cache
   ```

   `install -d` creates a missing directory and sets the owner and mode of an existing one, without touching anything inside it. The scripts never run sudo.
2. **Provision:** `status.sh` → Provision → Provision the VPS. This creates the tree, stages `.env.example`, and reports on the archive and the replay store.
3. **`.env`:** place it yourself at `/srv/dev_stack/STRATEGY_SPACE/strategy_space/.env` with mode 600. `.env.example` beside it lists every variable. No script reads, writes or removes it.
4. **The edge:** the tunnel rule, the DNS record, the nginx site and the Access application ([docs/manual/containers-and-deployment.md](../docs/manual/containers-and-deployment.md)). Create the Access application **before** the first deploy.
5. **Diagnose:** `status.sh --diagnose` should report no blocking issues.

## The three stages

```
Export          BUILD   this computer   builds the image, proves it starts, stages a bundle
Ship + Deploy   SHIP    this computer   uploads the bundle over Tailscale, invokes the VPS script
<stack>_deploy  RUN     the VPS         every docker command lives here, under a lock
```

- **The version advances in one place.** Export labels the build from `Cargo.toml`, which must carry a `[package]` version at the root (a root package, even in a workspace). A clean tree exactly on tag `vX.Y.Z` gives `X.Y.Z`; anything else gives `<next>-dev.N.gSHA[.dirty]`. A tag on HEAD that names another version than `Cargo.toml` stops Export.
- **Release moves `Cargo.toml`, the tag and the remote together.** `status.sh --do release patch|minor|major [--yes] [--no-push]`, or Export → *Cut a release*. It needs a clean tree on a branch that is not behind its remote, sets the version in `Cargo.toml` and `Cargo.lock`, commits only those two files as `chore(release): vX.Y.Z`, tags it, and pushes the branch and the tag in one atomic push. `--no-push` stops after the tag.
- **All docker work happens on the VPS**, in `strategy_space_deploy.sh` and `strategy_space_rollback.sh`. Given only SSH, the stack directory can be deployed or rolled back by hand.
- **Checksums are verified three times:** locally, after upload, and on arrival inside the VPS script.
- **The image must prove itself before it ships.** With no `.env` and no market data mounted, it must log `configuration incomplete`, log `serving the dashboard from /app/ui/dist`, stay running, and run as a non-root user. `docker/app.Dockerfile` meets this contract since A0 (CI's images job checks it); the export checks it once C3 points it at the three images ([`lib/stacks.sh`](lib/stacks.sh), `accept_log` and `accept_ui`).

## The deploy, step by step (on the VPS)

Lock → release dir → backup tree → disk space → version reconcile → checksums → docker, `.env` and **the data mounts** present → confirm → database dump (only if one is declared; none is) → archive the outgoing images → load the new images → `compose up` → **health gate** (`http://127.0.0.1:47450/health`) → record the version → prune → report on cloudflared.

If the health gate fails, the deploy **rolls back the images automatically** to the previous release. The replay store is not rolled back, so its on-disk format must stay readable by the release before (RULES.md).

## The market data

- The archive is mounted **read-only** and never created, pruned or removed by a script. It belongs to tickvault (`market_data_dwndr`).
- The replay store is checked, never created: Provision and Diagnose print the `sudo install` line when it is missing or owned by anyone but uid 10001, and the deploy refuses to start without it.
- `paths_validate` refuses a contract whose archive and cache nest inside each other, or whose uid is 0.

## This box is shared

The VPS also runs the `boe-*`, `market-data-*`, `cbl-*` and `aie-*` production stacks. Every docker command here is scoped to this compose project, its container name or its own `ssp-*` image tags. Nothing prunes globally. `cloudflared` is only reported on, never restarted, because a restart would drop every other site it carries. Deploys use the Tailscale alias `beonedge`, never the public SSH alias. The app is capped at 4 cores and 4 GiB in compose so a backtest never starves the session's capture.

## Layout

```
status.sh                the only entry point: dashboard, menu and --do
lib/
  ui.sh                  output helpers
  version.sh             version labels from Cargo.toml and the vX.Y.Z tags
  stacks.sh              stack identity and ssh plumbing (no paths)
  hosts.sh               host identity: which box, which ssh alias (no default host)
  paths.sh               path contract validation and lookup, the data mounts included
  remote_state.sh        one read-only SSH round trip for the dashboard
  ops_provision.sh       create the VPS tree; print the sudo fix when blocked
  ops_release.sh         bump Cargo.toml and Cargo.lock, commit, tag vX.Y.Z
  ops_export.sh          build, accept, save and stage a bundle
  ops_ship.sh            upload and invoke the VPS-native deploy
  ops_operate.sh         rollback, reload, logs, containers, diagnose, resources
stacks/
  _shared/               the VPS-native runtime (_ssp_lib, _ssp_deploy, _ssp_rollback)
  strategy_space/        paths.json, compose, entry points, .env.example, APP_GUIDE.md, edge/
build/                   staged bundles (gitignored)
state/                   local ship ledger (gitignored)
```

The shell scripts here carry comments on purpose. Each safety gate encodes a reason that is expensive to rediscover during an incident.

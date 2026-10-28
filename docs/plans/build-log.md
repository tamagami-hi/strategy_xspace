# The platform: build log

What was built in the platform, newest last. Each section: what was built, what was verified (numbers), what was decided, and what was corrected. The market data library's log is [its own](../market_data/build-log.md).

## P0. Foundations, 2026-10-28

**Asked by the operator:** a new repository for a backtesting platform on the Indian market, its structure, docs and release manager first, decisions recorded before any implementation (PRJ-3).

- **Explored:** env_home's `release_manager/` and its README and decisions; blackbox_trage's README, CLAUDE.md and docs tree; tickvault's storage specification and writer (`market_data_dwndr` `5f62a2f`); the VPS, read-only over `ssh beonedge` ([the survey](../market_data/reports/2026-10-28/archive-survey.md)).
- **Built:**
  - [RULES.md](../../RULES.md): 21 rules distilled from env_home's 17 and blackbox_trage's 18, each citing its source, with three of this project's own (the archive is read-only, unknown stays unknown, no look-ahead); the authority order, context, docs and verification. README.md is the project's page for GitHub readers (DOC-2), CLAUDE.md the agents' summary.
  - `docs/` in blackbox_trage's grouped layout (DOC-1): the platform's decisions (18 rows), questions (rows 1 to 8), this log and the plan; the market data library with its decisions (9 rows), questions (rows 9 to 17), the format reference, the survey and two proposals; the strategies' front page; the deployment manual.
  - `release_manager/`, ported from env_home: the `cbl` prefix renamed `ssp`, the stack `strategy_space` on port 47450, the login sidecar removed, the database dump kept but off, and a `data` section in `paths.json` (the archive read-only, the cache, uid 10001) that paths validation, provisioning, the dashboard, the diagnosis and the VPS-side deploy and rollback all check; compose takes its mounts and uid from the contract through the deploy script.
  - `.github/workflows/ci.yml`, `.gitignore`, `config/env.example`.
- **Verified:** `bash -n` on all 17 scripts; the contract validates (`status.sh --do validate`); four broken copies of it are refused (nested archive and cache, uid 0, a space in a path, a missing cache root); `status.sh --diagnose` against the VPS reports 502 archive files, the free port, an active `cloudflared`, and exactly the three directories that need the operator's sudo and the missing `.env`.
- **Measured** (the survey): decompression 1.7–2.3 GB/s on one core; the backup disk 98–193 MB/s; so a raw cache would be slower than the archive (row 9).
- **Corrected:** the operator's "the data is saved in `/srv/data/`" is, precisely, `/srv/data/DATA_DOWNLOADER/ARCHIVE`, unreadable by the `beonedge` user (uid 10001, mode 0600), which is why the container runs as 10001 (SRC-4).
- **Not done:** nothing deployed; no remote (row 5); `shellcheck` was not available on the machine, so only `bash -n` ran.

## P0a. The VPS provisioned, 2026-10-28

- **The operator** made the three directories with sudo ([manual](../manual/containers-and-deployment.md) step 0): `/srv/dev_stack/STRATEGY_SPACE` and `/srv/backup/STRATEGY_SPACE` as `beonedge` 750, `/srv/backup/market_data_cache` as uid 10001 750. A second run of the cache command changed nothing, as `install -d` should.
- **`status.sh --do provision`** created the stack directory, `images/`, the backup tree (`backup/rollback/images`, `logs/deploy`, `logs/app`) and staged `.env.example`; it found the archive and the cache owned by uid 10001.
- **Verified:** `status.sh --diagnose` passes every check but one: the `.env` is not placed (the operator's, after Access is configured). `cloudflared` active, 1.7 T free on the cache's disk, 502 archive files.

## P0b. The remote, 2026-10-28

- **The operator** named the repository `strategy_xspace` and asked for it on GitHub under the account `gh` is signed in as, with the local folder renamed to match (row 5, now REL-4).
- **Built:** `tamagami-hi/strategy_xspace`, created **private** with `gh repo create`: the conservative reading of row 1, which stays open, because `strategyspace.beonedge.in` is in the docs and the edge templates. `main` tracks `origin/main`; the folder moved from `~/PROJECTS/stream_and_test` to `~/PROJECTS/strategy_xspace`.
- **Unchanged on purpose:** the stack's names (`strategy_space`, `ssp-*`, `/srv/dev_stack/STRATEGY_SPACE`) and the hostname. The VPS is already provisioned under them, and the operator renamed only the repository and the folder.
- **Corrected:** the tunnel template's comment named the old folder.

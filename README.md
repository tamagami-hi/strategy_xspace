# StrategySpace

**Backtest trading strategies on second-by-second Indian market data, analyse them on a dashboard, and stream the market live.**

StrategySpace replays a full trading session of the Indian market one second at a time, then the next session, and the one after, fast enough that a multi-day backtest never stalls. Strategies run against the raw 1-second snapshots (option chains with L1 quotes; stocks and futures with five-level depth) or against OHLC bars of any timeframe (1, 3, 5 minutes and up) built from the same data. The results land on an analytics dashboard served at `strategyspace.beonedge.in`.

> **Status: design and infrastructure.** The rules, the architecture decisions, the release pipeline and CI are in place, and the data source has been surveyed and measured. No application code exists yet. See the [roadmap](#roadmap).

## Features

| | Planned capability |
| --- | --- |
| **Tick-level replay** | Every captured second of a session (about 23,000 a day), across as many days as asked, with seek, pause and replay speed control |
| **Bar backtests** | OHLC bars of 1, 3, 5 minutes or any other timeframe, built from the 1-second grid |
| **Our own security ids** | Every option, future, stock and index gets a stable id of its own; strategies subscribe the way they would to a broker's market feed |
| **Option chains and depth** | Index option chains (LTP, OI, volume, best bid/ask, day OHLC per strike) and five-level books for F&O stocks and index futures |
| **No look-ahead** | A strategy at second *t* sees only what existed at *t*; bars appear only once closed |
| **Strategy analytics** | P&L, drawdowns, trade lists and per-strategy reports on a web dashboard |
| **Live streaming** | Market data pushed to the dashboard as it happens (the source is still being chosen) |
| **Safe by construction** | Read-only access to the market data archive; no broker credentials and no order placement |

## How it works

```
tickvault archive (*.bin.zst, zstd level 17, read-only)
        │  decoded once per day, segments merged, every frame validated
        ▼
replay store ──────────── security-id registry
(columnar by security,    (stable u32 ids for every
 1-second grid, mmap)      option, future, stock, index)
        │
        ▼
Rust service ─┬─ replay clock (multi-day, seekable) ─ strategies ─ fills, charges, P&L
              ├─ OHLC bars (1m, 3m, 5m, …) from the 1-second grid
              ├─ live market stream
              └─ HTTP API + server-sent events ── analytics dashboard
```

### The data

The market data is captured by **tickvault**, a separate application on the same server, which records the Indian market once a second and archives each day as zstd-compressed binary files:

| Source | What a frame holds | One day, compressed → raw |
| --- | --- | --- |
| Index option chains (NIFTY, BANKNIFTY, FINNIFTY, MIDCPNIFTY, SENSEX, BANKEX) | spot, India VIX, ATM ± 50 strikes, 15 fields per side | 26 MB → 585 MB (NIFTY) |
| Index futures and spot | every index's spot and three futures, five-level depth | 8 MB → 191 MB |
| F&O stocks | about 200 stocks: spot and three futures, five-level depth | 213 MB → 5.8 GB |

Prices are stored as integer paise, so nothing is rounded. The archive held 502 files covering 68 trading days when it was surveyed (2026-07-23 to 2026-10-28), and it grows every session.

### Why a replay store

Decompressing is fast (about 2 GB/s on one core), but a whole day's raw frames are large, and the server's data disks read at 100–190 MB/s. Caching raw days would therefore make replays slower than decompressing from the archive. StrategySpace instead decodes each day once into a column store keyed by its own security ids, under `/srv/backup/market_data_cache`. A strategy that needs NIFTY's spot and ten strikes reads only those columns, not all 101 strikes × 31 fields every second. The full reasoning and the measurements are in the [replay store plan](docs/market_data/next/replay-store-plan.md) and the [archive survey](docs/market_data/reports/2026-10-28/archive-survey.md).

## Tech stack

| Layer | Choice |
| --- | --- |
| Backend, replay engine, data reader | **Rust** |
| Dashboard | a web UI built into the same image (framework to be decided) |
| Packaging | Docker image, run with Docker Compose |
| Hosting | a home server, behind **Cloudflare Tunnel** and **Cloudflare Access** (Google sign-in) |
| Releases | `release_manager/status.sh`: build, verify, ship and deploy, with automatic rollback |
| CI | GitHub Actions |

## Repository layout

```
docs/                  architecture, decisions, plans, manuals and reports (indexed in docs/README.md)
  plans/               the platform's decisions, open questions, build log and roadmap
  market_data/         the market data library: archive format, replay store, security ids
  strategies/          one folder per strategy
  manual/              deployment and operations
release_manager/       the release pipeline (status.sh) and the deployed stack's files
config/env.example     every environment variable the service reads
.github/workflows/     continuous integration
RULES.md               how work is done here
```

The Rust crate (`Cargo.toml`, `src/`, `tests/`), the dashboard (`ui/`) and the `Dockerfile` arrive with the first phase of code.

## Getting started

There is nothing to build yet. What runs today:

```bash
# validate the deployment contract
./release_manager/status.sh --do validate

# check the server is ready for a first deploy (read-only, needs SSH access to the server)
./release_manager/status.sh --diagnose
```

Requirements: `bash`, `jq`, `git`, `ssh` and `rsync`; Docker and a Rust toolchain once there is code.

## Deployment

Releases are built locally into a versioned, checksummed bundle, shipped over SSH, and deployed on the server by its own script. The deploy is health-gated and rolls back to the previous release automatically if the health check fails. The service listens on loopback only and is reached through Cloudflare Tunnel and an nginx virtual host, with Cloudflare Access in front.

- the release pipeline: [release_manager/README.md](release_manager/README.md)
- the one-time server, tunnel and Access setup: [docs/manual/containers-and-deployment.md](docs/manual/containers-and-deployment.md)

## Roadmap

| Phase | What it delivers | State |
| --- | --- | --- |
| 0 | Foundations: rules, decisions, release pipeline, CI, data survey | **done** |
| 1 | A Rust reader for every tickvault file, checked against tickvault's own reader | next |
| 2 | Security-id registry and replay store, with measured seek and replay times | planned |
| 3 | Replay engine and strategy interface, multi-day, look-ahead-proof, with OHLC bars | planned |
| 4 | Backtest accounting: fills, Indian charges, P&L and metrics | planned |
| 5 | Service and dashboard, first deploy behind Cloudflare Access | planned |
| 6 | Live market streaming | planned |
| 7 | The first strategies | planned |

Details and the decisions each phase waits on are in the [plan](docs/plans/strategy-space-plan.md).

## Documentation

- [docs/README.md](docs/README.md): every document, by group and status
- [docs/plans/decisions.md](docs/plans/decisions.md): what has been decided
- [docs/plans/questions.md](docs/plans/questions.md) and [docs/market_data/questions.md](docs/market_data/questions.md): what is still open
- [docs/market_data/reference/tickvault-archive.md](docs/market_data/reference/tickvault-archive.md): the data format, byte by byte

## Contributing

Every rule for working on this repository (safety, testing, commits, documentation) is in **[RULES.md](RULES.md)**.

## License

No license has been granted. All rights reserved.

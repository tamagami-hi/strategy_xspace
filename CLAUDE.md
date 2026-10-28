# CLAUDE.md

Read [RULES.md](RULES.md) first: it holds the authority order, the rules, how to prepare context and how the documents are kept. Where this file and RULES.md differ, RULES.md wins and this file is corrected. [README.md](README.md) describes the project for readers and governs nothing.

## Where the project stands (2026-10-28)

- **Phase 0 is done:** rules, the documents in blackbox_trage's grouped layout, `release_manager/` ported from env_home, CI, and the archive surveyed and measured on the VPS ([the survey](docs/market_data/reports/2026-10-28/archive-survey.md)). See [docs/plans/build-log.md](docs/plans/build-log.md).
- **No application code exists.** Phase 1 (the archive reader) is next; it needs no open question answered. Phase 2 (the replay store) waits on rows 9, 10 and 13.
- **Nothing is deployed. The VPS is provisioned** (2026-10-28): the three directories exist with their owners, and the stack tree and `.env.example` are staged. Still needed: the operator's `.env` and the edge (tunnel rule, DNS, nginx site, Access application): [docs/manual/containers-and-deployment.md](docs/manual/containers-and-deployment.md). `./release_manager/status.sh --diagnose` lists what is missing.
- **Open questions** are rows 1 to 4 and 6 to 8 in [docs/plans/questions.md](docs/plans/questions.md) and 9 to 17 in [docs/market_data/questions.md](docs/market_data/questions.md). Never decide one in code.
- **The remote is [tamagami-hi/strategy_xspace](https://github.com/tamagami-hi/strategy_xspace)** (private, REL-4); the folder is `~/PROJECTS/strategy_xspace`. Commit to `main`; push only when the operator asks, and never change the repository's visibility (row 1).
- The operator often drives sessions from a phone. Use `release_manager/status.sh --do <op>` (never the interactive menu) and keep replies short.

## Task map

| Task | Read |
| --- | --- |
| reading the archive (phase 1) | [docs/market_data/reference/tickvault-archive.md](docs/market_data/reference/tickvault-archive.md), then tickvault's `docs/20-data-and-storage/bin-structure-spec.md` and `backend/app/bin_codec/` in `~/PROJECTS/market_data_dwndr` |
| the replay store, security ids (phase 2) | [docs/market_data/next/replay-store-plan.md](docs/market_data/next/replay-store-plan.md), [docs/market_data/next/security-id-plan.md](docs/market_data/next/security-id-plan.md), [the survey](docs/market_data/reports/2026-10-28/archive-survey.md) |
| replay engine, bars, strategies (phases 3, 4, 7) | [docs/plans/strategy-space-plan.md](docs/plans/strategy-space-plan.md), [docs/strategies/README.md](docs/strategies/README.md) |
| deploying, the VPS, Cloudflare | [release_manager/README.md](release_manager/README.md), [docs/manual/containers-and-deployment.md](docs/manual/containers-and-deployment.md) |
| CI | [.github/workflows/ci.yml](.github/workflows/ci.yml) |

## Rules at a glance (RULES.md governs, by number)

1. No orders, ever.
2. Never deploy unasked; never sudo on the VPS.
3. `.env` is the operator's.
4. The archive is read-only.
5. Unknown stays unknown: no forward fill, no repaired frame, each frame's own axis.
6. No look-ahead.
7. No invented defaults.
8. The VPS is shared: scope every docker command to `strategy_space` and `ssp-*`.
9. Stored formats stay readable by the previous release.
10. Open decisions and gates are the operator's.
11. No comments in source.
12. Tests first, in `tests/`; 80% coverage; never weaken a failing test.
13. Keep it simple.
14. Files of 200–400 lines, 800 at most.
15. No `#[allow]`; wire every field.
16. Commit to `main`; the body is the log; the operator's identity only, no attribution lines.
17. Fix classes, not instances.
18. Collect questions; don't stop to ask.
19. Real numbers, with the machine and the command.
20. Trust the code over the docs.
21. Update the docs after every change lands.

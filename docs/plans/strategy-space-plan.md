# The StrategySpace plan

**Status: phase 0 built 2026-10-28; phases 1 to 7 proposed by the planning agent for the operator's review.** Each phase names the decisions it carries, the question rows it waits on, and its gate. A gate is the operator's to close; the build reports the evidence (RULES.md rule 10).

## The phases

### Phase 0: foundations (built 2026-10-28)

The rules, the documents in blackbox_trage's layout, `release_manager/` ported from env_home and adapted to the market data mounts, CI, the git repository, and the archive surveyed and measured on the VPS. Carries PRJ-3, REL-1 to REL-3, DOC-1, DOC-2. Recorded in [build-log.md](build-log.md) P0.

### Phase 1: the archive reader

A Rust reader for all three of tickvault's file kinds (index chain schemas 1 and 2, the stock matrix, the index F&O matrix), with `.pN` segments merged by timestamp, streaming zstd decompression, every frame validated (lengths, a strictly ascending axis, row counts against the header), and a timestamp index for seeking. Carries SRC-1 to SRC-3. **Waits on nothing.**

- **Tests:** golden comparisons against tickvault's own Python reader (`backend/app/bin_codec/reader.py`) on real days copied to a fixture by the operator, since the archive cannot be read as `beonedge`; refusal tests for every malformed frame shape.
- **Gate:** every one of the archive's files decodes; per file, the frame count and first and last timestamps match tickvault's scan; the decode rate is measured on `beonedge` and recorded.

### Phase 2: security ids and the replay store

The registry ([security-id-plan.md](../market_data/next/security-id-plan.md)) and the store ([replay-store-plan.md](../market_data/next/replay-store-plan.md)). Carries CACHE-1, SID-1 and REP-1's storage half. **Waits on rows 9, 10 and 13**, and the operator's sudo for `/srv/backup/market_data_cache`.

- **Gate:** the targets in the replay store plan §4, measured on `beonedge` with the commands recorded; a rebuild of the registry from the archive reproduces the saved ids.

### Phase 3: the replay engine and the strategy interface

The replay clock (seek, pause, speed, across days with prefetch), subscriptions by id or by query, bars of any timeframe from the 1-second grid, and the strategy trait. Carries REP-1, BAR-1. **Waits on rows 11, 12 and 17.**

- **Tests:** look-ahead (RULES.md rule 6) at every boundary: the second, the bar's close, the day's end; gaps reported, never filled.
- **Gate:** a no-op strategy over every stored day without one look-ahead or gap violation, and the multi-day replay time.

### Phase 4: backtest accounting

Fills, Indian charges, positions, P&L, drawdowns, trade lists, and results written under `/app/data`. **Waits on rows 3 and 7.**

- **Gate:** charges reconciled by hand against a contract note the operator supplies; P&L arithmetic in integer paise end to end.

### Phase 5: the service, the dashboard, the first deploy

The HTTP API and server-sent events, Cloudflare Access JWT verification, the dashboard, the image (`Dockerfile`, non-root uid 10001, the acceptance lines `release_manager` expects), and the first deploy behind Access. Carries STK-1, STK-2, DEP-1 to DEP-6. **Waits on rows 1, 2 and 5**, and the edge setup ([manual](../manual/containers-and-deployment.md)).

- **Gate:** `status.sh --diagnose` clean; from outside, every route redirects to the Access sign-in; a replay watched end to end on the dashboard.

### Phase 6: live streaming

Carries STRM-1. **Waits on row 6.**

### Phase 7: the first strategies

Each in its own folder under `docs/strategies/` with its own rules (RULES.md, "Whose rules these are"). **Waits on row 8.**

## Order

Phase 1 can start now. Phases 2 and 3 can overlap once phase 1's reader exists. Phase 5 can start beside phase 3 for everything but the replay views. The rows that gate the most work are 9, 10 and 13 (phase 2), then 11 and 12 (phase 3).

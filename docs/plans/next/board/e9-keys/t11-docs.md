# T11: the docs

**Task:** E9 T11. **Who:** the cloud. **Depends on:** T1 to T10. It is written last, against the code as built (rule 20: where the code and these plans differ, the code wins, and the report says where).

**Rule 21:** by the milestone's end every document describes the code. That makes this one docs-only commit, `docs: keys, not ids, in every document (SID-8 to SID-10, REL-5, E9 T11)`.

**Never edit:**
- `docs/records/` (decisions, questions, the build log, the checks record) and `docs/plans/next/board/`: they are the local session's. It marks SID-1 to SID-7 replaced and writes E9's build log;
- the frozen files: every `decisions.md`, `questions.md` and `build-log.md`, `docs/code-checks.md`, and every `reports/<date>/`. Their links to the old plan stay as they are, as they did when other plans moved;
- `docs/feed/data-inventory.md` and `AGENTS.md`, which are untracked and the operator's;
- "the trial registry" (VAL-1) in `docs/engine/next/analytics-plan.md` §4 and `docs/engine/README.md:26`. It is the trial ledger, a different thing, and stays.

Line numbers are at `ec13969`. Find each place again after T1 to T10. This file's tables are the list of what to change.

## What to build

### 1. The security-id plan is retired; a keys plan takes its place

1. `git mv docs/market_data/next/security-id-plan.md docs/market_data/completed/security-id/security-id-plan.md`. This is the project's way with a finished plan (RULES.md "Updating the docs"). Its body stays as the record of what the registry was. Its status line becomes: "Built in A2, B3 and E4 T3; retired in E9 (SID-8 to SID-10, REL-5). The code no longer has a registry: see [instrument-keys-plan](../../next/instrument-keys-plan.md)."
2. **`docs/market_data/next/instrument-keys-plan.md` (new),** written from the code:
   - **§1 The key:** `InstrumentKey` (`crates/ssp-core/src/instrument/`), its fields in order, its size test, `Kind` and its order, `Exchange`, `OptionSide` and `Symbol` (1 to 15 bytes, no `:`, SID-10). The text form with the README's examples, and `parse` and `Display` round-tripping. `KeyError`'s four names, and where `key_kind_mismatch` is raised (KQ2).
   - **§2 A day numbers its own contracts:** `DayKeys`; the quote guard as a key compare (KQ6); `lot_disagreement` against the day's own matrix header (KQ9); store v2 (`keys.bin` with each matrix key's header lot, slots in `grid.bin`, manifest version 2, refused by the previous release).
   - **§3 Scan records:** the `source_days` table. The two tiers: per-second source-days scanned in full on arrival, candle files never opened to build the catalogue (KQ12). Matrix holdings (KQ14). The `market_scan` job, what queues it (the start, each close, the candle watcher, a waiting run, the admin) and `ssp-app check scan`. What replaced "registered" at each gate, with `scan_unread` and `awaiting_scan`. No admin override (KQ17).
   - **§4 Keys in files and the API:** `key` (Utf8) in fills, trades, events and views. Every run file at `ssp_schema` 2, accepted alone; the market tables kept at 1 (`MARKET_SCHEMA`, set per table, in Rust and in the worker). No `instruments.json`: a stock future charged on BSE is `SFUT:BFO`, read from its fill's key against its stock's `EQ:NSE` key. `?key=`, percent-encoded, never a path segment, several keys as the parameter repeated. Kind filters match exactly (`FUT` index futures, `SFUT` stock futures). The listing needs an underlying and a date or an expiry, and its cursor is a key (KQ15). The feed's `/instruments?key=`.
   - **§5 Candles:** they map to the same keys; tradingsymbols are spelled verbatim (SID-10), so M&M's chain in folder `M_M` trades its options, keyed by the header's tradingsymbol; a bad file fails its day by name and writes a refused scan record.
   - **§6 Why:** the README's measured figures (1,192,720 keys, about 432 MiB in every process, 2 h 06 m to register the candles, the feed re-reading 336 MB a minute), with the date and machine.
   - **§7 What it replaced:** the registry, its log and its folder (left on disk, unread), SID-1 to SID-7 (the decisions record says what replaced them), and the fresh start (REL-5).
   - **§8 Tests:** where each is, by file and test name.
3. Update the links in every file this task touches. Then `CLAUDE.md`'s task map: only the row "the replay store, security ids, candles", which becomes "the replay store, instrument keys, candles" and links the keys plan. Nothing else in `CLAUDE.md`. Also `docs/README.md` (the index: the new plan and the moved one) and `docs/market_data/README.md` (the group's front page).

### 2. The plans, rewritten for keys

| document | what changes |
|---|---|
| `docs/plans/next/data-model.md` | §1's registry row (`:12`) becomes the scan records in Postgres. §2 gains `source_days` (T6's columns), and `jobs`' kinds and targets (`:119-123`) with `market_scan`. Migrations: T6's and the fresh start, REL-5's one exception to rule 9, which keeps `trial_ledger` and `family_trial_counts` (VAL-1). §3 Files: `registry/` (`:354-356`) is "left from before E9, unread"; the market table is written by `market_scan`; `instruments.json` (`:391-393`) is gone, since a stock future charged elsewhere is read from its key. Parquet schemas (`:464`, `:473`, `:493`, `:505`): `key` Utf8 for `security_id`. `ssp_schema` (`:464`, `:497`): every run file is 2 and its readers accept 2 only; the market tables stay at 1 (`MARKET_SCHEMA`, set per table, in Rust and in the worker) and stay readable. Retention: `ssp-app admin fresh-start`, and the kept trials' series under `trials/`. §5 Tests (`:552`): "Registration" becomes the scan's tests, and the fresh start gets a bullet |
| `docs/plans/next/http-api.md` | §1 Conventions (`:9`): ids are UUIDs, and an instrument is named by its key text, percent-encoded in a query. The error envelope gains the four `key_*` codes, `409 scan_unread`, `409 awaiting_scan` and `422 source_refused` (T6), and an all-digits key is `key_malformed`. §4 slippage (`:120`). §7 Replays (`:203-228`, `:277`, `:287`): every `security_id` field is `key`; the book's instrument has `key` and `underlying`. §8 Market data (`:308-312`): the instruments route's two forms (each `kind` matched exactly, `FUT` index futures and `SFUT` stock futures), `series` and `bars` by `?key=`, the chain's sides, as T7 built them; `unregistered_days` (`:332-353`, `:382`) as T6 named it; "served from memory" (`:403`). §9 Admin (`:457-463`): the market overview as T6 made it, `POST /admin/market/market-scan`, the lot-days underlyings (`:460`), the withdrawn and registry-check routes gone, `memory` in `/admin/storage`. The job kinds |
| `docs/plans/next/architecture.md` | `ssp-core`'s modules (`:97`: `registry` gives way to `instrument`, `scan` and `market_table`). §3 How work flows (`:153` registration becomes the scan; `:155` what queues a transcode). §4 Storage (`:174`, `:178`: the registry folder unread, the feed reads no log). §6 Resources (`:205`, `:207`: no key table in any process, memory figures, `MALLOC_ARENA_MAX`, the jemalloc build option). §7 (`:227`, `:230`). §8 (`:255`: what the feed reads under `SSP_APP_DATA_DIR`) |
| `docs/plans/next/dashboard.md` | §4 (names come from the key, no request), §9 The replay viewer (the search's Underlying field, futures by `FUT` or `SFUT`), §11 Admin pages (the market page as T6 made it, Storage's memory panel, the withdrawn form gone) |
| `docs/market_data/next/feed-api-plan.md` | §1, §3 Conventions, §4 Routes, §5, §6 Limits and paging (the cursor is a key), §8 Examples, §9 Building it, §10 Tests: keys only, as T7 built them |
| `docs/market_data/next/candles-plan.md` | §2, "Where the files are", §4 The reader, §6 Tests: SID-9's kinds, SID-10's symbols, the catalogue from the listing alone |
| `docs/market_data/completed/replay-store/replay-store-plan.md` | §3 (columns by security id), "Source grid and security presence", "Manifest and atomic publication", "Column files and the chain transcoder", "Registering a day", "The per-day market table", §4: store v2's per-day slots and `keys.bin`. The task map cites this plan, so it is kept current |
| `docs/engine/next/simulator.md` | §1, §2, §3 The view (no registry in `View`), §6 Charges and lot sizes (`lot_disagreement` against the day's matrix header, KQ9), §8, §9 Positions (a position's identity across days is its key), §11 Tests |
| `docs/engine/next/strategy-spec.md` | `:23` ("its id in the registry" goes); `:179` (`no_security_id` leaves the reasons, and the "no security id is passed over" rule goes, KQ7); `:351` (`ssp-core::registry::minutes` becomes the market table's module) |
| `docs/engine/next/analytics-plan.md` | `:32`: the S table is written by `market_scan`. Nothing in §4 |
| `docs/engine/completed/analytics/analytics-worker.md` | §2 and §3: the worker's `TRADES` and `EVENT_LOG` columns (`key` utf8); a run's files at `ssp_schema` 2, the market table still read at 1 (`MARKET_SCHEMA`). The task map cites it |
| `docs/plans/next/build-order.md`, `parallel-build.md`, `build-prompts.md` | These are history. Where A2, A3, A6, B3 or §2 deliver the registry, add "(retired in E9, SID-8)" and leave the rest. A standing order that runs `check register` (`build-prompts.md:59`) names `check scan` |
| `docs/plans/strategy-space-plan.md` | `:23` (the map's row links the keys plan); `:42` is history: "(retired in E9)" |
| `docs/market_data/reference/tickvault-archive.md`, `fyers-historical-data.md` | each mention of the registry or a security id: the key |

### 3. The manuals (`docs/manual/`)

1. **`containers-and-deployment.md`:**
   - "The market data folders" (DEP-12): `registry/` is left on disk, unread, until the local session removes it.
   - "Registering the archive": T6's `ssp-app check scan --archive <dir> [--candles <dir>]` replaces `check register`: it reports a scan and its catalogue, with `vm_hwm_kib`, and writes nothing.
   - "Running headless": `check run` takes no `--registry`.
   - "A source-day moved out" (D74) goes: a bad source-day is left out by its scan record alone.
   - "Measuring the store" and "The replay store's budget": `check store` takes no `--registry`, and the store's folder is `v2`.
   - New sections:
     - the fresh start: `ssp-app admin fresh-start`, when to run it (after the upgrade, before the app serves), what it removes and keeps (the trial ledger and family counts kept, each kept trial's series copied under `trials/`), its refusal while an app serves, its counts and audit rows;
     - building the jemalloc image (`--build-arg SSP_APP_FEATURES=jemalloc`);
     - `MALLOC_ARENA_MAX` on `ssp-app`;
     - the memory figures on Admin → Storage and their unknowns.
2. **`feed-api.md`:** Running it, Conventions, Routes, Limits and paging, Archived availability and Examples: keys only, `/instruments?key=`, the listing's required parameters, and the formats' columns as T7 built them.
3. **`test-stack.md`:** "Starting it", "Resources by the clock" and "The market data folders and the rehearsal": the scan replaces registration, and the fresh start is one step of a rehearsal. "Proven on 2026-11-30" is a dated record and stays.
4. **`underlyings.md` (`:21`, `:31`):** the catalogue reads the scan records, not the registry. The days "the registry does not hold yet" become the days not scanned yet, as T6 named them.
5. **`strategies.md:87`:** `no_security_id` leaves the list. The Docs page shows this manual (`ui/src/pages/docs/manuals.ts:4`). The change is inside one bullet, so no heading moves and the docs journey's contents count holds.

### 4. The rules, the README and the env examples

1. **`RULES.md:49`, rule 9's examples:** "(the replay store, the security-id registry, any schema)" becomes "(the replay store, every run's files, the scan records, any schema)". **The operator approved this edit on 2026-12-16,** so make it. It is a wording fix: the rule is unchanged, so "Rules at a glance" in `CLAUDE.md` stays.
2. **`README.md`:** Features, How it works and Repository layout name keys, scan records and `market_scan`. No registry.
3. **`config/env.example:35` and `release_manager/stacks/strategy_space/.env.example:44`:** the comment "the registry, the market table and every user's results" becomes "the market table and every user's results (registry/ is left from before E9, unread)". Comment lines only: both files keep the same keys, which the sweep's `diff` checks.

## Tests

This is a docs-only commit, so no Rust, Python or Vitest test changes. These checks stand in:
1. **Links:** every relative link in each file this commit changes resolves. For example: `grep -o '](\([^)#]*\.md\)' <file>`, checked with `test -e` against the file's folder. **Control:** the old path `../../market_data/next/security-id-plan.md`, left in one file by hand, is found.
2. **Words:**
   - `grep -rniE "security[_ -]id|registry|check register" docs/plans/next docs/manual docs/market_data/next docs/engine/next README.md RULES.md` finds only what this file allows: "the trial registry" (VAL-1), history marked "(retired in E9)", `registry/` named as left unread, and the board folder;
   - `grep -rn "security_id" docs/engine/completed/analytics docs/market_data/completed/replay-store` finds nothing.
3. **The Docs page:** `npm run build` (the manuals are bundled) and `npm test` pass. `ui/tests/e2e/docs.spec.ts` (the local session runs it) still finds its headings and contents count.

## Acceptance

1. `docs/market_data/completed/security-id/security-id-plan.md` exists with its retired status line. `docs/market_data/next/security-id-plan.md` does not. `docs/market_data/next/instrument-keys-plan.md` describes the code as built, with tests by name.
2. Every row of the tables above describes keys, scan records and the fresh start as built. None describes the registry as current.
3. `RULES.md` rule 9 names no registry. `CLAUDE.md`'s task map links the keys plan, and nothing else in `CLAUDE.md` changed.
4. No file under `docs/records/`, `docs/plans/next/board/`, `reports/`, or a frozen `decisions.md`, `questions.md`, `build-log.md` or `code-checks.md` changed (`git diff --stat` shows none).
5. The links and words checks above pass. Where the code differs from T1 to T10's plans, the docs follow the code and the report lists each difference.

## Out of scope

- The decisions (SID-1 to SID-7 marked replaced; SID-8 to SID-10 and REL-5 set built), E9's build log, the checks record, `CLAUDE.md`'s "Where the project stands", and moving the keys plan to `completed/` at E9's close: the local session, through tally.
- `docs/feed/data-inventory.md`: the operator's.
- The board's `e4-candle-par.md` (its T3, "security ids for candle instruments") and the frozen reports: the local session's, not cloud work.

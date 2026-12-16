# E9: keys, not ids (the global registry retired)

**Milestone:** E9, group market_data, in tally's ledger (tasks 1 to 11, 6 as 6a to 6c, and 12 the close). **Who:** the cloud agent writes every line of code, test and doc named here, in one round. The local session runs the full local CI, tests and measures on the VPS's real data, keeps tally, lands and deploys.

**The decisions** (all 2026-12-15, in `docs/records/decisions.json`):
- **SID-8:** the global security-id registry is retired. An instrument's key is its identity everywhere: a packed fixed-width key in memory, and text in stored files, the API, the feed and the dashboard. Each day numbers its own contracts where it needs numbers. No process holds a global key table. Registration assigns no ids. **The market data stays where it is on the VPS and is read in place.**
- **SID-9:** the key names its kind. Stock options are `SOPT:`, stock futures `SFUT:`. `OPT:` and `FUT:` are index-only; `IDX:` and `EQ:` are unchanged. A key reads the same without the exchange classifier.
- **SID-10** (Q307): a stock option spells its tradingsymbol verbatim, `&` and `-` included (`SOPT:NFO:M&M:2026-12-29:350000:CE`). A tradingsymbol is any non-empty text without `:`.
- **REL-5:** a fresh start.
  - **Removed:** everything related to backtests and analysis, replays included: runs and their results, views and adjustments, analyses, sweeps, walk-forwards, hold-outs, replays, and their shares, notifications and stored files.
  - **Kept:** users, strategies and their versions, admin tables, settings, audit rows, the market table and the market data. **The trial ledger and the family trial counts are kept too** (the operator, 2026-12-16, VAL-1), so later significance figures still count every variant tried before.
  - Rule 9 does not apply to this release, this time only. The local session backs up the database before the upgrade.
- SID-2 (dense ids) and SID-3 (the spelling, now amended by SID-9 and SID-10) stay in force until this release ships. Then the local session marks them, SID-1 and SID-4 to SID-7 as replaced.

**The engine freeze is lifted for this milestone.** Every other rule in RULES.md and this board's README stands.

## Why

- **Measured on the test stack** (`.temp` notes of 2026-12-15; the figures are repeated here because the cloud cannot read `.temp`):
  - The registry holds 1,192,720 keys once four years of FYERS candles are in: index options 254,038, stock options 921,474, stock futures 14,076, stocks 2,423, index futures 702, spots and VIX 7.
  - Every process holds all of it: about 432 MiB.
  - Registering the candles took 2 h 06 m, decoding every frame of 603,953 files only to assign ids.
  - Its peak and per-run copies killed the test app at its 6 GiB cap.
  - `ssp-feed` re-reads the 336 MB log every 60 s inside a 256 MiB container.
- **Inside a day nothing is indexed by the global id.**
  - Day columns are addressed by (frame, side, strike position).
  - Yet every quote check builds a text `Key` and hashes it into the 1.2M-entry map (`view.rs:334-351`, `sim/quote.rs:224`, `:365`).
- **The registry's own cost to a run, measured.** The same headless per-second run (straddle-jump, NIFTY, 9 days) on the VPS:
  - with the full 1.19M-key registry: 86.8 s and 87.0 s, peak RSS 1,252 MiB;
  - with an archive-only one of 17,231 keys: 66.0 s and 59.7 s, peak RSS about 300 MiB.
  - The results were identical. So the registry adds about 38% of the time and about 0.95 GiB to every run.
  - The other roughly 7 s a day is the run's own work. That is profiled for the next round, not this one.
- **The data:** 2,430 underlying names, the longest 10 bytes; strikes 100 to 9,530,000 paise; expiries 2018-10-11 to 2030-12-31; at most about 25k contracts on any date. All 1,192,720 keys are distinct when packed as below.
- **The disk:** a per-second chain day (12 to 25 MB) streams at about 160 MB/s with one read in flight. Small candle files are seek-bound: 73 files/s with one read in flight, 128 with 16.

## The vocabulary (fixed: use these names)

| name | what | where |
|---|---|---|
| `InstrumentKey` | The identity. `#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]`, 24 bytes or less (a test pins its size). Fields in this order, so the derived `Ord` is the sort everywhere: `kind: Kind`, `exchange: Exchange`, `name: Symbol`, `expiry: u16` (days since 1970-01-01, 0 for none), `strike_paise: u32` (0 for none), `side: OptionSide`. | `crates/ssp-core/src/instrument/key.rs` (new module `instrument`) |
| `Kind` | `Idx`, `Eq`, `Fut`, `Opt`, `Sfut`, `Sopt`, in that order (`Ord`). India VIX is `Idx` named `INDIAVIX`. | same |
| `Exchange` | `Nse`, `Bse`, `Nfo`, `Bfo`. | same |
| `OptionSide` | `None`, `Ce`, `Pe`. | same |
| `Symbol` | The underlying or tradingsymbol inline: `[u8; 15]`, zero-padded, so the key is 24 bytes and the padding sorts shorter names first, as text does. Any non-empty UTF-8 of at most 15 bytes without `:` or NUL (SID-10). Over 15 bytes is refused as `key_out_of_range`. | `instrument/symbol.rs` |
| text form | `InstrumentKey::parse(&str) -> Result<InstrumentKey, KeyError>` and `Display`, exactly SID-3 as amended by SID-9 and SID-10: `IDX:NSE:NIFTY`, `IDX:NSE:INDIAVIX`, `EQ:NSE:M&M`, `FUT:NFO:NIFTY:2026-11-27`, `OPT:NFO:NIFTY:2026-11-03:2420000:CE`, `SFUT:BFO:<sym>:<expiry>`, `SOPT:NFO:M&M:2026-12-29:350000:CE`. `parse(display(k)) == k` for every key. | `instrument/text.rs` |
| `KeyError` | `key_unknown_kind` (a unit variant: the API names the bad text through `key_refused`, T7), `key_malformed` and `key_out_of_range` (each names the field), and `key_kind_mismatch` (the classifier says `OPT`/`FUT` is not an index, or `SOPT`/`SFUT` is one; it names the symbol and the kind given). **One digit rule:** an all-digits text is `key_malformed`, saying a key, not a numeric id, is wanted; `parse` checks it before the kind, and the feed and the app use this rule alone. Parsing is syntax only; `key_kind_mismatch` is raised where a key meets the classifier: an API request, a day's key table. | `instrument/error.rs` |
| `DayKeys` | One source-day's ordered contract table, where a day needs numbers (the replay store). Slot `i` is `keys[i]`; slot order is the axis order. | `instrument/day_keys.rs` |
| scan record | One row per source-day in the new table `source_days`. It replaces "registered" wherever registration gated (see T6). | migration `00NN_source_days.sql`, `crates/ssp-core/src/scan/` |
| `market_scan` | The job kind that replaces `registry_check`. | `crates/ssp-app/src/jobs/market_scan.rs` |
| `key` | The stored column (Utf8) and the API field replacing `security_id`. Query parameters are `?key=`, percent-encoded, never a path segment. Several keys are the parameter repeated (`?key=…&key=…`), never a comma list: SID-10 lets a symbol hold any character but `:`. | everywhere |
| `ssp_schema` 2 | The new version of every **run** file. Run readers accept 2 only. The kept market tables stay at `ssp_schema` 1 (`MARKET_SCHEMA`, set per table) and stay readable. There is no `instruments.json`: everything it held is read from the keys, `SFUT:BFO` naming a stock future charged on BSE. | `results/mod.rs`, `worker/.../inputs.py` |
| store `v2` | The replay store's new folder and format: `keys.bin` per day replaces `securities.bin`, `grid.bin` holds slots, the manifest's version is 2. The previous release refuses it. | `crates/ssp-core/src/store/` |

**Out of the design** (decided; don't add them back):
- any symbol table, interner or code for names;
- any global key table in any process;
- LMDB/heed, roaring, rkyv or moka;
- a period where the API takes both numeric ids and keys.

## The tasks, in order

One commit per task, but T6, which is three (T6a to T6c). The workspace's tests pass at every commit (rule 16). Each new test is first seen failing on its assertion: say how in the commit body.

| # | Task | File | Depends on |
|---|---|---|---|
| T1 | Golden outputs from today's engine, ids mapped to keys | [t01-goldens.md](t01-goldens.md) | — |
| T2 | `InstrumentKey`, its text form and its errors | [t02-instrument-key.md](t02-instrument-key.md) | — |
| T3 | The engine quotes and carries keys. One temporary stamp in `registry/bridge.rs` turns a key into the stored `u32` until T4, so no stored byte changes yet | [t03-engine-keys.md](t03-engine-keys.md) | T2 |
| T4 | Fills, trades, events and views store `key`; run files at `ssp_schema` 2; the worker; the bridge and every registry read in run code removed | [t04-results-keys.md](t04-results-keys.md) | T3 |
| T5 | Replay store v2 with per-day key tables and each matrix key's lot | [t05-store-v2.md](t05-store-v2.md) | T3 (built after T4) |
| T6 | Scan records, the `market_scan` job and `check scan` (which replaces `check register` in T6a); the catalogue, gates, admin and `check run`'s catalogue without the registry; candle folders named with `_` or `-` (SID-10). Three commits, T6a to T6c. `market_scan` still registers (`still_register`) until T9, for the readers T7 moves | [t06-scan-records.md](t06-scan-records.md) | T4, T5 |
| T7 | The shared core feed by key: `ssp-feed` and the app's market-data routes that run on it, and the replay series' name its tests pair with them | [t07-feed.md](t07-feed.md) | T5, T6 |
| T8 | The rest of the app's API (results, replays and the replay's candle chain, the book's JSON, admin) and the dashboard by key; the journeys and the test stack's candle check | [t08-api-ui.md](t08-api-ui.md) | T4, T6, T7 |
| T9 | The fresh start (REL-5), and the registry's code deleted, `still_register` with it | [t09-fresh-start.md](t09-fresh-start.md) | T4 to T8 |
| T10 | Memory: next-day reads for every source, the allocator option, memory figures, heap ceilings | [t10-memory.md](t10-memory.md) | T9 |
| T11 | The docs | [t11-docs.md](t11-docs.md) | all |

T1 comes first and must not change any non-test code. The registry module is deleted only in T9, when nothing reads it.

## Acceptance for the whole milestone

1. **Golden equality** (T1). On every fixture run, every fill, trade, charge, slippage, event and P&L figure equals the golden.
   - Ids are mapped to keys, and outputs are compared in their defined order.
   - `lot_disagreement` events are listed apart (T3, KQ9).
   - **Intended differences from the release before,** so the local session's figure-by-figure comparison on the VPS is not misread:
     - a BSE stock future in a per-second run's adjustments is charged on BSE, read from its `SFUT:BFO` key (T4 step 6, §9 Q28);
     - candle days the SID-7 gates left out now trade (T4 step 4);
     - SID-10's four stocks' options now run on candles (T6c);
     - a refused candle file now leaves its day out, `refused_candle_file` (T6 step 6);
     - `lot_disagreement` events change on candle and store days: they are read from the day's own matrix header, and a day with no header lot reports none (T3 step 8, T5).
2. **No global key table.** No process loads a list of every contract. A test reads `registry.v1.log` nowhere. `crates/ssp-core/src/registry/` is gone.
3. **`market_scan` opens no candle day file but one 1MIN EQUITY header per new date** (built in T6, proven in T9). That header is the only place a day's stocks are listed. **The operator approved this read on 2026-12-16:** one 1MIN EQUITY header per new date, about 2,227 on a first scan, then one a day. So SID-8's accept line "the candle header pass is gone" reads as "registration's decode of every candle file is gone". The test is T9's, because T6's `still_register` decodes every candle file until T9 deletes it. It has no `unsafe` (the workspace denies it):
   - copy the candle fixtures and make every other file unreadable (mode 000);
   - the scan and the catalogue build must succeed with the same answers as over the readable copy.
   A run or a replay may still read the headers of its own days (`catalogue/candles.rs`, `candle_stocks.rs`). That is bounded by the run and is not the catalogue build.
4. **A position held overnight keeps its identity:** a BTST and a positional fixture run equal their goldens.
5. **Keys round-trip:** every fixture key, and the four SID-10 symbols, parse and print back to the same text; a 16-byte name, an empty name and a name with `:` are refused by name.
6. **The previous release refuses this one's files:**
   - store v2 and `ssp_schema` 2 are refused by name;
   - a test builds a v1 reader's check against a v2 day and sees it refuse.
7. **The fresh start** (T9) removes exactly REL-5's list and keeps the rest. A test seeds both and checks each table.
8. **Memory** (T10). The app's peak memory after a scan and catalogue build over the candle fixtures stays within a fixed ceiling that doesn't grow with the number of contracts the archive holds. It is measured with no `unsafe`, by spawning the real binary and reading its `VmHWM`, as T7 does for the feed. T10 proves "doesn't grow" by adding fixture contracts.
9. **Gates:** `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, the worker's `ruff` and `pytest`, `npm run typecheck` and Vitest all pass in the cloud. The journeys and the release scripts run locally.

**What the local session checks after the push:**
- the whole local CI, every Playwright journey included;
- on the VPS: the same documents and days on the old image (1787) and the new one, with fills, trades and P&L compared figure by figure;
- the app's idle and peak memory, and `ssp-feed` inside 256 MiB;
- a per-second day's speed against 1787;
- the fresh start on the test stack's copy of the data, then the live deploy.

## Rules for this round

- Every rule of this board's README holds. In short:
  - no comments in source;
  - files under 400 lines;
  - no `#[allow]`;
  - unknown stays unknown;
  - no invented defaults;
  - tests first, each seen failing;
  - never edit `docs/records/` or this folder.
- **A test this plan does not list:** if a change breaks an existing test this plan doesn't list, update that test in the same commit to the plan's intent, never weakening what it checks (rule 12), and list it in the report. If a test can only be kept by keeping registry code longer, keep that code until T9 and say so.
- **One push, at the end.** Commit task by task, then push `claude/strategy-space-work` once, when T1 to T11 are done and your checks pass. If you are about to run out of usage or context first, push what you have and say exactly where you stopped.
- Rebase onto `origin/main` before the push.
- **A question you meet goes in your report,** with the choice you made meanwhile. Never decide an operator's question in code: market behaviour, what users see, keys' spelling.
- **Answers to your questions of 2026-12-15 (KQ0 to KQ30) are folded into these files.** Where an answer and a file differ, the file wins.

## The report (one message, with the push)

- the branch and its tip;
- each task's commit, its tests and how each was seen failing;
- the checks you ran, with their numbers;
- the golden comparison's result per fixture run;
- anything not done, and why;
- your questions.

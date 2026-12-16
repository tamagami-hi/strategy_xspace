# T8: the app's API and the dashboard by key; the journeys

**Task:** E9 T8. **Who:** the cloud. **Depends on:** T4 (fills, trades and events carry `key`; the manual book keys its legs), T6 (the gates' `scan_unread` and `awaiting_scan`, the `market_scan` kind, the admin page "Archive and scans"), T7 (the app's market-data routes by key, `ApiError::key_refused`, and the replay series' name by key).

Read the README's vocabulary first and use its names. Every line cited here is at `ec13969`. Where T3 to T7 already moved a line to keys, the step is a check that it did, not a second change.

## What exists

**The market-data routes are T7's** (`crates/ssp-app/src/http/market_data.rs`, `http/market_series.rs`, `http.rs:370-376`). After T7:
- `GET /api/v1/market/instruments` answers a listing (`underlying`, and `date` or `expiry`; `kind` matching each kind exactly; a key as the cursor) and a `?key=` lookup; the path route `/instruments/{security_id}` is gone;
- `series` and `bars` take `?key=`, and each chain side names its `key`;
- a text that is no key is refused through `ApiError::key_refused`.

T8 uses them from the dashboard. It does not change them, and their Rust tests are T7's.

**Other JSON that carries the id:**
- the results rows: `http/rows.rs:40` (fill), `:78` (trade), `:166` (event);
- the replay stream: `replay/attached.rs:122` (position), `:134` (fill), `:148` (event), `:165` (closed). The file is 401 lines;
- the manual book: `replay/book_view.rs:35` (leg), `:149` (order filled), `:171` (positions), `:187` (closed);
- a candle chain side: `replay/candle_series.rs:123` (`"security_id": null`);
- a replay series: `http/replays/iv.rs:75-104` (`option_id`, `named` → `answer["security_id"]`), called from `http/replays.rs:212-222` with `state.catalogues.registry()`. T7 names it by key (T7 step 8), because the replay tests that pair it with T7's routes break otherwise;
- slippage: `ssp-core/src/metrics/slippage.rs:79` `WorstFill.security_id`, serialised by serde.

**The manual book:** T4 keys it (T4 step 8): `Leg.key` and `Order.key`, `Manual::key_of`, no registry, no id-0 path, margin by key, and every refusal as today (`not_in_day` among them). The book's `instrument` JSON (`book_view.rs` `instrument_view`) still names `kind`, `expiry` and `strike_paise` only.

**The dashboard** (`ui/src`):
- types: `api/types.ts:295` (`TradeRow`), `:374` (`EventRow`); `api/types/book.ts:3-7` (`BookInstrument`: kind, expiry, strike), `:18`, `:75`; `api/types/market.ts:16` (`ChainSide`, never read); `api/types/replay.ts:68`, `:76`, `:126`, `:137`, `:180-189` (`Instrument`; `kind` at `:182` is `'IDX'|'EQ'|'FUT'|'OPT'`); `api/types/slippage.ts:37`;
- queries: `api/queries/replay.ts:24-30` (`SeriesAsked.security`), `:36-46` (`useInstruments(search, date)`, no underlying), `:105-109` (`readSeries`, `?security_id=`), `:114-134` (`securitiesOf`, `useFutures`, `readIndiaVix`), `:137-148` (`instrumentQuery`, `useInstrument` → `/market/instruments/${id}`);
- names: `replay/useInstrumentsOf.ts:6-20` (`Map<number, Instrument>`, one request per id), `chain/InstrumentName.tsx:6-15` (one request per id), `format/instrument.ts:6-15` (`OPT`, `FUT`, `EQ`, else spot), `replay/instrumentLabel.ts:12`, `simulator/bookNames.ts`;
- keyed by id: `replay/ReplayViewer.tsx:29-32`, `:88`, `:99`; `replay/PositionList.tsx:82`, `:100-104`, `:118-123`; `replay/SidePanel.tsx:31`; `replay/rows.ts:10`, `:15`; `replay/timeline.ts:86`, `:90`, `:104`; `results/tradeFilters.ts:43`; `results/EventsTab.tsx:19`, `:61`; `results/slippage/SlippageTables.tsx:104`; `simulator/ChartsTab.tsx:23-26`;
- chart sources: `replay/charts/source.ts:67` (`sourceKey`), `:86`, `:106`; `SourcePicker.tsx:49-86` (`SecuritySearch`), `:97`, `:136-139`, `:191`; `ChartGrid.tsx:59`, `:72`, `:82`, `:133`, `:139`, `:144`; `paneLevels.ts:43`, `:76`; `useDaySeries.ts:13`; `daySeries.ts:13`, `:26`, `:71`; `useVolume.ts:9`; `usePaneIndicators.ts:52-62`.

**The journeys:** `ui/tests/e2e/readable.spec.ts:7` (`RAW`), `:44`; `minuteStamps.ts:28` (`named.security` and `?security_id=`); `fixtureApp.ts:22` (`REGISTERED`, read by `registeredNow` `:51` and `untilRegistered` `:60`) and `serve.sh:44-48` wait for a done `registry_check`; `admin.spec.ts:6`, `:15` and `menu.spec.ts:33` read "Registry and archive".

## What to build

### A. The server (`crates/ssp-app`)

1. **A key in JSON is always its text form** (T2's `Display`). Every field named `security_id` in an answer becomes `"key"`. It is `null` only where no contract exists: an event with no leg. A request naming several keys repeats the parameter (`?key=a&key=b`), never a comma list (README). No other app route filters instruments by kind; the dashboard asks the exact kind (B.5).
2. **A replay series' name** is T7's (T7 step 8): check that `named` writes `answer["key"]` and that `http/replays.rs:212-222` reads no `state.catalogues.registry()`.
3. **Rows and the stream.** `rows.rs:40`, `:78`, `:166`; `attached.rs:122`, `:134`, `:148`, `:165`; `book_view.rs:35`, `:149`, `:171`, `:187` write `"key"` (T4 made the rows' fields keys; check it). Move `position`, `fill`, `event`, `seeded` and `closed` (`attached.rs:119-170`) into a new `replay/stream_rows.rs`, so both files are under 400 lines (rule 14).
4. **A candle chain side.** `candle_series.rs:119-123` writes the side's key from the candle day's underlying, the chain's expiry, the strike and the side, the rule T7's `chain_view` uses.
5. **The book's instrument.** The book's `instrument` JSON (`book_view.rs` `instrument_view`) gains `"key"` and `"underlying"`. An import reads `kind`, `expiry` and `strike_paise` as now and builds the key through T4's `key_of`, so an export made before this release imports the same.

### B. The dashboard (`ui/src`)

1. **`format/key.ts` (new):** `parseKey(text: string): Instrument | null` reads the README's text form. It gives `key`, `kind`, `exchange`, `underlying`, `expiry`, `strike_paise`, `option_type`, and `first_date`/`last_date` `null`. A text that is not a key gives `null`, never the raw text.
2. **Types:** `Instrument` (`replay.ts:180-189`) loses `security_id`. `kind` is `'IDX'|'EQ'|'FUT'|'OPT'|'SFUT'|'SOPT'`. It gains `exchange`, and `first_date`/`last_date` become `string | null`. Every other `security_id` field above becomes `key: string` (`| null` for events). `ReplaySeriesReply.security_id` becomes `key?: string` and `DaySeries.security` becomes `key?: string`. `BookInstrument` (the answer's) gains `key` and `underlying`; `OrderAsked.instrument` keeps its own type `{kind, expiry, strike_paise?}`.
3. **Names with no request:** `instrumentName` (`format/instrument.ts`) names `SOPT` as `OPT` (`M&M 3,500 CE 2026-12-29`) and `SFUT` as `FUT` (`RELIANCE future 2026-12-31`). `shortName` (`instrumentLabel.ts:12`) treats `SOPT` as `OPT`. `InstrumentName` takes `{ instrumentKey: string | null }`, parses it and names it: no query, and an unreadable key reads "an unknown instrument". Replace `replay/useInstrumentsOf.ts` with `replay/instrumentsOf.ts`: `instrumentsOf(keys): ReadonlyMap<string, Instrument | null>`, pure, made in `ReplayViewer` with `useMemo` over the joined keys. Delete `instrumentQuery` and `useInstrument`.
4. **Keyed by key text:** every map, React key, `<option value>`, join and `sourceKey` listed under "What exists" keys by the key text: `sourceKey` gives `` `${kind} ${key}` ``, `holds` compares keys, the futures group's values are `` `future ${key}` ``, and `onShow` and `shown` carry a key.
5. **Queries** (T7's routes):
   - `readSeries({ key, … })` asks `/market/series?key=${encodeURIComponent(key)}&…`.
   - `useFutures(underlying, date, kind, enabled)` asks `kind=FUT` on an index day and `kind=SFUT` on a stock day: each kind matches exactly (T7), so a stock day asking `FUT` lists nothing. `futuresKindOf(session)` decides: `session.chain === null` is a stock day, the test `useDaySeries` already uses. `ChartGrid.tsx:139` and `simulator/UnderlyingFacts.tsx:91` pass it.
   - `readIndiaVix` keeps `underlying=INDIAVIX&kind=IDX&date`.
   - `useInstruments(underlying, search, date)` always sends `underlying` and `date`. `SecuritySearch` gains a text field "Underlying to search", filled with the replay's underlying (`SourcePicker`'s `underlying` prop), upper-cased and trimmed. It still asks once two letters are typed.

### C. The journeys (`ui/tests/e2e`) and the test stack's check (the cloud cannot run them)

1. `readable.spec.ts:7`: `RAW` also refuses raw key text, `\b(?:IDX|EQ|FUT|OPT|SFUT|SOPT):(?:NSE|BSE|NFO|BFO):`, and drops its `security_id|` alternative, which `[a-z]+_id\b` already matches, so acceptance 1's grep can pass. The message at `:44` says "a column of raw identifiers" and still refuses a `Security` column.
2. `minuteStamps.ts:28`: `named.key`, and `/api/v1/market/series?key=${encodeURIComponent(named.key)}&date=…&fields=ltp,volume`.
3. **The start waits wait for `market_scan`,** which T6 queues at start (`lib.rs:238-242`) as `registry_check` was:
   - `fixtureApp.ts:22`: `select count(*) from jobs where kind = 'market_scan' and status = 'done'`. Rename `REGISTERED`, `registeredNow` and `untilRegistered` to `SCANNED`, `scannedNow` and `untilScanned`, and say "was not scanned" in their error.
   - `serve.sh:44-48`: the same SQL for `market_scan`, the variable `registered` renamed `scanned`.
4. `admin.spec.ts:6`, `:15` and `menu.spec.ts:33` read T6's title, "Archive and scans", in the menu and the page's heading.
5. **The test stack's check** `tools/teststack/candle_replay.py:236-239` ("no side has a security id") moves to `key`: it checks that every side of the candle chain names its key (A.4), with its words to match. The local session runs it.

## Tests

**Rust** (`tests/integration/app/`, `tests/unit/app/`):
1. T7's `market_data.rs`, `market_series.rs` and `route_table.rs` tests pass unchanged: the check that the routes the dashboard calls answer as T7 defined them. T8 adds none for those routes.
2. The app's JSON tests T4 moved to `key` (T4's "Tests": `results.rs`, `replays/{attached,closed,not_applied,book_candles,as_a_run,stock_strategy,hybrid_days,candles_strategy}.rs`, `tests/unit/app/http/{cancelled,positions}.rs` and `tests/unit/app/replay/{book,book_view,book_charges,manual}.rs`) and T7's (`replays/{iv,series,leg_rows,stocks,straddle_vwap}.rs`) pass unchanged: T8 only checks them. T8 changes the candle replay's: `replays/candles_series.rs:38`, `:51` (a series' name, T7 step 8), `:74` and `tests/unit/app/replay/candle_series.rs:171` (a candle chain side's, A.4) read `key` where they read `security_id`.
3. `tests/unit/app/replay/book_view.rs`: `the_book_s_instrument_names_its_key_and_underlying`, and an export made before this release imports to the same legs. **Control:** at HEAD the instrument has neither.
4. `replays/series.rs`' tests of the series' name are T7's (T7 test 10); they pass unchanged.

**Vitest** (`ui/tests/`):
1. `format/key.test.ts` (new): the README's example keys parse into their fields, with `SFUT:BFO:RELIANCE:2026-12-31` for its `SFUT` one. `72`, `''`, `BOND:NSE:X` and `OPT:NFO:NIFTY:2026-11-03:abc:CE` each give `null` (`72` is the text the server refuses as `key_malformed`, T2's one digit rule). **Control:** a parser that keeps `security_id`, or returns the raw text, fails it.
2. `format/instrument.test.ts`: `SOPT` and `SFUT` are named like `OPT` and `FUT`. **Control:** at HEAD `SOPT` reads "… spot".
3. `replay/ReplayPage.test.tsx:110`: no request to `/api/v1/market/instruments` names a position (it asserted one). `replay/ReplayEdges.test.tsx:125`: an unreadable key reads "an unknown instrument" (it tested a failed instrument read). `results/EventsTab.test.tsx:41` and `results/SlippageSection.test.tsx:26`: the name comes from the key with no instrument route in the fetch double.
4. `replay/charts/SourcePicker.test.tsx:13` and `replay/ReplaySources.test.tsx:13`: the search asks `/api/v1/market/instruments?underlying=NIFTY&date=…&q=…&limit=20`. The Underlying field starts at the replay's underlying, and the select's values are key text.
5. `replay/page.tsx:75`: futures are asked with `kind=FUT`. A new case in `ReplaySources.test.tsx`: a stock day asks `kind=SFUT`. **Control:** a stock day asking `FUT`.
6. `replay/PositionList.test.tsx`: two legs on one strike with different keys stay two rows with their own names.
7. Fixtures and the other files that name ids: `replay/fixtures.ts` (`:29`, `:45`, `:55-56`, `:81`, `:91`, `:95`, `:101`, `:114`), `results/fixtures.ts` (`:68`, `:118`, `:255`), `simulator/page.tsx` (`:22`, `:55`, `:94`), `replay/page.tsx:96` (the per-id routes go), `chain/{ChainTable,OptionChainPanel}.test.tsx`, `chain/maxPain.test.ts`, `results/TradesTab.test.tsx`, `replay/{timeline,Transport}.test.*`, `replay/{ReplayLayouts,ReplayDay,ReplayCandleCharts,ChainPanel,ReplayRefused}.test.tsx`, `replay/charts/{Indicators,ServedVwap,strategyLayers}.test.tsx`, `replay/charts/{boxes,vwapReason}.test.ts`, `simulator/SimulatorChain.test.tsx`, `simulator/payoff.ts`, `pages/admin/AdminJobsPage.test.tsx:45`.

**Journeys** (the local session runs them):
- `readable.spec.ts`: every admin and plain user page, a run, a sweep, their analyses and a replay with a strategy show no UUID, `*_id`, JSON or raw key text, and no `Security` column.
- `atmVwap.spec.ts` and `straddleVwap.spec.ts` (through `minuteStamps.ts` and `fixtureApp.ts`): the straddle VWAP line at each minute equals the VWAP worked from each leg's per-second LTP and volume, now read by key.
- Every journey starts through `serve.sh` and `fixtureApp.ts`, which now wait for a done `market_scan`.
- `readsOnce.spec.ts` should see fewer reads (no per-instrument read); its "read once" and "under the burst" checks need no change.
- `admin.spec.ts` and `menu.spec.ts` assert "Archive and scans" in the menu and the heading.

## Acceptance

1. `grep -rn "security_id\|securityId" crates/ssp-app/src ui/src ui/tests tests/integration/app tests/unit/app tools/teststack` finds nothing.
2. `grep -rn "market/instruments/" crates ui tests` finds nothing.
3. Every key in every answer is its text form, and `InstrumentKey::parse` of it gives the key back.
4. The dashboard sends no request to name an instrument. Names come from `parseKey`, and an unreadable key reads "an unknown instrument". A stock day asks its futures with `kind=SFUT`.
5. `grep -rn "registry_check\|Registry and archive" ui/tests/e2e` finds nothing.
6. `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings`, `npm run typecheck` and `npm test` pass. The report lists the journeys changed above as not run.

## Out of scope

- `ssp-feed`, the shared core feed and the app's market-data routes, with their Rust tests (T7).
- The scan, the gates' error names, the job's words on the Jobs page and the admin market page (T6).
- The manual book's keys and refusals (T4).
- The fresh start, and deleting the registry and its admin machinery (T9).
- Every document: `http-api.md`, `dashboard.md`, the manuals (T11).

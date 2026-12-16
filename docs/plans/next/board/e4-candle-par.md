# E4: candle data on a par with seconds

**Milestone:** E4, group market_data, in tally's ledger. **Who:** cloud for T1, T2, T3 and T5, plus T4's docs. Local for T4's records and the real-data checks.

**Changed by [the answers of 2026-12-13](../../../engine/reports/2026-12-13/answers.md):** T2, T3, T5 and T6 landed in round 3. New: T7, ids follow the candles (SID-6, SID-7, rows 169 to 172), and T8, the market fixes F1 to F7: the README's rows 28 and 33.

**Background:** since D73, a replay opens a FYERS 1-minute candle day with `source: "candles"`:
- the open is in `crates/ssp-app/src/http/replays/candle_open.rs`;
- the day is `ssp_core::candles::replay_day::CandleReplayDay`;
- its lines are in `crates/ssp-app/src/replay/candle_series.rs`.

The candle files and their reader rules are in `docs/market_data/next/candles-plan.md`. The fixtures are in `tests/fixtures/candles/`.

**The decisions** (the operator, 2026-12-11):
- **ANA-38 (Q-97):** on a candle day the replay draws the VWAP and IV lines too, worked from the minute bars. VWAP uses Spike's formula over minute volume, and IV is Black-76 at each close. Each line is labelled as worked from minutes.
- **SRC-13 (Q-96):** the candle days have the same catalogue as the per-second days. The replay picker lists the same underlyings for both, with a choice of seconds or minutes data.
- **SID-4 (Q-95):** security ids cover every kind of data, per-second and FYERS minute candles alike. An instrument seen only in the candle files gets an id, and the same contract has one id whatever its timeframe. The registry is appended to as SID-3 says, readable by the previous release (rule 9).
- **UI-16:** the home page's data calendar shows the stored FYERS 1-minute coverage beside the per-second days, each marked with its own symbol, so a day reads as seconds, minutes, both or neither.

## T1: VWAP and IV on a candle day

**Landed** as `be59a57` in round 2: the server answers the straddle and ATM straddle VWAP and the three IV lines on a candle day, each with `"worked_from": "minutes"`, and the UI offers them. **T6** is the rest: the CE, PE, future and stock VWAP, which the UI still refuses on a candle day. For the future, the chart's source picker offers it on a candle day once E3 T9's reader opens the day's `1MIN/FUTURES` file (answer 6 in the README).

**What:** a candle day draws every VWAP line a per-second day draws, and the IV lines, worked from the minute bars and labelled as worked from minutes. UI-9 lists those VWAP lines: a CE, a PE, a future, a stock, a straddle and the ATM straddle.
- **The server:** `GET /api/v1/replays/{id}/series` answers `straddle_vwap`, `atm_straddle_vwap` and the IV series (`atm_iv`, `ce_iv`, `pe_iv`) on a candle day.
- **The UI:** today it refuses every VWAP on a candle day (`ui/src/replay/charts/usePaneIndicators.ts:63`, `vwapUnavailable`, `NOT_ON_CANDLES` "VWAP is not drawn on a candle day (Q-97)"). Lift that refusal, so the CE's, PE's, future's and stock's VWAP are worked from the minute bars' volume (`minuteVwap.ts`, `useVolume.ts`). A candle bar's volume is the minute's traded volume, so it is the weight directly.

Q-97 is answered by ANA-38, so both refusals that cite it go.

**Where:**
- `candle_series.rs:14-21`: `NOT_DRAWN_ON_CANDLES` refuses these five with "not drawn on a candle day (Q-97)". Lift that refusal.
- `ui/src/replay/charts/usePaneIndicators.ts:15` and `:63`: the UI's refusal of every VWAP on a candle day. Lift it.

**VWAP (UI-9's formula, which is Spike's):**
- Each minute's price is its close; a straddle's is CE plus PE at the minute's close, where both are priced.
- Its weight is that minute's traded volume; for a straddle, the smaller of its CE's and its PE's.
- VWAP = Σ price × weight / Σ weight over the completed minutes. It stays unknown until the weight is positive, and a minute of zero weight leaves it as it was.
- On the ATM straddle, one running total follows the strike that is ATM at each minute's close, carried across strike changes.
- A minute's VWAP is stamped when the minute completes; a candle is visible from its close (rule 6).
- Reuse the per-second VWAP code (find it with `grep -rn "atm_straddle_vwap" crates/ssp-app/src/replay`) where the formula is the same, rather than writing it twice (rule 17).

**IV:** Black-76 at each close (`crates/ssp-core/src/greeks.rs`, `implied_volatility`), at the repo rate in force. A close with no price, or IV that doesn't solve, is unknown with its cause. The registry's minute rows already work a candle IV (`crates/ssp-core/src/registry/minutes.rs:187`, `candle_iv`), so check whether that serves.

**Tests first:**
1. A candle fixture day's straddle VWAP equals a figure worked by hand from its minute bars (control: before, the series answers 400 with the Q-97 refusal).
2. The ATM straddle VWAP carries its total across a strike change.
3. An IV point equals Black-76 at that close, worked in the test.
4. The answer says it was worked from minutes.
5. Vitest: a CE chart on a candle day draws its VWAP from the minute volumes (control: before, the "not drawn on a candle day (Q-97)" notice).
5. A per-second day's lines are unchanged.

## T2: seconds or minutes, in one catalogue

**Stocks (answer 8 in the README):** a stock's minute days are the `EQUITY/NSE` days whose header lists it, plus its own `CHAIN/` and `FUTURES/` folders if it trades F&O. Read each EQUITY day's header once and keep the stocks it lists. A day not yet read is unknown for a stock, never absent.

**What:** one catalogue for both sources. The replay's picker (and the simulator's, E3 T4) lists the same underlyings and offers **Seconds** or **Minutes** for a day either source holds. A day only one source holds offers that one.

**Where:**
- The catalogues: `GET /api/v1/market/underlyings`, `GET /api/v1/market/days` and `GET /api/v1/market/candle-days` (`crates/ssp-app/src/http.rs:315-316`; handlers in `market_data.rs` and `candle_days.rs`).
- The candle catalogue: `ssp_core::catalogue::candles`, used by `crates/ssp-app/src/catalogue.rs:60`.
- The replay picker is in `ui/src/replay/` (find it with `grep -rln "candle-days\|useCandleDays" ui/src`).

**Tests first:**
1. Rust: the catalogue lists an underlying that has candle days only, and a day both sources hold names both.
2. Vitest: a day both sources hold opens as seconds or minutes, as chosen. A day only one holds offers only that one.
3. A journey opens the same day both ways.

## T3: security ids for candle instruments

**Replaced by E9** (SID-8, 2026-12-15): the global registry, and with it this task's candle ids, is retired; candle files are never opened to build the catalogue. Kept here as the record of what landed (`93dc745`, `e98b159`). Build nothing from it.

**What:** registering a candle day appends ids for instruments only the candle files hold, under `docs/market_data/next/security-id-plan.md` §2's keys. One contract then has one id whatever its timeframe.

The rules that bind it:
- The registry (`registry.v1.log`, CRC-32C records, `crates/ssp-core/src/registry/`: `register.rs`, `writer.rs`, `log.rs`, `key.rs`, `rebuild.rs`) is only appended to (SID-3).
- The previous release must still read it (rule 9).
- The rebuild check must reproduce it.

**Where:** find how candle instruments are named today (`ssp-core/src/candles/`, and how the candle replay finds an instrument), and where registration runs after each close (`registry_check`). Golden registries are in `tests/fixtures/registry/`. Add a golden copy for a candle-only instrument.

**Tests first:**
1. A contract in both sources has one id.
2. A contract only in the candle files gets the next id, under §2's key.
3. The previous release's reader reads the appended registry (model it on the existing rule-9 tests for the registry).
4. The rebuild check reproduces the log byte for byte.


## T5: the calendar shows minutes and seconds

**What:** the home page's data calendar (D45) also reads the stored FYERS 1-minute coverage. Each day is marked with its own symbol for seconds and for minutes (both, one or neither), with a key. Desktop, in both themes.

**Where:**
- `ui/src/pages/home/DataCalendar.tsx`: it reads `useIndexDays` from `ui/src/api/queries/market` today, so per-second days only.
- `calendarDays.ts`, `CalendarLegend.tsx` (the key), `CalendarControls.tsx`, `ui/src/components/MonthTable`, `ui/src/styles/calendar.module.css`.
- The minutes coverage can come from `GET /api/v1/market/candle-days` (`candle_days.rs`). If that endpoint answers per underlying and range, reuse it. Otherwise extend it, and never list the whole candle root on every read.
- The symbols must read in both themes, and each must also be named in text for screen readers.

**Tests first:**
1. Vitest: a day held only as minutes shows the minutes symbol, and a day held as both shows both (control: before, minutes are not shown).
2. The key names both symbols.
3. The page keeps still while both reads load.

## T4: close

**Cloud:** the docs, so that each line describes the code:
- `docs/plans/next/http-api.md`;
- `docs/plans/next/dashboard.md` (the picker and the calendar);
- `docs/market_data/next/security-id-plan.md` and `candles-plan.md`.

**Local:** the build log record and the checks record through tally. Then the deploy with E1 and E3.

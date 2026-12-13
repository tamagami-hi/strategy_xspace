# Every open question of the strategy build, for the operator (2026-12-13)

**What this is:** each question the cloud build of stages E1 to E5 left open, with what is built, where it lives, the choices and a recommendation, so each can be answered by its number without reading the cloud thread. The branch is `claude/strategy-space-work`, at `6d8526d` when this was written; `main` is `c99fe38`. Nothing here is decided: each row keeps its meanwhile until the operator answers, and every answer is entered through tally (`question_add` / the answer tools), not here.

**How to answer:** by number, for example "160: B", "165: A", "Q-116: yes, labelled derived". A short "as recommended" for a row takes the recommendation. A row answered with a new rule is best given its decision id (SIM-, SPEC-, SID-, PRJ-, UI-) in the answer.

The rows fall in five groups: E1 candle runs (160 to 165, Q-116, Q-119, Q-159), the simulator's alerts (166 to 168), security ids for candle instruments (169 to 172), the UI (173, 174), and two older rows still on tally's board (Q-117, Q-118).

---

## E1: every run kind on candles

### 160. E1 T3: what should "stock strategies on candles" cover?

- **Built:** nothing for T3. `crates/ssp-app/src/http/run_ohlc.rs` still refuses a stock strategy on candles ("a stock strategy (…) on candles …").
- **Context:** per second, a stock strategy trades the stock's equity and its futures (SIM-9, D22); the archive holds no stock options. On candles FYERS holds, per stock, `CHAIN/NSE/<SYMBOL>/` (its options, with its cash candle as the spot, BAR-7), `FUTURES/NSE/<SYMBOL>/`, and every stock's cash candles in one `EQUITY/NSE/<YYYY>/<date>` file. The 14 BSE-listed stock F&O underlyings have no option chain on candles (SRC-12). The security-id plan §2 has no key for a stock option (see 169 to 172: E4 T3 leaves stock CHAIN files out as `no_key`), so a stock-option fill would have no registry id.
- **Choices:**
  - **A.** Equity and stock futures on candles only, the same instruments a stock strategy trades per second; a stock-option leg is refused by name. Small, and matches per-second runs exactly.
  - **B.** A, plus stock options from `CHAIN/` (a new §2 key `OPT:NFO:<STOCK>:…`, its lot sizes, SRC-12's refusal for BSE stocks). Larger: a new key kind, the registry, the catalogue, and a stock-option strategy that has no per-second counterpart to compare against.
  - **C.** Leave T3 for after the live deploy.
- **Recommendation:** A now; B as its own task later if stock-option backtests are wanted. Q-119 (the floor) must be answered for whichever instruments A or B lets in.

### 161. E1 T5: how should the hybrid mode work?

- **Built:** nothing for T5. `crates/ssp-app/src/http/run_setup.rs` refuses `hybrid` ("a hybrid run waits on C1's later tasks").
- **The conflict:** the decision ENG-4 says hybrid is "signals on candles, stop-losses and targets watched every second", on a day that has both sources. The E1 board's T5 says something else: one range that runs **per second on days the archive holds and on candles before them**, each day naming its source. These are two different features.
- **Choices:**
  - **A.** T5 as the board says: a range spanning both sources, each day run on the finer source it has; positions carry across the boundary (E1 T4 has landed, so BTST and positional can). ENG-4 is replaced by this meaning.
  - **B.** ENG-4 as written: on a day with both sources, entries are judged on candle frames and exits watched every second. Needs a second clock in one run, and only applies to days both sources hold (about 2026 onward).
  - **C.** Both, as two modes with two names.
- **Recommendation:** A, recorded as a replacement of ENG-4. It is what lets one strategy run over 2018 to today in one run, which is E2's aim; B adds little that a per-second run on those days does not already give.

### 162. E1 T2: spike() and VWAP on 3m to 60m candles

- **Built:** at `bar_timeframe` other than `1m`, `spike()` is refused ("spike() counts one-minute candles, which a 5m ohlc run does not walk") and so are `vwap()` and `straddle_vwap()` ("a VWAP is worked from one-minute candles, which a 5m ohlc run does not walk"). Commit `13bbd53`.
- **Why:** spike() (D38, D56) counts one-minute samples, and SPEC-25's VWAP is worked from minute volume. A 5m run walks 5-minute bars, so neither is defined there.
- **Choices:**
  - **A.** Keep the refusal.
  - **B.** Work them on the run's own bars: a VWAP over 5-minute closes and volumes, a spike() whose window counts the run's bars. Simple, but numbers then differ from the 1m run's for the same expression.
  - **C.** Read the 1-minute files beside the coarser ones for these two only. Not possible on most coarse days, since FYERS keeps a coarser file only where no 1-minute file exists (Q-116).
- **Recommendation:** A until a strategy needs them; B if one does, with the basis label saying "worked from 5-minute candles".

### 163. E1 T2: 1d candles

- **Built:** `bar_timeframe: "1d"` is refused, naming that FYERS keeps 1d candles one file per instrument, which no run reads.
- **Choices:** **A.** keep refused; **B.** a daily run reading those files (one frame set per day; intraday rules such as a time entry make no sense there, so most builder features would be refused).
- **Recommendation:** A. A daily strategy is not in any plan yet.

### 164. E1 T2: bars of 3m to 60m start on a 09:15 grid

- **Built:** a coarser bar is expected to start on the N-minute grid from 09:15 IST, and a file with a candle off that grid is refused, naming the file. Frames are a quarter of the bar apart (a 5m bar: s+75, 150, 225, 300).
- **Question:** is 09:15 the right anchor for every timeframe FYERS writes (it is for NSE's session; a 60m bar would run 09:15 to 10:15, and the day's last bar 15:15 to 15:30 is short)? Should a short last bar be accepted?
- **Recommendation:** keep 09:15 (BAR-3's anchor) and accept a short last bar only if the real 30m and 60m files show one. The local session can check one real `30MIN/` and `60MIN/` file on `beonedge` before answering.

### 165. E1 T4: the expiry settlement price on candles

- **Built:** commit `6ccbe0c`. A held option settles at expiry on SIM-7's proxy, worked over the candle frames inside 15:00 to 15:30, so 120 frames (each minute's open, two extremes and close), rounded to the nearest paisa and flagged approximate. The settlement event's captured count is then 120 frames against an expected 1,800 seconds.
- **Choices:**
  - **A.** As built: the mean of all frames in the window.
  - **B.** The mean of the 30 one-minute closes only (one sample per minute, nearer to NSE's method of averaging the last 30 minutes).
  - **C.** As A or B, and the captured/expected count names frames or minutes rather than comparing them to 1,800 seconds.
- **Recommendation:** B with C. The highs and lows are not prices the index sat at for a minute, so including them biases the mean.

### Q-116. E1 T2: may a coarser run build its bars from 1-minute candles?

- **Context:** FYERS keeps a coarser timeframe only for the time before the finer one's first candle, so `5MIN/` holds a day only where `1MIN/` does not, and recent years exist only as `1MIN/`. A 5m run over recent years therefore finds no 5-minute files.
- **Meanwhile (built):** a day without the asked timeframe's own file is left out and named in the run's days-left-out list; nothing is resampled.
- **Choices:** **A.** keep it; **B.** build N-minute bars from 1-minute candles on those days, labelled derived (as BAR-3 labels bars derived from seconds), aligned to 09:15.
- **Recommendation:** B. Without it a 5m run can never reach 2026. Resampling minute candles into 5-minute bars is exact for open, high, low, close and volume when every minute is there; a bar with a missing minute is flagged partial, never hidden (as BAR-3 does).

### Q-119. E1 T3: the minimum price on candles for stock options, stock futures and index futures

- **Context:** SIM-23 floors a candle sale of an index option at 5 paise. No minimum is recorded for other contracts.
- **Meanwhile (built):** no floor for them; a candle sale fills at the price less the slippage.
- **Choices:** **A.** each contract's exchange tick, read from the contract data where it holds one; **B.** no floor; **C.** a floor only for options.
- **Recommendation:** A, and unknown where the data gives no tick (rule 7). It only matters once 160 lets these instruments in.

### Q-159. E2 T10: bar() and vwap(bar(…)) in an ohlc run

- **Context:** E2 T10 (`4751ce4`, SPEC-25) made `vwap()` and `straddle_vwap()` work on candles. `vwap(bar(…))` now compiles on candles but is still refused when the run is created, because every `bar()` is refused in an ohlc run (`E_SERIES_FOR_MODE`).
- **Choices:**
  - **A.** Keep `bar()` refused on candles: on candles the run's own series already are bars.
  - **B.** Allow `bar()` whose timeframe is a whole number of the run's bars (a 5m bar in a 1m run), built from the candles and seen from its closing frame.
- **Recommendation:** B if the three strategies written once for both data types (E2 T3) read `bar()`, since they must then run on candles too; it reuses the derived-bar code. Otherwise A.

---

## E3 T7: the simulator's alerts

Built in commit `f24ee10`: target, stop-loss, delta and underlying alerts on the manual book, checked on the server at every second the replay passes (`crates/ssp-app/src/replay/session/alerts.rs`), each firing once and listed in Activity; routes `GET`/`POST /api/v1/replays/{id}/alerts` and `PUT`/`DELETE …/alerts/{alert}`.

### 166. Does a forward seek fire the alerts whose seconds it passes?

- **Built:** yes. A seek or step forward checks every second it passes, so the result does not depend on how the user moved the clock.
- **Choices:** **A.** as built; **B.** a seek jumps without firing, and only play and step fire.
- **Recommendation:** A, so an alert means the same at any speed, which PRJ-14 asks for.

### 167. Do alerts go in the book's export file?

- **Built:** no. They live in the replay session; an import keeps the alerts already set. The export format is unchanged, so the previous release still reads it.
- **Choices:** **A.** as built; **B.** add them to the export as an optional member the previous release ignores.
- **Recommendation:** A for now; B if a saved book should carry its alerts.

### 168. Which way does an alert cross?

- **Built:** a delta or underlying alert's direction is fixed when it is set or edited (above or below the current value), or at the first known value off the level. A seek back sets the direction again for alerts that have not fired.
- **Choices:** **A.** as built; **B.** the user picks "crosses above" or "crosses below" when adding it.
- **Recommendation:** B. It removes the ambiguity when the value sits on the level, and the page already has an Add form.

A related cost, kept as built unless the operator says otherwise: on a chain day a delta alert needs bid and ask, which the replay does not hold, so setting or editing one reads that day's quotes from the archive once and keeps them for the session's life.

---

## E4 T3: security ids for candle instruments (SID-4)

Built in commit `8558990`: `register_candles` (`crates/ssp-core/src/registry/candles.rs`, keys in `candle_keys.rs`) appends ids for instruments only the candle files hold. A contract keeps one id across both sources and every timeframe; the record and key formats are unchanged; a fourth golden `tests/fixtures/registry/registry.v1.candles.log` proves the previous release reads it.

### 169. The registry's size once years of candles are registered

- **Context:** registering 2018 to today's candle files adds a day record per file, hundreds of thousands of records. `ssp-feed` re-reads the whole log every minute. Neither the first catch-up's time nor the log's size has been measured.
- **Choices:** **A.** measure on the test stack first (one `ssp-app check register --candles` over the real root, its time, peak memory and log size), then decide; **B.** register only candle instruments the archive lacks and skip day records for candle files; **C.** register candles only from a start date.
- **Recommendation:** A before the live deploy. If the log grows past a few tens of MiB, have the feed re-read only the appended tail.

### 170. When new candle files get their ids

- **Built:** candle files are registered when `registry_check` runs (at start, and after an archive change). New candle files alone do not queue it.
- **Choices:** **A.** as built; **B.** also run it when the candle root changes (a daily check after FYERS's download).
- **Recommendation:** B, as a daily job after the candle download; cheap once the catch-up is done.

### 171. A rollback past this release

- **Built:** the previous release reads the log and appends to it, but its rebuild check knows no candle source and stops at the first candle batch, so it reports `reproduced: false` (and `ssp-app check register` exits refused) until the newer release is back. Documented in security-id-plan, tested on the golden.
- **Question:** is that acceptable for a rollback, or must the previous release's rebuild check skip candle batches?
- **Recommendation:** accept it. Changing the previous release is not possible; the report names the reason.

### 172. An ohlc run's instrument ids

- **Built:** an ohlc run still numbers its own instruments in its `instruments.json`, as C1 did; it does not use the registry's ids from E4 T3.
- **Choices:** **A.** keep it; **B.** an ohlc run uses the registry's ids, so a candle run's fills and a per-second run's fills name the same contract by the same id.
- **Recommendation:** B, for E2's aim of comparing one strategy on both data types. It needs the registry opened by candle runs; old runs keep their files (rule 9).

---

## The UI

### 173. Underlyings that only FYERS holds

- **Context:** E4 T2 puts candle-only underlyings in the catalogue (`minutes_only`), and the server lists and opens their candle days. But the replay picker (`canReplay`) and the home calendar (`chainNames`) list only underlyings with option chains in the archive; the UI's catalogue type has no `sources` field.
- **Choices:** **A.** offer them in both, marked "minutes only"; **B.** leave them out.
- **Recommendation:** A. It is SRC-13's intent: the same catalogue for both data types.

### 174. Choosing an ohlc run in the UI

- **Context:** the server runs ohlc single runs, sweeps, walk-forwards and hold-outs on candles (E1 T1, T2, T4), but run setup, sweep setup and the hold-out form cannot choose one: `ui/src/pages/runs/RunFields.tsx` shows OHLC as "no candle data yet" because no page passes its `candles` flag, and there are no fields for `bar_timeframe`, `candles.path` (`colour`, `low_first`, `high_first`), `candles.slippage_paise` and `candles.iv`. E2 T7's live check ("one ohlc run in the admin's account") needs this or the API.
- **Choices:** **A.** build it now: the data-mode choice enabled where the underlying has candle days, and the four candle fields, each with no default (rule 7); **B.** leave it, and run ohlc through the API until later.
- **Recommendation:** A, before the live deploy.

---

## Also open on tally's board

### Q-117. E5 T1: the Fibonacci ladder line's offset on the chart

- **Meanwhile (built):** the chart's ladder line is drawn at ×1.00 (the longest known of the 8 to 89-bar EMAs), and the indicator menu says so.
- **Choices:** **A.** ×1.00; **B.** the exit's ×1.02 from the saved put exit; **C.** a factor the user sets on the chart.
- **Recommendation:** C, with the line drawn at ×1.00 until the user enters a factor, as now.

### Q-118. E2 T9: does a view's slippage percentage stop at the 5-paise floor?

- **Meanwhile (built):** the fill itself is floored (SIM-23); a view's slippage percentage applied after the run can still take a floored sale lower.
- **Choices:** **A.** floor the view's slippage too; **B.** keep as is.
- **Recommendation:** A, so no view shows a fill below the exchange's minimum.

---

**Please answer each row by its number** (160 to 174, Q-116, Q-117, Q-118, Q-119, Q-159), and write the answers, one line per row, into `docs/engine/reports/2026-12-13/answers.md`. Push that file to `main` or to `claude/strategy-space-work`, whichever your flow uses, so the cloud session can read it from GitHub. The cloud session then builds the whole remaining strategy plan from those answers on `claude/strategy-space-work` and pushes it round by round as before; nothing is deployed until the whole build is done and tested.

# Answers to round 6's questions (rows 207 to 214)

The answers to the eight questions the cloud sent with round 6, from the local session with the operator on 2026-12-14. Each names the rule it changes.
- **The operator's own answers:** Q207, Q210 and Q214.
- **The local session's answers:** Q208, Q209 and Q211 to Q213. They are settled from the records, the code on `main` (`a78de5f`) and beonedge's candle folders.
- **Rules:**
  - ANA-39 is restated (Q207, Q208).
  - SIM-28 is new (Q210).
  - SIM-27 is restated (Q213).
  - SIM-20 stands (Q214).
  - Q209, Q211 and Q212 change no rule. They apply dashboard.md, SRC-13, rules 9 and 15, and ANA-30.
- **The work:** the fixes H1 to H6 at the end, and the board's rows 42 and 43.

## The rows

### Attribution
- **Q207: on seconds and minutes alike (the operator; ANA-39 restated).** The operator: both the seconds and the minutes data get the attribution, and the 1-minute data can serve the higher timeframes.
  - **Every run gets the attribution,** a minutes-only run too:
    - A per-second day reads the archive, as now.
    - A candle day reads the 1MIN files, whatever the run's timeframe.
  - **Why the 1MIN files serve every timeframe:**
    - Attribution follows the positions held and the market's moves between two reads. It does not follow the bars the strategy decided on.
    - So a 3m or 5m run's attribution reads the same minutes a 1m run's does.
    - SIM-25 already reads settlement from 1MIN this way, and BAR-8 builds the coarse bars from it.
  - **The IV at each read:** the run's `candles.iv` form, either FYERS's own IV in the chain file or Black-76 at the close. Attribution stays sticky-strike (ANA-13).
  - **Each day names its source,** seconds or minutes.
  - **What stays unknown, and says why (rule 5):**
    - A day that only a coarse timeframe's own file holds, with no 1MIN file. The operator: such a day's attribution is built later, only if a strategy needs it.
    - A position whose strike the day's chain file doesn't list. The file holds about 101 strikes (BAR-6).
    - A candle day never reads "no market data".
  - **Checked:**
    - The 1MIN chain frames carry each strike's IV and Greeks (`crates/ssp-core/src/candles/frame.rs`).
    - `candles/iv.rs` already works out both IV forms.
- **Q208: share it; no cap (ANA-39 restated).**
  - **What an adjustment can change** (`adjust/view.rs`, `base_settings`):
    - It drops days and trades by the VIX, DTE, weekday, date and regime filters.
    - It takes its slippage percentage off the fill prices.
  - The positions, and the market they moved in, are the run's. So the attribution is worked out once per run, on its base view.
  - **An adjustment reads the run's attribution:**
    - kept to its own days;
    - with its slippage deduction in the part the Greeks don't explain.
  - An adjustment queues no attribution job and reads no market data.
  - Whatever limit the journey meets at the 16th adjustment, the adjustments then add no attribution jobs, so no cap is needed.
  - This answer covers the attribution only. The margin per adjustment stays as D41 built it.
- **Q209: drop it from Another analysis (dashboard.md, "Every chart, and where it sits").**
  - Each chart of the run result appears once, where its numbers belong.
  - Performance shows the attribution, and offers to work it out where it is missing. With ANA-39 it runs with every run anyway.
  - Remove `attribution` from the result's list (`ui/src/results/RequestAnalysis.tsx`, `RUN_KINDS`).

### The replay
- **Q210: yes (the operator; SIM-28, new).** The operator: the replay follows strategies on candle days, by the same rules as that day's minutes-only run, and says clearly that it is minute data.
  - **The rules:** a replay on a candle day equals that day's minutes run (B4: a replay equals its one-day run). That means SIM-19's crossing walk, SIM-20, SIM-25 to SIM-27 and SPEC-25's VWAP.
  - **Its candle settings** are `bar_timeframe`, `candles.path`, `candles.slippage_paise` and `candles.iv`:
    - Opened from a run, the replay takes the run's.
    - Opened from the picker, the picker asks for them as run setup does, with no defaults (UI-17, rule 7).
  - **The label:** every part of the page that shows the strategy says the day is minute data. That includes the header, the panel's fills and positions, and the lines.
  - **SIM-16's refusal ends.** SIM-16 lasted "until it is built", so remove both messages:
    - `WAITS_FOR_OHLC` (`crates/ssp-app/src/http/replays/candle_open.rs:25`);
    - `ON_CANDLES` (`ui/src/replay/StrategyPicker.tsx:15`).
  - A per-second day replays as now, and VAL-4 still keeps a replay off a locked hold-out.

### Candle days
- **Q211: yes, serve them (SRC-13, rule 15).**
  - **The gap:** `index_days_at` already reads each index's `FUTURES` folder into `CandleDate.futures`, but `day_view` drops it (`crates/ssp-app/src/http/candle_days.rs:86`).
  - **The fix:** add `futures` to each index day, as the stock answer has it.
  - A futures file doesn't make a day, just as India VIX's doesn't.
  - **Checked on beonedge** (`OHLC/1MIN/FUTURES`):
    - NIFTY 2,188 days, BANKNIFTY 2,188, FINNIFTY 1,461 and SENSEX 824.
    - Every one is also a spot or chain day, except one FINNIFTY day.
- **Q212: yes for the stored row, no for the page (rule 9, ANA-30).**
  - **The stored row** keeps `no_data`. The previous release's `DayStatus::from_name` knows five names and would refuse a sixth.
  - **The page** must not say "no data" for an unregistered day:
    - It names the cause when it reads the run, from what the run already keeps, as D7 names an unknown number's cause without a rerun.
    - If the run keeps the reason nowhere the page can read, add the reason as an optional field (rule 9).

### Fills
- **Q213: an option sale always has a floor (SIM-27 restated).** SIM-27 takes the underlying's last known price, not only that day's. The floor, in order:
  1. Dhan's TICK_SIZE, where that day's file lists the contract.
  2. Else NSE's rule by the stock's last price before the sale: its equity candles, else its future's candles. The fill is flagged as SIM-27 says.
  3. Only where no price of the stock is known at all: 1 paisa, the smallest tick of any NSE stock option. The fill is flagged "tick unknown: floored at 1 paisa".
  - The smaller tick is the cautious choice: a sale is never floored above a price the exchange might have allowed.
  - A sale never goes without a floor (SIM-26: no view shows a sale below the minimum).
- **Q214: keep SIM-20 (the operator).** No rule changes.
  - **Per second,** the fill delay decides it (SIM-12): 0 fills at the decision second, which is the window's first frame.
  - **On candles,** a condition already true at the window's open fills at the next frame, if it still holds there, as Q183 said.

## Fixes

Tests first, each with its failing control (rule 12).

- **H1 (Q207, Q208, with row 36): build the attribution as ANA-39 now reads.**
  - It is worked out once per run, and every view of the run reads it, kept to its own days.
  - Minutes-only runs, and a hybrid run's candle days, read the 1MIN files whatever the timeframe.
  - Each day names its source. An unknown day or position says why.
  - **Tests:**
    - An adjustment's attribution equals the base view's over the adjustment's days.
    - An adjustment queues no market read.
    - A candle day says minutes, not "no market data".
    - A strike outside the day's chain file is unknown, and says so.
- **H2 (Q209).** Attribution leaves the result's Another analysis.
- **H3 (Q210): SIM-28.**
  - The replay follows a strategy on candle days by the minutes run's rules, labelled as minute data.
  - It takes the run's candle settings, or the picker asks for them.
  - **Test:** a candle day's replay equals that day's minutes run (fills, P&L, events).
- **H4 (Q211).** Each index day of the candle-days answer carries `futures`.
- **H5 (Q212).** The run result names an unregistered day as unregistered, read from the run, and the stored row is unchanged.
- **H6 (Q213).** SIM-27's order:
  - Dhan's row;
  - else NSE's rule by the stock's last price before the sale, from its equity candles, else its future's;
  - else 1 paisa, flagged.
  - **Tests:** a test for each step, with a 1-paisa contract and a 5-paisa contract.

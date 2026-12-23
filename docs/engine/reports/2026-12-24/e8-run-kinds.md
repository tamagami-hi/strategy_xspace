# E8 T3: one real-data run of each kind (2026-12-24)

**Result: every kind of run finishes on real data.** Every intraday run and every sweep trial gives the same trades and fills as on release 1.6.0. Overnight strategies now enter on every day they may. Three faults were found on the way, none of them in an intraday strategy's fills (§5). None is fixed here.

**What this records:** the runs that E1's close left to E8 T3, on `beonedge`'s test stack, version `1.6.1-dev.2002.gcf2bed889`, queued from 02:10 IST on 2026-12-24. That version has the three engine fixes made after 1.6.0: an overnight strategy enters again after a missed entry (ENG-16, `b45a6b94`), a held strategy reads each day in the day's own form (ENG-17, `72b2e799`), and a settlement rate beside a trading rate is no tie (ENG-17, `e3c104c8`). This is evidence, not a study: no profit figure is given.

## 1. How it was measured

- **Runs** went through the app's own API, with ₹3,00,000 of capital and brokerage plan 1. Per-second runs used `next_touch` with a delay of 1 s. Candle runs used `next_bar_open`, the adverse path and 5 paise of slippage.
- **The document** is one NIFTY straddle: the ATM call and put sold with a 75% stop each, two ₹5 options bought with a 25% stop each, an overall stop at 100% of the premium, and India VIX above 12 at the entry. The overnight and positional documents change only the holding, the entry time and the filters. The stock's options use the same rules, its cash run buys one share and sells one future from 09:16 to 14:59, and the sweeps sell a NIFTY call and put chosen by delta, deciding on 1m bars.
- **Against 1.6.0:** the same documents, ranges and settings had been run on 1.6.0 earlier the same night. Both runs were read back whole through the API and compared field by field.
- **Time** is the job's own, from start to finish. The jobs ran side by side, so it is not a speed measurement.

```bash
ssp_test.sh drive --file kinds.py --file <document>.json ... -- study kinds.py start      # POST /api/v1/runs, /sweeps, /sweeps/walk-forward, /holdouts/{id}/spend
ssp_test.sh drive --file kinds.py --file <document>.json ... -- study kinds.py dump new   # GET /api/v1/runs/{id}/{trades,fills,events,daily,metrics}
```

## 2. Every kind

"Same" means no field differs in any trade, fill, event, day or metric. Trades are single legs.

| Kind | Range | Sessions | Days entered | Trades | Time, s | Against 1.6.0 |
| --- | --- | --- | --- | --- | --- | --- |
| **Intraday** | | | | | | |
| Per second | 2026-11-02 to 12-22 | 36 | 35 | 140 | 34.0 | same |
| Candles, 1m | 2024 | 249 | 232 | 928 | 3.7 | same |
| Candles, 5m | 2024 | 249 | 234 | 936 | 3.2 | same |
| Candles, 15m | 2024 | 249 | 232 | 928 | 3.4 | same |
| Candles, 60m | 2024 | 249 | 233 | 932 | 5.4 | same |
| Hybrid, seconds first | 2026-06-01 to 12-22 | 142 | 110 | 440 | 57.5 | same |
| Hybrid, minutes first | 2026-06-01 to 12-22 | 142 | 111 | 444 | 10.5 | same |
| **Overnight, in at 09:16, out next day at 09:20** | | | | | | |
| Candles | 2024 | 249 | 99 | 396 | 5.6 | 1.6.0 entered on 1 day |
| Candles, no VIX filter | 2024 | 249 | 106 | 424 | 12.3 | 1.6.0 entered on 1 day |
| Candles, no filter | 2024 | 249 | 143 | 572 | 12.0 | 1.6.0 entered on 1 day |
| Candles, from 3 January | 2024 | 247 | 98 | 392 | 8.5 | 1.6.0 entered on 1 day |
| Candles | 2026-01-01 to 06-30 | 120 | 45 | 180 | 12.8 | see §4 |
| Per second | 2026-11-02 to 12-22 | 36 | 15 | 60 | 54.0 | 1.6.0 entered on 1 day |
| Hybrid, seconds first | 2026-06-01 to 12-22 | 142 | 48 | 192 | 151.8 | not run |
| Hybrid, minutes first | 2026-06-01 to 12-22 | 142 | 48 | 192 | 23.6 | not run |
| **Overnight, in at 15:00, out next day at 09:20** | | | | | | |
| Candles | 2024 | 249 | 183 | 732 | 67.1 | 1.6.0 crashed |
| Per second | 2026-11-02 to 12-22 | 36 | 28 | 112 | 55.1 | not run |
| Hybrid, seconds first | 2026-06-01 to 12-22 | 142 | 86 | 344 | 94.9 | not run |
| **Positional, out at 15:10 one day before expiry** | | | | | | |
| Candles, in 3 days before expiry | 2024 | 249 | 47 | 188 | 8.0 | 1.6.0 crashed |
| Candles, in 4 days before | 2024 | 249 | 0 | 0 | 4.6 | same: no session of 2024 is 4 days before an expiry |
| Candles, in 4 days before | 2025-09-01 to 12-31 | 84 | 4 | 16 | 4.2 | not run |
| Per second, in 4 days before | 2026-10-01 to 12-22 | 56 | 11 | 44 | 138.1 | not run |
| Per second, in 3 days before | 2026-10-01 to 12-22 | 56 | 3 | 12 | 125.8 | not run |
| Hybrid, in 4 days before | 2026-06-01 to 12-22 | 142 | 23 | 92 | 103.0 | not run |
| **A stock, RELIANCE** | | | | | | |
| Cash against its future, candles | 2026-09-01 to 11-30 | 61 | 60 | 120 | 12.4 | 1.6.0 refused it for want of a charge rate |
| Cash against its future, per second | 2026-09-01 to 12-22 | 77 | 75 | 150 | 286.9 | not run |
| Cash against its future, hybrid, minutes first | 2026-09-01 to 12-22 | 77 | 75 | 150 | 32.4 | not run |
| Options, candles | 2026-09-01 to 11-30 | 61 | 48 | 192 | 1.5 | not run: no lot or charge rows yet |
| Options, per second | 2026-11-24 to 12-22 | | | | | refused by design: the archive holds no stock options (`E_STOCK_OPTION`) |
| **Hold-outs, locked and spent** | | | | | | |
| Candles, overnight | 2026-01-01 to 06-30 | 120 | 45 | 180 | 10.2 | 1.6.0 made no trade (§4) |
| Hybrid, positional | 2026-07-01 to 12-22 | 121 | 20 | 80 | 79.1 | 1.6.0 crashed |

| Sweeps and walk-forwards, intraday | Range | Trials | Trades | Time from asking, s | Against 1.6.0 |
| --- | --- | --- | --- | --- | --- |
| Candle sweep | 2025-07-01 to 12-31 | 8 | 1,129 | 17 | same |
| Candle walk-forward, 40 days in and 20 out | 2025 | 90 | 3,808 | 69 | same |
| Hybrid sweep | 2026-06-01 to 12-22 | 2 | 338 | 199 | same |
| Hybrid sweep | 2026-06-01 to 12-22 | 8 | 1,277 | 376 | same |
| Hybrid walk-forward, 40 days in and 20 out | 2026-06-01 to 12-22 | 45 | 1,891 | 599 | same |

- **What "same" covers:** 4,748 trades, 10,444 fills and 14,526 events of the seven intraday runs, with every daily row and metric. For the 153 trials it is every trade, fill and event by digest, and every metric.
- **One thing does differ on a sweep's page:** its validation figures. The same strategy had been swept over the same range before, so its family holds more trials and the deflated figures are stricter (VAL-1). That is by design.

**An adjustment and the full analysis** were taken on one run of each data type (per second, 1m candles, hybrid), and on a stock and two overnight runs.
- **The adjustment** was VIX above 15 and 0.5% of slippage on the intraday runs, the slippage alone on the others. It was worked out again from each run's fills: the days kept are the right ones, and slippage and net P&L agree on every day where they are known.
- **The analyses** the app makes by itself, `full`, `attribution` and `margin`, finished complete for every run, with no failed part. So did each sweep's analysis. How much of each is unknown is in §5.

## 3. The overnight runs, checked by hand

**Every day's entry or absence is explained.** The eligible days were worked out apart from the engine, from each run's calendar, its days to expiry, and the VIX at the entry time as an intraday run of the same range recorded it. "Still held" counts a cycle that has not reached its exit time, even if its legs were all stopped out before (ENG-16).

| Run | Sessions | Entered | Still held | Days-to-expiry rule | VIX | No session at that time | Unexplained |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 09:16, candles 2024 | 249 | 99 | 98 | 42 | 9 | 1 | 0 |
| 09:16, no VIX filter | 249 | 106 | 105 | 37 | | 1 | 0 |
| 09:16, no filter | 249 | 143 | 105 | | | 1 | 0 |
| 09:16, from 3 January | 247 | 98 | 97 | 42 | 9 | 1 | 0 |
| 09:16, candles 2026, and the hold-out | 120 | 45 | 45 | 18 | 12 | 0 | 0 |
| 09:16, per second | 36 | 15 | 15 | 6 | 0 | 0 | 0 |
| 09:16, hybrid, both orders | 142 | 48 | 48 | 24 | 22 | 0 | 0 |
| 15:00, candles 2024 | 249 | 183 | 1 | 52 | 10 | 3 | 0 |
| 15:00, per second | 36 | 28 | 0 | 8 | 0 | 0 | 0 |
| 15:00, hybrid | 142 | 86 | 0 | 30 | 26 | 0 | 0 |
| Positional, 3 days, candles 2024 | 249 | 47 | 87 | 115 | 0 | 0 | 0 |
| Positional, 4 days, candles 2025 | 84 | 4 | 4 | 63 | 13 | 0 | 0 |
| Positional, 4 days, per second | 56 | 11 | 12 | 33 | 0 | 0 | 0 |
| Positional, 3 days, per second | 56 | 3 | 1 | 52 | 0 | 0 | 0 |
| Positional, 4 days, hybrid | 142 | 23 | 23 | 92 | 4 | 0 | 0 |
| Positional, 4 days, hybrid hold-out | 121 | 20 | 20 | 77 | 4 | 0 | 0 |

- **A 09:16 entry with a 09:20 exit can enter only every other day,** since it still holds at 09:16 on its exit day. That is what the document asks.
- **The days with no session at the entry time** are the two short Saturday sessions of 2024-03-02 and 2024-05-18 (for the 15:00 entry) and the evening session of 2024-11-01.
- **The VIX of the 2025 positional run** was not checked apart: its 13 days are the run's own `skip_filter` events.

**Every cycle, not a sample,** was then checked from its trades, fills, events and daily rows, 1,052 cycles in all:
- **Entries:** all 4,208 legs were decided at the entry time and filled one second later per second, or at the next minute's open on candles. Where an intraday run entered at the same time on the same day, all 4,082 legs have the same contract, price and quantity.
- **Exits:** all 1,811 time exits fall on the right day: the next session, or the day one day before expiry. 1,793 were decided at the time asked. The other 18 are on 2026-10-19, where the archive starts at 09:23:17, and 2026-11-08, a session that opened at 14:20. Each was decided at the first moment the data holds.
- **Holidays and expiries:** exits cross holidays rightly, such as 2024-03-22 to 03-26, 2026-01-23 to 01-27 and the Sunday session of 2026-02-01. Expiries moved by a holiday are read from the data (2026-11-09 and 11-23). All 41 legs held to expiry were settled that day.
- **Stops:** 1,398 stops on the entry day equal the intraday run's in time and price. No candle stop filled better than its level.
- **Closing marks:** on all 2,076 days whose result is known, the day's gross P&L equals the fills and the closing marks worked out again.
- **Charges:** all 58,471 charge components, worked out again from the rate rows each run names, agree, and so do the daily sums.

**Against the market data itself:** five cycles of each of ten runs, 50 in all, drawn at random, were held against the prices a replay of the same day shows. The ten are 09:16 candles 2024 and 2026, 15:00 candles, 3-day positional candles, and the per-second and hybrid overnight and positional runs. The ATM strike (100 legs), the VIX (50), the decision price (289), the candle fills (151), the stops (107) and the closing marks (147) all agree. The ₹5 strike was checked on the 40 legs whose chain could be read. Four decision prices on 2026-11-08 differ from the replay's first second. The options had not traded yet, and the run waited for the first traded price, as SIM-11 says.

**The stock runs:** on five days the cash prices and the ATM strikes agree with a replay. The taxes and exchange charges of all 1,320 stock fills, worked out again from the rows, agree. A future's and an option's lot is 500, from the 2026-09-29 expiry.

## 4. The open point, settled

The overnight strategy with days to expiry 1 to 6 and VIX above 12 made no trade from 2026-01-01 to 2026-06-30 on 1.6.0. Its first day was filtered, and it never entered again.

On the new version it enters on **45 of 45** days it may. Of the other 75 sessions, it still holds on 45, 18 are expiry days and 12 have VIX at 12 or below. The hold-out over the same range gives the same trades, fills, events and days as an open run of the same rules.

## 5. What was found

1. **One held option with no price spoils the rest of an overnight run.** On 2024-06-03 NIFTY opened far higher, and that day's candle file no longer holds the 20,500 put the strategy had to sell at 09:20. The exit has no price, which is rightly unknown. But the unknown is then carried into every later cycle (`sim::carry`, `backtest::carry`), with two effects:
   - **Every later traded day's P&L is unknown,** and so is the whole run's: 118 of 249 days in the first 2024 run, and 109 to 145 in the other four. Their full analyses have 52 of 63 figures unknown. An intraday run leaves out only the day itself (ANA-30).
   - **The overall stop no longer works for the rest of the run,** and nothing says so. On 2024-09-12 the intraday run logged its overall stop at 14:01:30. The overnight run with no filter held the same four legs, stopped at the same times, and logged none. That day no fill changed, because each leg's own stop had closed it. On another day a position could be held past its overall stop.
   - **It can also cost an entry:** on 2024-07-23 the same thing left a leg waiting to the close, so the 15:00 entry was missed with no event. That is the "still held" day of the 15:00 candle run.
   - It was not seen per second. It could not show before ENG-16, because these strategies never entered twice.
2. **A stock's hybrid run, minutes first, leaves out a day the archive holds.** 2026-12-22 has futures candles but no cash candles yet. The run left the day out, though the per-second run traded it. The [simulator plan](../../next/simulator.md) §2 says such a day runs on the archive's seconds. `backtest::candle::surveyed` marks only a refused file as left out, not a missing one.
3. **A hold-out can be locked again over the same dates after it was spent.** While it is locked, a run touching it is refused (`409 holdout_locked`), as asked. Once spent, a second lock over the same range was accepted. VAL-3 says a hold-out is locked and spent once.
4. **A stock's net P&L is unknown,** because brokerage plan 1 has a row for index options only. That is a missing row, not a fault: the operator enters it.

**Known before, and seen here:** an overnight run whose range ends with a position open has an unknown last day, so its net P&L is unknown (five 2024 runs and the 3-day positional one).

## 6. What was not checked

- **No live run:** nothing was run on the live stack.
- **A stock's options against the market data:** a stock's replay shows only its spot, so their prices were not checked apart from the run.
- **A position carried from candles into seconds:** no cycle of these runs held across the change of source, on 2026-07-23. ENG-17's tests cover it.
- **The overnight sweep and walk-forward,** and hold-outs of an intraday strategy, were not run. E27's T26 waits on the first two ([report](e27-only-if-measured.md)).
- **SENSEX and the other indices:** every index run here is NIFTY.
- **The official settlement price:** the 41 expiries settle on the proxy the simulator names.

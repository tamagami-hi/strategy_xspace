# Release 1.10.0's code on real data (E33 T8, 2026-12-25)

**Result: the engine's new rules, the hold-out rules and the rollback all hold. One fault was found, in the default start dates (UI-26); E33 T16 fixed it the same day, and the final build passed ([below](#6-the-final-build)).**

- **Where:** `beonedge`'s test stack, `1.9.1-dev.2169.gdb1b0a7a7` (`main` at `db1b0a7a`), 2026-12-25 from 15:30 to 16:20 IST. Before it, `1.8.1-dev.2114.gf091a3d8b`, release 1.9.0's engine.
- **How:** 26 backtests through the app's API on the old build and again on the new one, over the same data files, compared file by file; then the new rules one by one.

## 1. Old against new

| Runs | Result |
| --- | --- |
| 23 of 26: overnight, intraday and positional; NIFTY, SENSEX and stocks; candles, per second and hybrid; up to 1,931 days | every trade, fill, event, day, equity point and metric the same. Only ids, times, the version, and the analyses that draw at random (bootstrap, Monte Carlo) differ |
| 3 of 26, all holding RELIANCE's put of 17 December 2026 | changed by the new rule, as meant |

**The put.** Sold on 16 December at 15:00, with a stop when the share moves ₹10.

| | Release 1.9.0 | Now (ENG-24) |
| --- | --- | --- |
| 09:15:30, the share reaches the stop at 1,236.00 and the put has no price | nothing, and nothing said | the exit is decided; the event `exit_awaits_price` names it |
| The leg closes | 09:20:15, by time | 09:16:15, at its first known price, by its stop |
| Measured slippage of the run | known | unknown: the exit was decided without a price to measure from |

- **Speed** did not get worse where it can be compared: NIFTY's 1,931 candle days took 248 s, 339 s before; 71 per-second days 800 s, 792 s before. Other work ran on the server both times.
- **HDFCBANK's October 2026,** asked again from FYERS today, runs whole: 17 days of 17.

## 2. Hold-outs over a family of copies (VAL-12 to VAL-15)

An original, two copies of it and a copy of a copy, one user; one copy locked 15 to 18 December 2026.

| Asked | Answer |
| --- | --- |
| A run over those dates of the original, of either copy, of the copy's copy | refused, naming the strategy that holds the lock |
| The same of a strategy outside the family; the original on 14 December | accepted |
| A replay with another copy attached, on a date the original has locked; on a free date | refused; opened |
| `locked_holdouts` of each | the lock, its dates and its holder; empty once it is spent |
| After it is spent: a new lock over the dates by the original or by another copy | refused, naming the run that spent them |

## 3. The fault: a default start the run refuses

UI-26 starts a new setup on minute candles on the first day the option chain is held. The run was then refused after Start (`no_lot_size`; for stocks `no_charge_rate` too), because the admin's rows begin later:

| | Default start | Lot sizes began with the expiry of |
| --- | --- | --- |
| BANKNIFTY | 2018-10-10 | 2025-07-31 |
| FINNIFTY | 2021-01-11 | 2025-02-27 |
| MIDCPNIFTY | 2022-07-25 | 2025-07-31 |
| BANKEX | 2023-10-06 | 2025-02-01 |
| Stocks | 2018-10-10 at the earliest | 2026-09-29 (option charges from 2024-10-01) |

**Two answers:**

1. **E33 T16:** the page suggests no start earlier than the rows allow.
2. **The older lot sizes of the four indices were measured** ([the reference](../../../plans/reference/indian-market-costs-and-contracts.md), "Older index lot sizes, measured") and entered on the test stack, 22 rows. The four defaults were then accepted and ran whole: BANKNIFTY 2,034 days in 89 s, FINNIFTY 1,475 in 60 s, MIDCPNIFTY 1,095 in 48 s, BANKEX 798 in 35 s. Entering them on live, and the stocks' own, is the operator's (Q-329).

## 4. Rolling back

Release 1.9.0 was started on the database that migrations 0028 and 0029 had changed. It came up healthy, ran a backtest, and read three runs of the new build with their trades, fills, events, days and metrics. The new build was then put back.

## 5. What was not proven here

- **A held day with no closing price** (ENG-25's first point, ENG-26's second) did not come up in ten runs made to find it, on thin strikes of BANKEX, MIDCPNIFTY and six stocks. The tests alone cover it.
- **A trail on the underlying while the leg has no price, and the simulator's rule** (ENG-26's first and third points): tests alone.
- The dashboard's pages on this stack; the journeys cover them.

## 6. The final build

`1.9.1-dev.2174.g15cd203da`, with T16 (`1e9c2896`) and the hold-out page's fix (`1a91579f`), 2026-12-25 from 17:30 to 17:41.

- **The suggested starts,** by `runs_from`: with the older lot sizes entered, BANKNIFTY 2018-10-10, FINNIFTY 2021-01-11, MIDCPNIFTY 2022-07-25 and BANKEX 2023-10-06, each its chain's first day; the options and futures of HDFCBANK, RELIANCE, TECHM and M&M 2026-08-26, their shares 2024-10-01.
- **The day itself is accepted and the day before is refused:** HDFCBANK's options and futures on 2026-08-26 and 25, its shares on 2024-10-01 and 2024-09-30.
- **The route** answers in 0.1 to 0.6 s the first time and 0.04 s after; two stocks took 7 and 9 s the first time, as before.
- **Seven of the backtests again,** overnight, per second, hybrid and a stock's: every figure as on the build before.
- No error in the app's or the worker's log.

## 7. On live

Release 1.10.0 (`8a0afcef`) runs on live since 21:56 on 2026-12-25, after GitHub's CI passed on `1fe0e696`. Release 1.9.0 is its rollback.

- **The older lot sizes** (SIM-40): the 22 rows were entered through the admin's own route, unverified, each naming its source.

| | Suggested start before the rows | After |
| --- | --- | --- |
| BANKNIFTY | 2025-06-27 | 2018-10-10 |
| FINNIFTY | 2025-01-31 | 2021-01-11 |
| MIDCPNIFTY | 2025-06-27 | 2022-07-25 |
| BANKEX | 2025-01-29 | 2023-10-06 |

- **Three runs of a straddle made for the check:** BANKNIFTY on minute candles from 2018-10-10 to 2018-11-02 ran its 17 days, with lots of 40 to the expiry of 25 October 2018 and 20 from that of 1 November; the same from a day earlier ran the 16 days held to 31 October; NIFTY by the second from 2026-12-21 to 2026-12-24 ran its 4 days. The runs were then removed and their two strategies archived, as a strategy with trials cannot be removed.
- **Every page** of the menu, the admin's included, opened with no failed request and no error in the logs.

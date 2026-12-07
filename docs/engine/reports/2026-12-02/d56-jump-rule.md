# D56: the straddle-jump rule against an independent reference

2026-12-02, on the test stack (`ssp_test`) running `0.1.1-dev.1168.g4c1850885.dirty`: main at `4c18508`, which holds D56's tasks 1, 2 and 4. NIFTY, every trusted day from 2026-09-01 to 2026-12-01, 62 days (SPEC-14).

## The rule as run

```
C = bar(straddle("atm"), "1m").close     V = straddle_vwap("atm")     P = bar(spot, "1m").close
J = C > V and C >= param("jump") * lowest(C, param("window"))
MOVE = last_when(J, P - at_lowest(C, P, param("window")), param("window"))
call credit: C < V and MOVE > 0          put credit: C < V and MOVE < 0
```

The run used `condition_sides` with `max_entries` 1 and the entry window 09:15:00 to 15:00:00. `jump` is 1.05 and `window` is 30m. Each side sells the ATM option and buys OTM4. The overall stop is at MTM −₹1,000, with `lock_and_trail` 100000/50000/50000/25000, and the exit time is 15:10. Settings: `per_second`, `next_touch`, a fill delay of 1 s, ₹80,000 capital and brokerage plan 1. Run `01a23514-6614-7564-92f8-00a95217c2a2`.

## The reference

The reference is computed in Python with no engine code, from the replay's per-second `atm_straddle`, `atm_straddle_vwap` and `spot` lines.
- **Bars:** one-minute bars are built by BAR-3's windows (start, end], closed at their end second.
- **Jump:** a jump is a bar above the VWAP at its end and at least 1.05 × the lowest close of the 30 bars before it. The latest such low wins a tie.
- **Entry:** the first bar that closes below the VWAP, while a jump lies among the 30 bars before it.
- **Side:** the latest jump's spot close less the spot close at its low.

Script: `.temp/studies/teststack-entry/jumprule_reference.py`, run with `ssp_test.sh drive --file … -- study jumprule_reference.py`.

## Result

The engine's run matched the reference on **all 62 days**: the same 39 days with an entry, each at the same decision second and on the same side, and the same 23 days without one (`jumprule_compare.py`).

| | |
| --- | --- |
| Entries | 39: 29 put credits, 10 call credits |
| Won | 18 |
| Gross | +₹2,268.50 |
| Charges | ₹4,559.42 |
| Net | −₹2,290.92 |
| Exits | 31 by the overall stop or its trail, −₹12,726.57; 8 at 15:10, +₹10,435.86 |
| Max drawdown | ₹10,884.75 |

## How the reading of "a one-minute close" changes the signals

The reference was also computed under the earlier study's reading (1 December's CSV).
- **The close:** that study took the frame stamped *m*:59 as minute *m*'s close, where BAR-3 takes the frame stamped *m*+1:00 (what tickvault saved before *m*+1:00, a broker's close).
- **The low:** that study measured the 5% from the lowest close in the 30 minutes before the entry. The engine measures it from the 30 minutes before the jump.

| Close / where the low is measured | Signal days | Differ from 1 December's study |
| --- | --- | --- |
| *m*:59 / before the entry | 36 | 0 (it reproduces the study) |
| *m*:59 / before the jump | 37 | 1 |
| BAR-3 / before the entry | 38 | 11 |
| BAR-3 / before the jump (the engine) | 39 | 11 |

The one-second difference in the close accounts for most of the change: the rule's VWAP crossings are often decided by a few paise. No side changed. The differing days are 1 Sep, 15 Sep, 16 Sep, 25 Sep, 16 Oct, 19 Oct, 26 Oct, 28 Oct, 3 Nov, 9 Nov and 17 Nov.

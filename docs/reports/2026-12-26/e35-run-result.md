# The run result in six tabs, on real runs (E35, 2026-12-26)

The new page ([dashboard](../../plans/next/dashboard.md) §8) was read beside release 1.10.0's on the test stack, over the same stored runs, and then on the live site as release 1.11.0.

## The runs

| Run | Data | Days | Trades | Why it was chosen |
| --- | --- | --- | --- | --- |
| NIFTY, stops and re-entries | per second | 78 | 77, 200 legs | the usual case |
| BANKNIFTY, 2018 to 2026 | 1-minute candles | not counted here | 2,007 | the brokerage is known only in part |
| SBIN, 2018 to 2026 | 1-minute candles | not counted here | 2,011 | one fill of unknown charges, so the net profit is unknown |
| INFY, 2018 to 2026 | 1-minute candles | not counted here | 1,995 | a second stock, every charge known |
| held overnight, 2024 | 1-minute candles | not counted here | 99, 396 legs | two views, two trades with no exit price |
| held overnight | per second | not counted here | 15 | two views |
| the first run again, made by the new version | per second | 78 | 77 | every metric equal to the stored run's |

## What was compared

| What | Compared | Faults |
| --- | --- | --- |
| the routes both versions have, stored reports | every answer | 0; `/breakdown` gained `legs` and `trades_counted` |
| `/positions` and `/breakdown?count=positions` against whole trades worked out from the legs | 94,376 and 95,849 values | 0 |
| the engine's figures and the report's items, old page against new | 795 and 763 | 0 |
| margin, profit split, slippage, days, events and the tables by leg | 2,587, twice | 0 |
| the old worker's report items against the new one's, eight views | 483 | 0; three ranges that repeated another were taken out ([analytics](../../engine/next/analytics-plan.md) §3) |

The day and event tables were compared over the rows they draw first and over their counts.

## What the real runs showed, and what was done

- The average day by the way of trading held a total instead of an average, with four counts and amounts under wrong names (`342bcb49`).
- Trades and legs were mixed in some tiles, causes and headings: "2 of 396 legs" where 2 of 99 trades was meant (`9935126f`).
- On a phone, week names lay over one another, a minus sign stood alone on its line, and rows of All figures were up to 1,000 pixels tall (`eeeaaef9`, `c39ce656`); two rows stayed taller than half a phone and are short now (`9c0a8d97`, `eb5d292e`).
- "Share of the profit before charges" was unknown without its cause (`fd51558f`).
- Three faults of the old page came along and are gone: the first weeks drawn after the last day (`1628d136`), a range in its card's own colour (`ea2d52fd`), and "Average loss: unknown" for a group that lost nothing (`0eb3789c`).

## On the live site

Release 1.11.0, since 04:54 on 2026-12-26. Every page a plain user has opened without an error; the admin's pages were not opened. All six tabs opened on two stored runs, one of 1,931 days, with no error, no warning and no page wider than its screen. Three small new runs gave the lots of their dates and were removed again.

## Left as it is

- A report stored before this release keeps its own words and axes until it is worked out again; one of its charts shows times as unix milliseconds.
- One unknown charge repeats its whole cause on every tile of Summary.
- The weekday question explains the change of NIFTY's expiry day on runs of other underlyings too.
- Over eight years a week's bar is under 2 pixels wide, so the mouse can open the week beside it; the keyboard cannot.

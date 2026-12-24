# Release 1.8.0's code on real data (E31, 2026-12-24)

**Result: every check passed, and nothing held the release.** No run failed. All ten questions put to Claude's server were answered, with no wrong or invented figure.

- **Where:** `beonedge`'s test stack, `1.7.1-dev.2098.ge3856bdc5` (`main` at `e3856bdc`), 2026-12-24 from 18:20 to 18:38 IST. Release 1.8.0 (`df56b2bc`) differs from it by records and the version alone.
- **How:** backtests through the app's API with the documents and settings of [the run-kinds report](e8-run-kinds.md); figures read back from the run's files and the routes; Claude's server through an SSH tunnel, as in [its first trial](e28-mcp-test-stack.md).

## 1. What was measured

| What | Before | On 1.8.0's code |
| --- | --- | --- |
| Days with an unknown result in the five overnight NIFTY runs of 2024 (ENG-18, T1) | 109 to 145 of 249 | 2 or 3: the left-out position's own days, and 2024-12-31, where the range ends with a position open |
| BANKNIFTY's first day list after a restart (PRJ-26, T7) | 13.3 s | 39 ms, then 95 ms |
| A seven-year run's equity curve, uncompressed (ANA-44, E30 T6) | 96.6 MiB in 1.7 to 3.8 s | 1.0 MiB in 0.10 to 0.13 s |
| The largest open day of an index strategy of futures alone that reads `pcr()` (ENG-22) | never entered | 123.2 MiB of the 160 MiB budget, on 2026-11-06, NIFTY's largest chain day |

## 2. The findings, by part

- **Overnight runs.** Each says "1 position left out: an exit had no price" and holds the position in `left_out_cycles`. Every other day differs from the old run only by going from unknown to known, and no kept trade changed. The overall stop of 2024-09-12 is logged at 14:01:30, as in the intraday run.
- **The 15:00 run still does not enter on 2024-07-23,** and now says why: a leg's exit waited for a price to the close, so the old position was still open (`entry_missed`, `exit_unfilled_at_close`). That is the [simulator](../../next/simulator.md)'s rule.
- **`pcr()` for futures alone** enters and leaves at the very seconds at which the ratio, worked out from a replay's chain, crosses its levels.
- **The equity curve sent** has the first, last, highest and lowest point of the stored file, and says how many points it was thinned from.
- **The archive without the old option chains (SRC-24):** the six index chains start at 2026-09-01, 79 days each; the stocks and index futures of July and August are still listed; a run across the removed days names them.
- **Stocks:** seven RELIANCE runs (futures overnight per second, on candles and hybrid both ways; option straddles on candles) finished with every analysis complete. Greeks were known on 97.8% of reads intraday and 75.9% overnight. On candles 341 of 342 legs' stops on the share's price agree with the share's own minutes; the other is §4's first row.

## 3. The questions to Claude's server (T16, PRJ-26)

The eight questions of the first trial and two new ones (a past day's candles, and why a run left out a position) took 45 calls, none of them failed. The first trial needed 13 to 15 calls for most, and two questions were not answered in full. The client was a stand-in who had read the first report, so part of the drop comes from that.

- **The audit log:** one row an hour for each connection and reason; 76 `busy` refusals left no row.
- **Nothing changed:** the tools reach only routes that read. The rows of ten tables were the same after 2,640 calls, but for one strategy another check had saved.
- **Sizes:** the largest answer was 48,138 of 49,152 bytes, over every run, sweep and manual section.
- The server was switched off again and the two connections revoked.

## 4. What is left to decide or improve

| | What was seen | What it asks |
| --- | --- | --- |
| 1 | A stop on the underlying is not judged in a minute in which the leg itself has no price, and no event says so (one put, 2026-12-17 09:15) | the operator's rule: should it fire, and at which price? |
| 2 | Claude's `get_bars` on a past day without `source=candles` gives no bars and no reason | a reason that names the other source |
| 3 | A run's row in a list gives its base view and not that another view is current | the row says so |
| 4 | A run whose range ends with a position open has unknown totals, and no label names that cause | a label |
| 5 | A stock's cash candles are adjusted for later splits and its contracts are not; only the feed's manual says so | a sentence in Claude's tool |
| 6 | `compare_runs` warns of unlike dates without giving them; a few unknown figures carry no cause | the dates, and the causes |

- **The first day list of each index after this release's first start is slow once** (6 to 28 s), until the market scan has kept its expiries, about four minutes after the start. Backtests wait for that scan.

## 5. What was not checked

The dashboard's own pages on this stack (walked on live after the release), `iv_rank()`, targets and trails on a share's price, stocks other than RELIANCE, a second audit row after its hour, and option prices against another source.

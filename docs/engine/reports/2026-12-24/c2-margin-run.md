# C2 T10: example A's margin over every day with SPAN files (2026-12-24)

**Result: it works on real days.** Example A held a position on 76 days and its margin is known on 74 of them. The highest was ₹3,02,365.31, on 2026-12-01 at 09:20:01. The two unknown days lack one exchange file each, and the app says so. The margin job took 3 to 20 seconds. The four books worked on 2026-11-24 give the same figures to the paisa.

**What this records:** the evidence of [span-margin-plan](../../next/span-margin-plan.md) §11 task 10, on `beonedge`'s test stack, release 1.6.0, between 00:46 and 01:32 IST on 2026-12-24, with no other work queued. **Not here:** the comparison with a broker's calculator, which waits for the operator's own reading, and the gate, which is the operator's.

## 1. The run

- **Strategy:** example A (the ATM call and put sold at 09:20, a 25% stop on each leg, one re-entry at cost, the ₹6,000 overall stop, out at 15:15), copied from `EXAMPLE_A` in `tests/unit/core/spec/support.rs` with only its name changed. One lot of 65.
- **Settings:** NIFTY, 2026-09-01 to 2026-12-23, per second, `next_touch` with a fill delay of 1 s, ₹3,00,000 of capital, brokerage plan 1, untrusted days left out. ₹3,00,000 was picked for this test.
- **How:** queued through the app's own API, and read back through it. The app works the margin out by itself when a run ends (ANA-31).

```bash
ssp_test.sh drive --file c2.py --file example_a.json -- study c2.py start 2026-09-01 2026-12-23 1   # POST /api/v1/runs
ssp_test.sh drive --file c2b.py -- study c2b.py report <analysis id>   # GET /api/v1/analyses/{id}/report, /tables/margin_days, /tables/margin_files
ssp_test.sh drive --file c2b.py -- study c2b.py again <run id>         # POST /api/v1/analyses, kind margin
```

| | |
| --- | --- |
| Days in the range | 78, all read, none left out |
| Days with a trade | 76 |
| Days without | 2026-10-19, where the archive starts at 09:23:17, and 2026-11-08, a special afternoon session; both logged `entry_missed` |
| Trades | 200 leg trades in 77 positions |
| Net P&L | ₹24,752.80, from charge rows still marked unverified |
| The run's own time | 49.2 s |

## 2. The margin

From the margin analysis's report and its table `margin_days`:

| | |
| --- | --- |
| Days held | 76 |
| Known | 74 |
| Unknown | 2: 2026-09-04 and 2026-09-07, `no_elm` |
| Peak over the known days | **₹3,02,365.31 on 2026-12-01 at 09:20:01**: SPAN 1,66,382.45, exposure 1,35,982.86, premium 0 |
| That peak against the capital | 100.8%; 1 day of the 74 above ₹3,00,000 |
| Mean over the known days | ₹2,28,584.95 (worked out here from the table) |
| Lowest known day | ₹1,94,186.98, on 2026-10-09 |
| Net P&L over the known days' peak | 8.19% |

- **The two unknown days** are stored as `2026-09-04.partial` and `2026-09-07.partial`: the exchange's contract-wise exposure file (`F_AEL_OPT_CONTRACTS_…`) is missing from both. The page names the contract without a rate. SPAN is known on both days (₹1,42,502.75 and ₹1,48,457.40); the total is not guessed.
- **So the figures over every held day stay unknown,** as ANA-32 has it: the peak, its share of the capital, the mean, the days above the capital and the returns each say "needs every held day's margin". The peak and gain above are the separate known-days figures.
- **The peak falls on expiry days,** because the exposure rate doubles from 2% to 4%. Known days by days to expiry:

| Days to expiry | Days | Lowest | Mean | Highest |
| --- | --- | --- | --- | --- |
| 0 | 16 | ₹2,57,249 | ₹2,79,696 | ₹3,02,365 |
| 1 to 6 | 58 | ₹1,94,187 | ₹2,14,485 | ₹2,43,458 |

- **Files read:** 445 distinct files. On 69 days the four files `i1` to `i4` were read, on six days three and on one day one, because the position had closed before the next file existed.

**The same strategy from 2026-09-08,** after the two days without a rate, so that every figure can show. 73 days, 71 held, all 71 known:

| | |
| --- | --- |
| Peak | ₹3,02,365.31, the same moment |
| Mean | ₹2,28,450.82 |
| Peak against the capital | 100.8%; 1 day above it |
| Net P&L over the peak | 10.8%, or 36.8% a year |
| Largest fall over the peak | 10.2% |
| Sharpe on the peak | 1.77 |

The P&L figures rest on unverified charge rows and one quarter of data. They show that the report fills in, not that the strategy is good.

## 3. Time and memory

The margin job is `market_read`. Its time is `finished_at - started_at` in the jobs table; memory is the app container's `anon` from `memory.stat`, sampled every 0.1 s; CPU is the container's `cpu.stat`.

| | Time, s | CPU, s | Memory above what the app held | Beside it |
| --- | --- | --- | --- | --- |
| After the run, by itself | 17.4 | not split | not split | the run's attribution and its full analysis |
| After the run from 2026-09-08 | 20.5 | not split | not split | the same two |
| Asked for again | 11.1 | 2.8 | 15 MiB (249 MiB in all) | nothing |
| Asked for a third time | 3.4 | 2.4 | 19 MiB (253 MiB in all) | nothing |

- **The spread is waiting, not work:** the second and third runs used about the same CPU, and one took three times as long. What it waited for was not measured; the disk is the likely answer.
- **The job does not report its own `VmHWM`,** so the plan's figure is replaced by the sampled one: 19 MiB at most against a budget of 384 MiB.
- **The worker's part** (the table and the chart) took 2.0 s each time.
- **A first reading is dearer.** 314 of the 318 compact SPAN tables already existed on the test stack; this run made the four of 2026-12-23. Reading every stored file once, as `check span` does, took 551 s: 464 SPAN files on 78 days, 1.18 s a file on average, 95 MiB at the most, **none refused**. Six files are missing: the two exposure files above, and `i2` to `i5` of 2026-11-08, when nothing was held.

```bash
docker run --rm --name ssp-check-evidence-span --user 10001:10001 --network none --read-only --cap-drop ALL \
  --cpus 1.5 --memory 1280m -v /srv/data/STRATEGY_SPACE/span:/data/span:ro --entrypoint ssp-app ssp-app:1.6.0 \
  check span --span /data/span --from 2026-09-01 --to 2026-12-23
```

## 4. The four worked books again

`docker exec ssp-test-app ssp-app check span --span /data/span --kind i1 --from <day> --to <day> --leg …`, on the books that [the evidence record](../../../records/evidence/C2.json) lists:

| Book | On 2026-11-24 | Now |
| --- | --- | --- |
| 2026-11-05, NIFTY 9 Nov: 23,950 straddle sold, 25,050 CE and 22,550 PE bought, 65 each | 153,171.46 | 153,171.46 |
| 2026-11-17, NIFTY 17 Nov: 25,300 straddle sold, 25,700 CE and 24,800 PE bought, 65 each | 164,729.37 | 164,729.37 |
| 2026-11-05, SENSEX 12 Nov: 77,300 straddle sold, 20 each | 204,577.52 | 204,577.52 |
| 2026-11-05, BANKEX 26 Nov: 62,900 straddle sold, 30 each | 252,864.32 | 252,864.32 |

SPAN, exposure and option value are equal too, against [the first report](../2026-11-24/c2-span-files.md) §13 and §16.

## 5. Open

- **The broker's calculator:** three books on one day (a short straddle, an iron condor, a future), the operator reading the calculator's figure.
- **The two unknown days** would become known only if the missing exposure files of 4 and 7 September were found. Nothing else is missing for this strategy.
- **The gate.**

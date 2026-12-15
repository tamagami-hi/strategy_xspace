# E2 T12: the candle VWAP's first minute unweighted, the gap measured again (2026-12-15)

**What this is.** The operator answered Q-121 "yes 1st min no weight", recorded as **SPEC-36**: a candle (`ohlc`) run's `vwap()` and `straddle_vwap()` give the session's first minute no weight, as the per-second VWAP does (UI-9: no reading comes before it), so a candle run reads the per-second formula. This task builds it and measures again the gap that E2 T11 measured ([e2-t11-vwap-gap](e2-t11-vwap-gap.md)), with the same program on the same days. Every number sits beside the command that produced it (rule 19).

**What was built.** The rule lives once, in `ssp-core::view::vwap`'s running total: a minute adds its weight only after an earlier minute had a price. The per-second `MinuteVwap` already gave its first priced minute a weight of 0, since it has no earlier reading of cumulative volume, so it is unchanged. `bar_stamps` now follows the same rule, and so does everything built on it:
- a candle run's option, straddle and stock VWAPs (`CandleMinutes`, `StockTraded`);
- the candle replay's `straddle_vwap` and `atm_straddle_vwap` lines, served by `ssp-app`.

**Not yet changed:** the page works a candle day's CE, PE, future and stock VWAP lines itself (`ui/src/replay/charts/barVwap.ts`), and still weighs their first minute. Until that lands, a candle day's replay page draws its straddle lines under SPEC-36 and its single-contract lines without it. This task's track lands no `ui/` file. The change, with its test, waits for a track that does.

**The builder's reading** (rule 10, one line): "the first minute" is the first minute with a price, as it is per second, not the 09:15 candle by the clock. On a day that trades from 09:15 the two are the same candle. They part in three cases:
- a special session, whose first candle is its own open (2026-11-08, 14:20);
- a contract that first trades after 09:15;
- a straddle with no 09:15 price, a leg's candle or the spot's missing.

In each of them the first priced minute weighs nothing, as per second. §4 measures the difference.

**The code measured** is `main`'s `e848d464` with this task's change to `crates/ssp-core/src`, the commit that lands this report. The binary was built from the track's tree, and the hash of its `crates/ssp-core/src` diff equals the commit's.

## 1. The findings in short

1. **NIFTY, the 63 trusted days** (2026-09-01 to 2026-12-02, schema 2). The candle ATM straddle VWAP now sits closer to the per-second one:
   - the median gap is ₹0.08, or 0.036% of the straddle (₹0.19 and 0.086% as built at T11);
   - the 95th percentile is ₹0.39 and the 99th ₹0.99 (₹1.13 and ₹2.31);
   - the worst is −₹9.56 (−5.84%), on 2026-10-19 at 09:31, the day the archive starts at 09:23:17 (T11 §3.3);
   - without 2026-10-19 and 2026-11-08, the median is ₹0.08, the 95th percentile ₹0.35 and the 99th ₹0.74, and the worst is −₹5.50 (−1.59%) on 2026-10-21 at 09:17.
2. **No VWAP is seen before the close of a minute that weighs** (rule 6).
   - At 09:16 the candle VWAP is unknown on all 63 days, as the per-second one is; at T11 it was known on 62.
   - From 09:17 both are known on 61 days. On 2026-10-19, 09:17 through 09:24, only the candle one is known: 8 minutes, the archive's late start.
   - No minute has a per-second VWAP without a candle one.
   - At 09:17 the median gap is −₹0.10 and the median absolute gap ₹0.55; at T11 these were +₹0.94 and ₹2.09.
3. **On NIFTY, BANKNIFTY and SENSEX the built rule gives what T11's diagnostic gave** (T11's "without 09:15" figures, the 09:15 bar's weight set to 0 by hand). The only exception is 2026-11-08, the special session: there the first candle, 14:20, now weighs nothing, as per second, and NIFTY's worst gap that day falls from +₹6.48 to +₹1.35 (both at 14:22).
4. **The straddle's close against its VWAP** (straddle-jump's side) now falls on opposite sides in 241 of 23,132 NIFTY minutes, 1.04%, against 303 (1.31%) at T11:
   - 38 of 797 from 09:16 to 09:30, 4.77%, against 85 of 798;
   - 203 of 22,335 from 09:31, 0.91%, against 218.
5. **Single legs** (the CE and the PE at the strike ATM at 10:00, as T11 §3.4):
   - the CE's median absolute gap is ₹0.06 and the PE's ₹0.07 (₹0.35 each at T11);
   - their 99th percentiles are ₹2.11 and ₹2.08 (₹4.20 and ₹4.83).
6. **The per-second side is unchanged.** On all six indices, every trusted minute's per-second VWAP has the same known flag and the same side of its close as at T11: 23,625 of 23,625 minutes each.
7. **The thin chains** (FINNIFTY, MIDCPNIFTY, BANKEX) part from T11's diagnostic on 36, 25 and 13 regular days, where the ATM straddle had no 09:15 price (a leg's candle or the spot's missing), and FINNIFTY and MIDCPNIFTY on 2026-11-08 too (§4).
8. **Straddle-jump both ways** (T11 §5) is not part of this task, and was not run.

## 2. How it was measured

**T11's program**, its two files copied unchanged into this track's `.temp/firstmin/prog/`. Only the package is renamed (`firstmingap`), so its binary does not overwrite T11's in the shared target directory. Built on `falcon`:

```
$ cd .temp/firstmin/prog && CARGO_TARGET_DIR=…/.temp/agents/target flock …/.temp/rust-build.lock nice -n 15 ionice -c 3 cargo build --release --offline
   Compiling ssp-core v0.1.0 (…/.temp/worktrees/firstmin/crates/ssp-core)
   Compiling firstmingap v0.0.0 (…/.temp/worktrees/firstmin/.temp/firstmin/prog)
    Finished `release` profile [optimized] target(s) in 42.79s
$ sha256sum …/release/firstmingap
c583c9b0a3e3cd923ff194e987e829c40409378cd4bc64c75cd03125c46af1ab
$ git diff e848d464 -- crates/ssp-core/src | sha256sum
4a5961e89fdb0e77f6a33f95755790994fcb7a7881fb4ddc7ecdc22df61c528a
```

What the program reads is T11's §2:
- the per-second ATM straddle stamps from `view::straddle_vwap::straddle_stamps`;
- the candle stamps from `CandleMinutes::straddle_stamps`, now under SPEC-36;
- both read with `stamp_by` at every minute end from 09:16 to 15:30.

Its "without 09:15" column zeroes the 09:15 bar and then calls `bar_stamps`, which now applies the rule itself, so here it equals the built column wherever the 09:15 bar had a price.

**Run on `beonedge`.** Only the binary went to `/srv/backup/STRATEGY_SPACE/scratch/firstmin/`, with T11's `run.sh` and `batches.sh`, renamed to `ssp-firstmin-<n>` and `/gap/firstmingap`. They use the same image, mounts and limits:
- `--cpus 1 --memory 1g --cpu-shares 64 --network none --read-only`;
- `nice -n 19` and `ionice -c 3`.

T11's date lists (`both_<U>.txt`) were copied beside them. The runs went after the close, 15 days to a container:

```
$ ssh beonedge 'cd /srv/backup/STRATEGY_SPACE/scratch/firstmin && sh batches.sh NIFTY 0 && sh batches.sh BANKNIFTY 20 && sh batches.sh SENSEX 30 && sh batches.sh FINNIFTY 40 && sh batches.sh MIDCPNIFTY 50 && sh batches.sh BANKEX 60'
batch_NIFTY_00 days=15 secs=11.994906811 D=15 E=0 err=0
…
NIFTY   35126 3648593 ok=91
BANKNIFTY   35126 3962221 ok=91
SENSEX   35126 3682167 ok=91
FINNIFTY   35126 3544404 ok=91
MIDCPNIFTY   30494 3343781 ok=79
BANKEX   30494 2397373 ok=79
```

The 40 containers ran 0.8 to 18.1 s each. They wrote no error output, and the program's self-check passed on all 522 days. Only the six result files came back to `falcon`, about 3.5 MB each; no market data file was copied.

**The figures** come from the following, run in `.temp/firstmin/` on `falcon`:
- T11's `analyse.py` and `table.py`, unchanged;
- three short scripts beside them:
  - `compare.py`, against T11's own result files in `.temp/worktrees/vwapgap/.temp/vwapgap/results/`;
  - `at_open.py`, the first minutes and the unknown ones;
  - `sides.py`, straddle-jump's side by time of day.

## 3. NIFTY

```
$ python3 -I analyse.py results/NIFTY.tsv
days 91 errors 0 self_check Counter({'ok': 91})
expiry agrees on 91 of 91 days; disagree []

== trusted (schema 2): 63 days, minute ends 09:16..15:30
unknown: per-second 376, candle 368
straddle VWAP, candle - second: minutes 23625 known 23249 | |gap| Rs median 0.08 p95 0.39 p99 0.99 | % median 0.036 p95 0.276 p99 0.879 | signed median Rs -0.04 | worst Rs -9.56 (-5.84%) on 2026-10-19 at 09:31
   worst % +19.79% (Rs +0.31) on 2026-11-23 at 15:30
from 10:15 on: minutes 19908 known 19661 | |gap| Rs median 0.07 p95 0.32 p99 0.71 | % median 0.032 p95 0.239 p99 0.813 | signed median Rs -0.03 | worst Rs -2.01 (-1.49%) on 2026-10-19 at 10:15
close vs VWAP side disagrees: 241 of 23132 minutes (1.04%)
   from 10:15: 130 of 19607
ATM strike differs: 326 of 23259 minutes
minute price (candle close - last second): |gap| Rs median 0.25 p95 0.95 worst 17.80 (n 23259)
minute weight (candle / second): median 0.9998 p5 0.9448 p95 1.0571 (n 23195)
single leg CE VWAP at the 10:00 ATM strike: minutes 23625 known 23180 | |gap| Rs median 0.06 p95 0.50 p99 2.11 | % median 0.055 p95 0.361 p99 3.867 | signed median Rs -0.00 | worst Rs +30.57 (+44.15%) on 2026-10-19 at 09:27
single leg PE VWAP at the 10:00 ATM strike: minutes 23625 known 23180 | |gap| Rs median 0.07 p95 0.42 p99 2.08 | % median 0.067 p95 0.375 p99 2.768 | signed median Rs -0.01 | worst Rs -26.56 (-27.70%) on 2026-10-19 at 09:31
where each day's worst gap sits: {'09:16-09:30': 56, '09:31-10:00': 5, '13:01-15:00': 1, '15:01-15:30': 1}
```

**The unknown minutes** add up as follows:
- on candles, 368: the 09:16 minute end on the 62 regular days, and 306 on 2026-11-08;
- per second, 376: the 09:16 minute end on 61 days, 9 on 2026-10-19 and 306 on 2026-11-08.

So on 2026-11-08 the two are now unknown on the same 306 minutes, where T11's candle side was known one minute earlier.

**By time of day**, as T11 §3.2, from the same run's `by_time` lines:

| minute ends | minutes | median abs gap ₹, T11 → now | median abs gap %, T11 → now | worst abs %, T11 → now |
| --- | ---: | --- | --- | --- |
| 09:16–09:30 | 860 | 0.91 → 0.28 | 0.386 → 0.115 | 6.18 → 5.82 |
| 09:31–10:00 | 1,860 | 0.43 → 0.18 | 0.197 → 0.072 | 6.25 → 5.84 |
| 10:01–11:00 | 3,683 | 0.24 → 0.11 | 0.111 → 0.046 | 2.09 → 1.88 |
| 11:01–13:00 | 7,426 | 0.19 → 0.07 | 0.083 → 0.030 | 0.96 → 0.72 |
| 13:01–15:00 | 7,477 | 0.16 → 0.06 | 0.073 → 0.031 | 2.30 → 1.80 |
| 15:01–15:30 | 1,890 | 0.17 → 0.07 | 0.077 → 0.029 | 157.24 → 19.79 |

The 15:01–15:30 worst percent is an expiry afternoon with the straddle near ₹0: +19.79% is ₹0.31 on 2026-11-23 at 15:30.

**The first minutes:**

```
$ python3 -I at_open.py results/NIFTY.tsv
09:16: days 63 per-second known 0 candle known 0
09:17: days 63 per-second known 61 candle known 62 | gap median -0.10 abs median 0.55 positive 28 of 61
09:18: days 63 per-second known 61 candle known 62 | gap median -0.07 abs median 0.39 positive 24 of 61
unknown both 368; known per-second only 0 []; known candle only 8
candle unknown by day: {'2026-11-08': 306, '2026-09-01': 1, '2026-09-02': 1, '2026-09-03': 1}
per-second unknown by day: {'2026-11-08': 306, '2026-10-19': 9, '2026-09-01': 1, '2026-09-02': 1}
2026-11-08: known 69 minutes, abs median 0.32, worst +1.35 at 14:22
$ python3 -I at_open.py …/vwapgap/.temp/vwapgap/results/NIFTY.tsv      (T11)
09:16: days 63 per-second known 0 candle known 62
09:17: days 63 per-second known 61 candle known 62 | gap median +0.94 abs median 2.09 positive 40 of 61
…
2026-11-08: known 69 minutes, abs median 0.18, worst +6.48 at 14:22
```

The 09:17 gap's sign is now balanced, 28 positive of 61, where T11's leaned up, 40 of 61. The 09:15 candle's weight was what lifted the candle VWAP above the per-second one. On 2026-11-08 the median absolute gap rose from ₹0.18 to ₹0.32 while the worst fell from ₹6.48 to ₹1.35. The session's first minute no longer pulls the line, and the day's other minutes now carry it alone.

**Straddle-jump's side by time:**

```
$ python3 -I sides.py results/NIFTY.tsv
09:16-09:30: 38 of 797 (4.77%)
09:31-15:30: 203 of 22335 (0.91%)
$ python3 -I sides.py …/vwapgap/.temp/vwapgap/results/NIFTY.tsv      (T11)
09:16-09:30: 85 of 798 (10.65%)
09:31-15:30: 218 of 22335 (0.98%)
```

**Without the two irregular days:**

```
$ python3 -I table.py NIFTY "NIFTY:2026-10-19,2026-11-08" BANKNIFTY FINNIFTY MIDCPNIFTY SENSEX "SENSEX:2026-09-18,2026-09-21,2026-09-22,2026-09-23,2026-09-24" BANKEX
```

The NIFTY rows of that table, the second without 2026-10-19 and 2026-11-08, are in §4.

## 4. Every index (trusted days only)

The same `table.py` command as above:

| underlying | days | minutes known both | known on one side only | abs gap ₹ median / p95 / p99 | abs gap % median / p95 / p99 | worst ₹ (%) | side differs, % of minutes | ATM differs, % of minutes |
| --- | ---: | ---: | ---: | --- | --- | --- | ---: | ---: |
| NIFTY | 63 | 23,249 | 8 | 0.08 / 0.39 / 0.99 | 0.036 / 0.276 / 0.879 | −9.56 (−5.84%) 2026-10-19 09:31 | 1.04 | 1.40 |
| NIFTY without 2026-10-19 and 2026-11-08 | 61 | 22,814 | 0 | 0.08 / 0.35 / 0.74 | 0.035 / 0.241 / 0.475 | −5.50 (−1.59%) 2026-10-21 09:17 | 1.04 | 1.40 |
| BANKNIFTY | 63 | 23,249 | 8 | 0.34 / 1.84 / 7.32 | 0.027 / 0.188 / 0.597 | −29.98 (−1.72%) 2026-11-11 11:42 | 2.09 | 2.64 |
| FINNIFTY | 63 | 22,045 | 896 | 0.87 / 11.38 / 22.03 | 0.137 / 1.761 / 3.253 | +30.61 (+4.11%) 2026-11-05 15:02 | 4.77 | 12.05 |
| MIDCPNIFTY | 63 | 23,185 | 49 | 0.20 / 1.09 / 3.52 | 0.066 / 0.307 / 0.906 | −13.57 (−4.15%) 2026-10-19 09:28 | 2.90 | 2.17 |
| SENSEX | 63 | 21,379 | 1,878 | 0.26 / 13.09 / 31.97 | 0.037 / 2.311 / 5.343 | +53.61 (+11.66%) 2026-09-23 10:17 | 2.59 | 7.68 |
| SENSEX without 2026-09-18 to 09-24 | 58 | 19,883 | 1,504 | 0.24 / 1.30 / 5.76 | 0.034 / 0.197 / 1.348 | +42.27 (+45.52%) 2026-11-05 15:28 | 1.50 | 2.03 |
| BANKEX | 63 | 12,036 | 3,010 | 4.00 / 53.45 / 98.76 | 0.393 / 3.831 / 5.023 | −146.63 (no %) 2026-11-16 15:10 | 6.12 | 11.25 |

The table's "without 09:15" column equals the median and p99 columns now, and is left out. Against T11 §4, the medians and 99th percentiles in rupees moved as follows:

| underlying | T11 as built | T11's diagnostic, 09:15 by the clock | built now, first priced minute |
| --- | --- | --- | --- |
| NIFTY | 0.19 / 2.31 | 0.08 / 1.00 | 0.08 / 0.99 |
| BANKNIFTY | 0.64 / 10.91 | 0.34 / 7.39 | 0.34 / 7.32 |
| FINNIFTY | 0.88 / 25.38 | 0.92 / 25.15 | 0.87 / 22.03 |
| MIDCPNIFTY | 0.24 / 3.24 | 0.19 / 2.97 | 0.20 / 3.52 |
| SENSEX | 0.63 / 33.34 | 0.26 / 31.97 | 0.26 / 31.97 |
| BANKEX | 4.00 / 513.02 | 4.00 / 513.02 | 4.00 / 98.76 |

**Where the built rule and T11's diagnostic part:**

```
$ python3 -I compare.py …/vwapgap/.temp/vwapgap/results NIFTY BANKNIFTY FINNIFTY MIDCPNIFTY SENSEX BANKEX
NIFTY: trusted minutes 23625; built gap equals T11's without-09:15 diagnostic on 23556; differs on 69 minutes over days {'2026-11-08': 69}
   candle VWAP known (as built at T11, now): {(False, False): 376, (True, True): 23249}
   per-second VWAP's known flag and close-vs-VWAP side unchanged on 23625 of 23625
BANKNIFTY: … differs on 69 minutes over days {'2026-11-08': 69} … unchanged on 23625 of 23625
FINNIFTY: … built gap equals T11's without-09:15 diagnostic on 10484; differs on 13141 minutes over days {…37 days…} candle VWAP known (as built at T11, now): {(False, False): 1489, (True, False): 91, (True, True): 22045} … unchanged on 23625 of 23625
MIDCPNIFTY: … equals on 14254; differs on 9371 minutes over days {…26 days…} {(False, False): 423, (True, False): 17, (True, True): 23185} … unchanged on 23625 of 23625
SENSEX: … differs on 69 minutes over days {'2026-11-08': 69} … unchanged on 23625 of 23625
BANKEX: … equals on 19236; differs on 4389 minutes over days {…13 days…} {(False, False): 11260, (True, False): 329, (True, True): 12036} … unchanged on 23625 of 23625
```

The rule and the diagnostic part in two places:
- **NIFTY, BANKNIFTY and SENSEX** part from the diagnostic only on 2026-11-08, the special session (§1 item 3).
- **The thin chains** part from it on whole days: FINNIFTY on 37, MIDCPNIFTY on 26 and BANKEX on 13, 2026-11-08 among the first two's.
  - On those days the ATM straddle has no 09:15 price: a leg's candle or the spot's is missing. That is the only way the two can part, since the diagnostic zeroes the 09:15 bar and the built rule the first priced one. The diagnostic then weighs the first priced candle; the built rule, as per second, does not.
  - The candle VWAP is unknown on a few minutes it was known at T11: 91 on FINNIFTY, 17 on MIDCPNIFTY and 329 on BANKEX, all after such a first priced candle that weighed alone.

## 5. What still differs between the two, and why

The first minute was most of the gap. What is left is in the data, not in the formula:
- **The minute's price.** The candle's close against the archive's last second: median ₹0.25, 95th percentile ₹0.95 (§3, unchanged from T11).
- **The minute's weight.** The candle's volume against the change in cumulative volume per second: median ratio 0.9998, 5th to 95th percentile 0.945 to 1.057 (unchanged).
- **The ATM strike**, in 326 of 23,259 NIFTY minutes (unchanged).
- **The archive's own gaps**, such as 2026-10-19's start at 09:23:17. Here the candle side holds minutes the archive lacks; this is rule 5, not an error.

**One difference in the formula remains, for a straddle on a thin chain.** Per second, a straddle has a price once both legs have traded that day, from their last trades. A candle minute has a price only when both legs trade in that minute (SPEC-25, SIM-36: the candle's close, never carried, rule 5). So when the two legs first trade in different minutes, the minute that weighs nothing can differ. Per second it is the minute by which both have traded; on candles, the first minute both trade together.
- This never arose on NIFTY, BANKNIFTY or SENSEX: there the built rule equals the clock diagnostic on every regular day.
- On FINNIFTY, MIDCPNIFTY and BANKEX it is one of the causes of §4's differences. How much of their gap it explains was not split out.
- Mirroring it exactly would need each candle minute to know whether both its legs had traded earlier that day. That is not built (rule 13): a single leg already matches per second exactly, and the thin chains' gaps are dominated by their untraded minutes (T11 §4).

## 6. Not checked, and why

- **Straddle-jump both ways** (T11 §5) waits for the test stack, as T11's does, and is not this task's.
- **A fixed strike's `straddle_vwap`, futures' and stocks' VWAPs** were not measured on `beonedge`, as at T11. Fixture tests cover them:
  - `tests/unit/core/candles/minutes_per_second.rs` reads a candle day's ATM and fixed-strike straddle VWAPs and both legs' through a `View` and through a per-second day made of the same minutes, at every minute, and finds them equal;
  - `stock_traded.rs` and `ohlc_stock_volume.rs` give a stock's VWAP its first minute unweighted.
- **The 28 schema-1 NIFTY days** are printed by `analyse.py` but not compared, as at T11 (row 28).

## 7. Cost

- **On `beonedge`**, after the close:
  - 40 throwaway containers, `ssp-firstmin-1` to `-7`, `-21` to `-27`, `-31` to `-37`, `-41` to `-47`, `-51` to `-56` and `-61` to `-66`, each 0.8 to 18.1 s, under T11's limits;
  - the only place written was `/srv/backup/STRATEGY_SPACE/scratch/firstmin/`, 43 MB: the 3.2 MB binary, the two scripts, the date lists and the result files;
  - `docker ps -a` listed no `ssp-firstmin` container afterwards.
- **On `falcon`**, one release build under the build lock into `.temp/agents/target`. The six result files (20 MB) are in the track's `.temp/firstmin/results/`.

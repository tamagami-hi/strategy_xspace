# E2 T11: the VWAP gap between candles and seconds (2026-12-15)

**What this is.** SPEC-25 lets a candle (`ohlc`) run read `vwap()` and `straddle_vwap()`, worked from the FYERS minute candles through the shared VWAP code. Before a candle result is trusted, it asks for two measurements on the days both sources hold:
- the gap between the candle VWAP and the per-second VWAP, in rupees and as a percent of the straddle;
- a VWAP strategy, straddle-jump, run both ways over those days, trade by trade.

This report gives both. Every number sits beside the command that produced it (rule 19).

**The code measured** is `main` at `d6ccb00e`, which holds SPEC-25 (`f66dfcba`, E2 T10) and SIM-36 (`4a9b8aac`, a candle minute's VWAP price is its close). Straddle-jump ran on the test stack's `0.1.1-dev.1766.g9d5b311c5` (`main`'s `9d5b311c`), which holds both too. Neither has SPEC-36 (§1 item 2).

## 1. The findings in short

1. **NIFTY, the 63 trusted days** (2026-09-01 to 2026-12-02, schema 2) are the days a per-second run uses. On them the candle ATM straddle VWAP sits close to the per-second one:
   - the median gap is ₹0.19, or 0.086% of the straddle;
   - the 95th percentile is ₹1.13 (0.64%) and the 99th ₹2.31 (1.60%);
   - the worst is −₹10.23 (−6.25%), on 2026-10-19 at 09:31.
2. **Most of the gap is one difference in the formula, not in the data: the first minute.** The per-second VWAP gives the session's first minute no weight (UI-9: it has no reading before 09:15). The candle VWAP weighs the 09:15 candle by its own volume.
   - With the 09:15 candle unweighted, the median gap falls from ₹0.19 to ₹0.08 and the 99th percentile from ₹2.31 to ₹1.00.
   - 59 of the 63 days have their worst gap between 09:16 and 09:30.
   - At 09:16 the candle VWAP is already known (62 of 63 days), while the per-second one is still unknown (0 of 63).
   - This was put to the operator as Q-121 (tally, group `engine`). They answered on 2026-12-15, "Q121 yes 1st min no weight", recorded as **SPEC-36**: a candle run's `vwap()` and `straddle_vwap()` give the 09:15 candle no weight, as the per-second VWAP does.
   - E2 T12 (track `firstmin`) builds SPEC-36 and re-measures the gap in its own report beside this one. Every figure here is the build as it stood: `d6ccb00e` for the gap, and `0.1.1-dev.1766` on the test stack for straddle-jump, with the 09:15 candle weighted. The "without 09:15" figures are this report's diagnostic, not SPEC-36's build.
3. **Straddle-jump compares the straddle's close with its VWAP.** That comparison falls on opposite sides in the two sources in 303 of 23,133 NIFTY minutes (1.31%):
   - 85 of 798 between 09:16 and 09:30 (10.7%);
   - 218 of 22,335 from 09:31 to 15:30 (0.98%).
4. **The other large gaps come from the data:**
   - On 2026-10-19 the archive's first frame is at 09:23:17. The per-second VWAP misses 09:15 to 09:23, which the candles hold.
   - The 2026-11-08 special session opened at 14:20, and its first minute differs as 09:15 does on other days.
   - On expiry afternoons the straddle falls toward ₹0, so a few paise make a large percent: +157% on ₹0.55 on 2026-10-27 at 15:30.
5. **The 28 schema-1 NIFTY days (2026-07-23 to 2026-08-31) are not comparable.** Their per-second strike axis is untrusted (row 28):
   - the median gap is ₹0.90, the 95th percentile ₹16.95 and the worst −₹68.83;
   - 4 of the days have no per-second straddle VWAP at all.
   Per-second runs leave these days out, and so does every figure above.
6. **The other indices** (§4): BANKNIFTY and MIDCPNIFTY are close to NIFTY in percent. SENSEX, FINNIFTY and BANKEX are not, because of their candle files:
   - SENSEX: on 5 days the candle chain holds 6 strikes, and on 4 more days the candle ATM is unknown all day;
   - FINNIFTY and BANKEX: thin chains, with many minutes untraded.
7. **Straddle-jump both ways** (§5, test stack `0.1.1-dev.1766`, the candle run on the VWAP before SPEC-36):
   - **On seconds:** 39 positions, net −₹2,290.92, the same as D56's study.
   - **On candles:** 38 positions, net −₹26,774.44.
   - **The entries agree.** 37 of 39 days have a candle position on the same side, a median of 1 s apart. 5 entries came 2 to 9 minutes early on the candle VWAP's side difference.
   - **The exits make the gap.** All 35 candle stop or trail exits fired at the s+30 frame, with the sold leg at its minute high and the bought leg at its low (SIM-33). On 10 days that stopped a position the per-second run held to its trail or to 15:10, for −₹23,636.57 of the −₹24,483.52 difference. This is put as Q-129.

## 2. How it was measured

**A one-off program on `ssp-core`**, kept unlanded in the track's `.temp/vwapgap/prog/` (2 files, 283 lines). For each underlying and day it does the following:

- **Per-second side.** It opens the archive day with `DayColumns::open` (LTP and volume) and takes the ATM straddle's minute stamps from `view::straddle_vwap::straddle_stamps(day, StraddleOf::Atm)`. That is the function a per-second run's `straddle_vwap("atm")` reads (`View::track_straddle_vwap`).
- **Candle side.** It reads the FYERS 1-minute chain file with `candles::read::read_chain` at `candles::path_source::chain_place`, as a candle run does. It then takes `CandleMinutes::of(&day).straddle_stamps(StraddleOf::Atm)`, the function a candle run's `straddle_vwap("atm")` reads.
- **A self-check.** The program rebuilds the candle bars itself with `candles::minutes::straddle_bar` and feeds them to `view::vwap::bar_stamps`. Its stamps must equal `CandleMinutes`'s: `self_check=ok` on all 522 days of the six indices (91 each for NIFTY, BANKNIFTY, FINNIFTY and SENSEX; 79 each for MIDCPNIFTY and BANKEX).
  - The same bars, with the 09:15 bar's weight set to 0, give the "without 09:15" figures.
  - These figures are a diagnostic, not a path any run takes.
- **At each minute end from 09:16 to 15:30** (375 minutes), it reads both with `view::vwap::stamp_by(stamps, end)`. That is what a run reads at the minute's closing frame (s+60). On candles the s+15, s+30 and s+45 frames read the previous minute's stamp (SPEC-25). Per second, every second before a minute's end reads it too. So the two are compared where each changes.
- **The gap** is the candle VWAP less the per-second VWAP, in rupees.
- **The percent** is the gap over the per-second ATM straddle at the minute's last priced second (`view::straddle::straddle_at` at `atm_strike`).
- **The side** is the sign of the straddle's last price less its VWAP, per second and on candles. Straddle-jump's entry reads that side.
- **The single legs** are `vwap()` of the CE and the PE at the strike that was ATM at 10:00 per second:
  - per second, through `view::vwap::minute_stamps` over the leg's samples, as `PriceSeries::Option`'s samples are built (8 lines copied, since `all_samples` is private);
  - on candles, through `CandleMinutes::option_stamps`.
- **Two diagnostics are the program's own arithmetic, not `ssp-core`'s:**
  - the per-second minute weight: the change in each leg's cumulative volume over the minute at the minute's ATM strike, the smaller of the two;
  - the candle-to-second weight ratio built from it.
- **Unknown stays unknown** (rule 5): a minute where either VWAP is unknown counts as unknown and enters no statistic.

**Built on `falcon`, run on `beonedge`.** The build:

```
$ cd .temp/vwapgap/prog && CARGO_TARGET_DIR=…/.temp/agents/target flock …/.temp/rust-build.lock nice -n 15 ionice -c 3 cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 0.80s
$ sha256sum …/release/vwapgap
1a5f101da8a5546362df40a3e94e8b57836b1fb2db3df88b1c2b6329c5e4e3fc
```

Only the binary went to `/srv/backup/STRATEGY_SPACE/scratch/vwapgap/`, with its run helper, `$G` below:

```
$ ssh beonedge 'cat /srv/backup/STRATEGY_SPACE/scratch/vwapgap/run.sh'
n=$1; shift
exec nice -n 19 docker run --rm --name ssp-vwapgap-$n --user 10001:10001 --network none --cpus 1 --cpu-shares 64 --memory 1g --read-only \
  --entrypoint /usr/bin/nice \
  -v /srv/backup/STRATEGY_SPACE/scratch/vwapgap/vwapgap:/gap/vwapgap:ro \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/archive:ro \
  -v /srv/data/DATA_DOWNLOADER/OHLC/1MIN:/ohlc/1MIN:ro \
  ssp-app:0.1.1-dev.1380.gb8ba1498a.dirty -n 19 /gap/vwapgap /archive /ohlc "$@"
```

**The days both sources hold** come from the file names only:

```
$ ssh beonedge 'cd /srv/data/DATA_DOWNLOADER && for u in NIFTY …; do ls ARCHIVE/INDICES/$u/ | grep -v "\.p[0-9]" …; ls OHLC/1MIN/CHAIN/$ex/$u/2026/ …; comm -12 …; done'
NIFTY archive=99 candles2026=227 both=91 first=2026-07-23 last=2026-12-02
BANKNIFTY archive=99 candles2026=227 both=91 first=2026-07-23 last=2026-12-02
FINNIFTY archive=99 candles2026=227 both=91 first=2026-07-23 last=2026-12-02
MIDCPNIFTY archive=87 candles2026=227 both=79 first=2026-08-10 last=2026-12-02
SENSEX archive=99 candles2026=227 both=91 first=2026-07-23 last=2026-12-02
BANKEX archive=87 candles2026=227 both=79 first=2026-08-10 last=2026-12-02
```

**The runs** went 15 days to a container (`batches.sh`: `split -l 15`, then `$G <n> <UNDERLYING> <dates…>` and a 5 s pause), each 1 to 17 s long, while the market was open:

```
$ ssh beonedge 'cd …/scratch/vwapgap && … sh run.sh $i NIFTY $(cat $b) …'
batch_NIFTY_00 days=15 secs=10.540721699 D=15 E=0 err=0
…
batch_NIFTY_06 days=1 secs=1.093889805 D=1 E=0 err=0
  35126 3622595 NIFTY.tsv
91                                  (days with self_check=ok)
$ ssh beonedge '… sh batches.sh BANKNIFTY 20 && sh batches.sh SENSEX 30 && sh batches.sh FINNIFTY 40 && sh batches.sh MIDCPNIFTY 50 && sh batches.sh BANKEX 60'
BANKNIFTY   35126 3942760 ok=91
SENSEX   35126 3670214 ok=91
FINNIFTY   35126 3550483 ok=91
MIDCPNIFTY   30494 3334272 ok=79
BANKEX   30494 2419947 ok=79
```

**What came back to `falcon`:**
- the six result files, about 3.5 MB each: per-minute gaps, signs and ratios;
- one per-day line with the expiry each source names, the candle chain's width and the median per-second straddle.

No market data file was copied. The figures below come from `python3 -I .temp/vwapgap/analyse.py results/<U>.tsv [--days]` and `python3 -I .temp/vwapgap/table.py …`.

## 3. NIFTY

### 3.1 Over the days

```
$ python3 -I analyse.py results/NIFTY.tsv
days 91 errors 0 self_check Counter({'ok': 91})
expiry agrees on 91 of 91 days; disagree []

== trusted (schema 2): 63 days, minute ends 09:16..15:30
unknown: per-second 376, candle 305
straddle VWAP, candle - second: minutes 23625 known 23249 | |gap| Rs median 0.19 p95 1.13 p99 2.31 | % median 0.086 p95 0.640 p99 1.600 | signed median Rs +0.16 | worst Rs -10.23 (-6.25%) on 2026-10-19 at 09:31
   worst % +157.24% (Rs +0.55) on 2026-10-27 at 15:30
straddle VWAP, candle without its 09:15 minute - second: … | |gap| Rs median 0.08 p95 0.39 p99 1.00 | % median 0.036 p95 0.277 p99 0.885 | signed median Rs -0.04 | worst Rs -9.56 (-5.84%) on 2026-10-19 at 09:31
from 10:15 on: minutes 19908 known 19661 | |gap| Rs median 0.18 p95 0.76 p99 1.35 | % median 0.080 p95 0.570 p99 1.208 | signed median Rs +0.16 | worst Rs +6.48 (+2.21%) on 2026-11-08 at 14:22
close vs VWAP side disagrees: 303 of 23133 minutes (1.31%)
   from 10:15: 139 of 19607
ATM strike differs: 326 of 23259 minutes
minute price (candle close - last second): |gap| Rs median 0.25 p95 0.95 worst 17.80 (n 23259)
minute weight (candle / second): median 0.9998 p5 0.9448 p95 1.0571 (n 23195)
where each day's worst gap sits: {'09:16-09:30': 59, '09:31-10:00': 1, '10:01-11:00': 1, '11:01-13:00': 1, '13:01-15:00': 1}
```

**The unknown minutes** add up as follows:
- per second, 376: the 09:16 minute end on 61 days, 9 on 2026-10-19 and 306 on 2026-11-08;
- on candles, 305, all on 2026-11-08, when the special session ran from 14:20.

**The gap leans one way.** The signed median gap is +₹0.16, so the candle VWAP sits a little above the per-second one. Without the 09:15 candle it is −₹0.04. So weighing the 09:15 minute mostly lifts the candle VWAP: the gap at 09:17 is positive on 40 of 61 days (§3.3).

**Without the two irregular days** (2026-10-19's late capture and 2026-11-08's special session), the figures move little:

```
$ python3 -I - <<'EOF' … summary('trusted minus 10-19 and 11-08', …) …
trusted minus 10-19 and 11-08: minutes 22761 | |gap| Rs median 0.19 p95 1.03 p99 2.07 | % median 0.086 p95 0.580 p99 1.225 | worst Rs -8.38 (-4.19%) on 2026-11-23 at 09:18
   from 09:31: | |gap| Rs median 0.19 p95 0.81 p99 1.57 | % median 0.083 p95 0.547 p99 0.938 | worst Rs +3.22 (+1.65%) on 2026-11-09 at 09:31
   no0915 from 09:31: | |gap| Rs median 0.07 p95 0.32 p99 0.52 | % median 0.034 p95 0.225 p99 0.424 | worst Rs +1.43 (+0.56%) on 2026-10-09 at 09:32
at 15:00: n 63 median |gap| Rs 0.1672 max 1.335 median % 0.0723
```

### 3.2 By time of day (the 63 trusted days)

| minute ends | minutes | median abs gap ₹ | median abs gap % | worst abs % | without 09:15: median ₹ / % / worst % |
| --- | ---: | ---: | ---: | ---: | --- |
| 09:16–09:30 | 860 | 0.91 | 0.386 | 6.18 | 0.28 / 0.115 / 5.82 |
| 09:31–10:00 | 1,860 | 0.43 | 0.197 | 6.25 | 0.18 / 0.072 / 5.84 |
| 10:01–11:00 | 3,683 | 0.24 | 0.111 | 2.09 | 0.11 / 0.046 / 1.88 |
| 11:01–13:00 | 7,426 | 0.19 | 0.083 | 0.96 | 0.07 / 0.030 / 0.72 |
| 13:01–15:00 | 7,477 | 0.16 | 0.073 | 2.30 | 0.06 / 0.031 / 2.21 |
| 15:01–15:30 | 1,890 | 0.17 | 0.077 | 157.24 | 0.07 / 0.029 / 19.79 |

The gap is largest just after the open and falls through the day. The VWAP is a running sum from 09:15, so an opening difference is diluted as the day's volume grows. The 15:01–15:30 worst percents are expiry afternoons with a straddle near ₹0. Every minute with an absolute gap above 5% of the straddle:
- 2026-10-19 from 09:29 to 09:38, between −5.0% and −6.2%, after the late capture;
- expiry afternoons, each under ₹1.40 in rupees: 2026-10-19 at 15:30 (+12.5%), 2026-10-27 at 15:29 and 15:30 (to +157%), 2026-11-09 at 15:29 and 15:30 (to +7.8%), and 2026-11-23 at 15:29 and 15:30 (to +38.0%).

### 3.3 Why the two differ

- **The first minute** (§1 item 2). The median gap at 09:17 is +₹0.94, and 40 of 61 days are positive. Its absolute median is ₹2.09, and ₹0.55 without the 09:15 candle.
- **The archive's late start on 2026-10-19.** The Q260 scan (`.temp/studies/q260-gaps/gaps.jsonl`) gives `"chain_first":"09:23:17"` for every index that day. The per-second VWAP is known from 09:25, since the first minute with frames weighs nothing. The candle VWAP also holds the 09:15–09:23 minutes, and from 09:27 to 09:48 it sits ₹5 to ₹10.23 below the per-second one. This is rule 5 at work, not an error on either side.
- **The minute's price.** The candle close less the per-second last price has an absolute median of ₹0.25, a 95th percentile of ₹0.95 and a worst of ₹17.80. The candle close is the last trade; the archive samples the LTP once a second.
- **The minute's weight.** The candle volume over the per-second volume change has a median of 0.9998, with 5th to 95th percentiles of 0.945 to 1.057. The inventory's check (e) found the same: per-minute volume within about 11%.
- **The ATM strike** differs in 326 of 23,259 minutes (1.4%). The candle path takes ATM from the minute's spot close; the per-second path takes it from the last priced second's spot. Where those two spots fall was not checked minute by minute.
- **The expiry.** Both sources name the same expiry on all 91 days.

### 3.4 Single legs (`vwap()` of the CE and the PE at the 10:00 ATM strike)

```
single leg CE VWAP at the 10:00 ATM strike: minutes 23625 known 23180 | |gap| Rs median 0.35 p95 1.84 p99 4.20 | % median 0.294 p95 1.782 p99 5.424 | signed median Rs -0.07 | worst Rs +34.72 (+12.79%) on 2026-11-23 at 09:18
single leg PE VWAP at the 10:00 ATM strike: minutes 23625 known 23180 | |gap| Rs median 0.35 p95 2.10 p99 4.83 | % median 0.338 p95 1.983 p99 4.238 | signed median Rs +0.15 | worst Rs -28.97 (-30.21%) on 2026-10-19 at 09:31
   CE from 10:15: |gap| Rs median 0.30 p95 1.39 p99 2.42 | % median 0.260 p95 1.239 p99 4.457 | worst Rs +4.63 (+5.46%) on 2026-10-19 at 10:15
   PE from 10:15: |gap| Rs median 0.32 p95 1.56 p99 2.54 | % median 0.300 p95 1.339 p99 3.256 | worst Rs -4.96 (-7.46%) on 2026-10-19 at 10:15
```

Here the percent is of the leg's own per-second VWAP. A single leg's gap is larger than the straddle's in both rupees and percent; why was not split out. The first minute and 2026-10-19's late start again give the worst gaps.

### 3.5 Per day (the 63 trusted days)

Gaps are in rupees, candle less second, over the minute ends 09:16 to 15:30:
- **Side differs** counts the minutes where the close-vs-VWAP side disagrees, of the minutes where both are known.
- **Median straddle** is the per-second ATM straddle's median over the day.

```
$ python3 -I analyse.py results/NIFTY.tsv --days | awk -F'\t' '/^2026-/ && $2=="false" …'
```

| date | median abs gap ₹ | median abs gap % | worst gap ₹ (%) at | worst without 09:15 ₹ at | side differs | median straddle ₹ |
| --- | ---: | ---: | --- | --- | ---: | ---: |
| 2026-09-01 | 0.06 | 0.081 | +0.93 (+1.05%) at 09:17 | -0.39 at 09:51 | 7/373 | 74.05 |
| 2026-09-02 | 0.12 | 0.044 | -2.91 (-1.01%) at 09:17 | -0.50 at 09:17 | 0/373 | 276.70 |
| 2026-09-03 | 0.01 | 0.005 | +2.88 (+1.34%) at 09:18 | +2.38 at 09:18 | 16/373 | 223.65 |
| 2026-09-04 | 0.66 | 0.339 | +8.14 (+4.05%) at 09:17 | +1.24 at 09:21 | 8/373 | 193.15 |
| 2026-09-07 | 0.18 | 0.116 | -1.50 (-1.04%) at 09:17 | -0.50 at 09:17 | 7/373 | 149.55 |
| 2026-09-08 | 0.08 | 0.106 | -0.86 (-0.87%) at 09:17 | -0.55 at 09:17 | 1/373 | 82.05 |
| 2026-09-09 | 0.19 | 0.075 | +1.53 (+0.57%) at 09:17 | +1.60 at 09:17 | 3/373 | 253.70 |
| 2026-09-10 | 0.09 | 0.042 | +2.30 (+0.98%) at 09:17 | -0.85 at 09:17 | 10/373 | 220.80 |
| 2026-09-11 | 0.10 | 0.046 | +2.09 (+0.98%) at 09:17 | -0.40 at 09:23 | 8/373 | 209.40 |
| 2026-09-15 | 0.17 | 0.174 | -0.51 (-0.40%) at 10:17 | -0.30 at 09:17 | 4/373 | 102.60 |
| 2026-09-16 | 0.24 | 0.076 | -3.28 (-1.01%) at 09:17 | +1.75 at 09:17 | 6/373 | 319.75 |
| 2026-09-17 | 0.51 | 0.215 | -1.12 (-0.40%) at 09:17 | +0.55 at 09:17 | 0/373 | 247.15 |
| 2026-09-18 | 0.08 | 0.041 | +0.94 (+0.44%) at 09:17 | +1.13 at 09:20 | 2/373 | 200.40 |
| 2026-09-21 | 0.26 | 0.193 | +2.35 (+1.57%) at 09:18 | +0.17 at 09:18 | 1/373 | 136.60 |
| 2026-09-22 | 0.15 | 0.180 | -1.69 (-1.58%) at 09:17 | -0.12 at 09:25 | 4/373 | 85.55 |
| 2026-09-23 | 0.15 | 0.064 | +0.95 (+0.39%) at 09:19 | +0.15 at 09:42 | 1/372 | 230.60 |
| 2026-09-24 | 0.08 | 0.032 | +2.45 (+1.10%) at 09:17 | +0.50 at 09:17 | 10/373 | 232.85 |
| 2026-09-25 | 0.24 | 0.113 | +2.14 (+0.93%) at 09:20 | +1.21 at 09:20 | 13/373 | 216.55 |
| 2026-09-28 | 0.18 | 0.102 | +1.23 (+0.70%) at 09:24 | +1.00 at 09:24 | 10/373 | 175.05 |
| 2026-09-29 | 0.11 | 0.100 | +2.38 (+1.81%) at 09:17 | -0.15 at 15:28 | 6/373 | 110.25 |
| 2026-09-30 | 0.22 | 0.079 | +3.94 (+1.23%) at 09:17 | +0.85 at 09:17 | 6/373 | 283.90 |
| 2026-10-01 | 0.07 | 0.028 | +1.37 (+0.53%) at 09:17 | +1.10 at 09:17 | 2/373 | 261.40 |
| 2026-10-05 | 0.04 | 0.022 | +1.37 (+0.72%) at 09:17 | +0.25 at 09:17 | 8/373 | 195.40 |
| 2026-10-06 | 0.13 | 0.130 | +2.66 (+2.02%) at 09:17 | +0.58 at 09:22 | 1/373 | 90.20 |
| 2026-10-07 | 0.16 | 0.054 | +0.47 (+0.15%) at 09:17 | -0.45 at 09:17 | 2/373 | 295.25 |
| 2026-10-08 | 0.08 | 0.029 | -1.98 (-0.70%) at 09:17 | +0.66 at 09:18 | 5/373 | 283.40 |
| 2026-10-09 | 0.07 | 0.031 | +3.34 (+1.31%) at 09:17 | +4.80 at 09:17 | 7/373 | 244.85 |
| 2026-10-12 | 0.15 | 0.082 | -1.07 (-0.53%) at 09:28 | +0.27 at 09:24 | 3/373 | 184.40 |
| 2026-10-13 | 0.34 | 0.443 | -4.43 (-3.08%) at 09:17 | +1.31 at 09:21 | 2/373 | 79.95 |
| 2026-10-14 | 0.27 | 0.095 | +0.91 (+0.29%) at 09:24 | +1.45 at 09:17 | 3/373 | 289.75 |
| 2026-10-15 | 0.17 | 0.064 | +2.90 (+1.08%) at 09:17 | +1.50 at 09:17 | 11/373 | 261.60 |
| 2026-10-16 | 0.13 | 0.060 | -4.05 (-1.66%) at 09:17 | +0.81 at 09:18 | 0/373 | 205.50 |
| 2026-10-19 | 1.04 | 1.132 | -10.23 (-6.25%) at 09:31 | -9.56 at 09:31 | 4/365 | 107.40 |
| 2026-10-21 | 0.26 | 0.072 | -5.75 (-1.66%) at 09:17 | -5.50 at 09:17 | 14/373 | 341.90 |
| 2026-10-22 | 0.22 | 0.071 | -7.12 (-2.02%) at 09:17 | -1.86 at 09:18 | 7/373 | 313.30 |
| 2026-10-23 | 0.04 | 0.011 | +2.67 (+0.85%) at 09:18 | +2.04 at 09:18 | 2/373 | 303.50 |
| 2026-10-26 | 0.14 | 0.062 | -3.36 (-1.22%) at 09:17 | -2.35 at 09:17 | 10/373 | 233.70 |
| 2026-10-27 | 0.60 | 0.692 | +0.71 (+0.76%) at 12:39 | -0.71 at 09:19 | 2/373 | 96.10 |
| 2026-10-28 | 0.76 | 0.202 | +2.38 (+0.56%) at 09:17 | +0.45 at 09:17 | 6/373 | 374.00 |
| 2026-10-29 | 1.31 | 0.438 | +1.80 (+0.54%) at 09:22 | +0.75 at 09:17 | 0/373 | 297.60 |
| 2026-10-30 | 0.18 | 0.071 | +1.67 (+0.58%) at 09:17 | -0.47 at 09:32 | 5/373 | 255.80 |
| 2026-11-02 | 0.20 | 0.111 | +1.34 (+0.64%) at 09:17 | +0.95 at 09:17 | 0/373 | 176.25 |
| 2026-11-03 | 0.09 | 0.093 | +0.82 (+0.62%) at 09:17 | -0.95 at 09:17 | 3/373 | 100.10 |
| 2026-11-04 | 0.27 | 0.081 | +2.40 (+0.64%) at 09:17 | -0.55 at 09:41 | 0/373 | 354.80 |
| 2026-11-05 | 0.21 | 0.070 | -0.85 (-0.27%) at 09:17 | -0.95 at 09:17 | 2/321 | 299.15 |
| 2026-11-06 | 0.14 | 0.044 | +0.90 (+0.26%) at 09:17 | +0.95 at 09:17 | 2/373 | 331.20 |
| 2026-11-08 | 0.18 | 0.059 | +6.48 (+2.21%) at 14:22 | +6.48 at 14:22 | 1/68 | 312.45 |
| 2026-11-09 | 0.76 | 0.648 | +5.80 (+2.79%) at 09:21 | +1.05 at 09:17 | 2/373 | 130.70 |
| 2026-11-11 | 0.15 | 0.032 | +4.11 (+0.87%) at 09:17 | -0.41 at 09:18 | 11/373 | 467.85 |
| 2026-11-12 | 0.27 | 0.073 | +3.22 (+0.75%) at 09:17 | -0.87 at 09:18 | 1/373 | 383.55 |
| 2026-11-13 | 0.24 | 0.080 | +4.11 (+1.21%) at 09:18 | -0.45 at 09:27 | 1/373 | 297.90 |
| 2026-11-16 | 0.18 | 0.099 | -1.09 (-0.47%) at 09:18 | -1.33 at 09:18 | 0/373 | 183.70 |
| 2026-11-17 | 0.52 | 0.589 | +2.69 (+2.21%) at 09:22 | -1.25 at 09:17 | 0/373 | 93.50 |
| 2026-11-18 | 0.44 | 0.128 | +5.53 (+1.50%) at 09:17 | -0.56 at 09:18 | 1/373 | 343.40 |
| 2026-11-19 | 0.68 | 0.243 | +4.02 (+1.34%) at 09:17 | -0.22 at 09:20 | 9/373 | 278.80 |
| 2026-11-20 | 0.18 | 0.071 | -6.95 (-2.44%) at 09:17 | -1.47 at 09:18 | 7/373 | 248.90 |
| 2026-11-23 | 0.43 | 0.439 | -8.38 (-4.19%) at 09:18 | -1.26 at 09:18 | 2/373 | 127.20 |
| 2026-11-25 | 0.18 | 0.039 | -0.85 (-0.18%) at 09:26 | -0.83 at 09:27 | 13/373 | 466.70 |
| 2026-11-26 | 0.32 | 0.083 | +5.08 (+1.23%) at 09:17 | -0.49 at 09:21 | 5/373 | 389.50 |
| 2026-11-27 | 0.41 | 0.132 | +3.99 (+1.14%) at 09:17 | +0.85 at 09:17 | 11/373 | 319.55 |
| 2026-11-30 | 0.21 | 0.098 | -1.03 (-0.40%) at 09:18 | -0.39 at 09:22 | 1/373 | 212.25 |
| 2026-12-01 | 0.29 | 0.276 | +5.13 (+3.09%) at 09:17 | -0.60 at 09:17 | 4/373 | 107.80 |
| 2026-12-02 | 0.14 | 0.034 | +2.27 (+0.54%) at 09:17 | +0.54 at 09:22 | 10/373 | 418.45 |

### 3.6 The 28 schema-1 days, for the record

```
== schema 1 (axis_untrusted): 28 days, minute ends 09:16..15:30
unknown: per-second 2472, candle 0
straddle VWAP, candle - second: minutes 10500 known 8028 | |gap| Rs median 0.90 p95 16.95 p99 47.51 | % median 0.447 p95 11.838 p99 29.110 | signed median Rs -0.14 | worst Rs -68.83 (-40.08%) on 2026-08-11 at 15:30
close vs VWAP side disagrees: 994 of 6660 minutes (14.92%)
```

On 2026-07-31, 2026-08-04, 2026-08-26 and 2026-08-27 the per-second straddle VWAP is unknown at every minute. Why was not looked into. These days' per-second strike axis comes from the file header, and runs leave them out by default (row 28, `include_untrusted_days`). The candle files hold all 28 days whole, so a candle run's July and August days have no per-second day to check them against.

## 4. The other indices (trusted days only)

```
$ python3 -I table.py NIFTY "NIFTY:2026-10-19,2026-11-08" BANKNIFTY FINNIFTY MIDCPNIFTY SENSEX "SENSEX:2026-09-18,2026-09-21,2026-09-22,2026-09-23,2026-09-24" BANKEX
```

| underlying | days | minutes known both | known one side only | abs gap ₹ median / p95 / p99 | abs gap % median / p95 / p99 | worst ₹ (%) | without 09:15, abs ₹ median / p99 | side differs, % of minutes | ATM differs, % of minutes |
| --- | ---: | ---: | ---: | --- | --- | --- | --- | ---: | ---: |
| NIFTY | 63 | 23249 | 71 | 0.19 / 1.13 / 2.31 | 0.086 / 0.640 / 1.600 | -10.23 (-6.25%) 2026-10-19 09:31 | 0.08 / 1.00 | 1.31 | 1.40 |
| NIFTY without 2026-10-19 and 2026-11-08 | 61 | 22814 | 61 | 0.19 / 1.03 / 2.07 | 0.086 / 0.580 / 1.225 | -8.38 (-4.19%) 2026-11-23 09:18 | 0.08 / 0.74 | 1.31 | 1.40 |
| BANKNIFTY | 63 | 23249 | 71 | 0.64 / 3.08 / 10.91 | 0.049 / 0.316 / 0.840 | -114.52 (-14.98%) 2026-11-23 09:17 | 0.34 / 7.39 | 2.42 | 2.64 |
| FINNIFTY | 63 | 22136 | 880 | 0.88 / 11.84 / 25.38 | 0.134 / 1.915 / 3.484 | +131.25 (+18.56%) 2026-09-09 09:27 | 0.92 / 25.15 | 4.99 | 12.05 |
| MIDCPNIFTY | 63 | 23202 | 91 | 0.24 / 1.51 / 3.24 | 0.073 / 0.452 / 0.988 | -13.54 (-4.14%) 2026-10-19 09:28 | 0.19 / 2.97 | 2.92 | 2.17 |
| SENSEX | 63 | 21379 | 1936 | 0.63 / 14.31 / 33.34 | 0.087 / 2.544 / 6.299 | +67.70 (+13.46%) 2026-09-23 09:17 | 0.26 / 31.97 | 2.76 | 7.68 |
| SENSEX without 2026-09-18 to 09-24 | 58 | 19883 | 1558 | 0.58 / 4.17 / 10.14 | 0.077 / 0.658 / 1.738 | +42.92 (+46.22%) 2026-11-05 15:28 | 0.24 / 5.83 | 1.65 | 2.03 |
| BANKEX | 63 | 12365 | 2978 | 4.00 / 61.11 / 513.02 | 0.415 / 3.769 / 6.380 | +515.10 (+31.86%) 2026-11-16 12:13 | 4.00 / 513.02 | 5.94 | 11.25 |

- **BANKNIFTY and MIDCPNIFTY** behave like NIFTY in percent. The first minute is again the largest part of the gap.
- **SENSEX.** On 2026-09-18, 09-21, 09-22, 09-23 and 09-24 the FYERS chain file holds 6 strikes (`c_strikes=6`, against 51 to 101 on other days). On the first four the candle ATM differs from the per-second one in 191 to 368 of 373 minutes.
  - On 2026-09-24, 11-27, 11-30, 12-01 and 12-02 the candle straddle VWAP is unknown at every minute. The last four have 51 strikes, and the candle ATM is unknown every minute. Why the spot falls outside them was not checked; the inventory's header for 2026-11-27 names ATM 81,700, while the per-second ATM at 10:00 was 84,100.
  - A SENSEX candle run reads no straddle VWAP on those days.
- **FINNIFTY** (monthly options, 19 to 96 strikes) and **BANKEX** are thin. Many minutes have no candle for a leg, and the candle-to-second weight ratio's 5th percentile is 0. Their gaps are large in both rupees and percent. On 2026-09-02 FINNIFTY's candle VWAP is unknown all day: 374 minutes.

## 5. Straddle-jump both ways

**What ran.** The exact rule (D56), `straddle-jump-exact-d56.per-second.json` (sha256 `825dbdd363a332ed…`, from `.temp/strategies/straddle-jump/`), unchanged but for its name and description. It was saved once in the test admin's account as strategy `01a27920-1a8a-701e-9324-6ddebecf5cf5` v1, "VWAPGAP Straddle jump NIFTY credit · exact 1-minute rule…". It ran 2026-09-01 to 2026-12-02 (63 days) on the test stack's `0.1.1-dev.1766.g9d5b311c5`:
- **On seconds:** run `01a27920-1ab0-7764-8233-b9a1c473e26b`. Settings: `per_second`, `next_touch`, a fill delay of 1 s, capital ₹80,000, brokerage plan 1, untrusted days left out. These are the D56 study's settings.
- **On candles:** run `01a27920-1f3a-7637-8c0f-f99ddb0a7cb8`. Settings: `ohlc` at `1m`, `next_bar_open`, a delay of 0, `candles` `{"path": "adverse", "slippage_paise": 5}` (5 paise is C1 T9's figure; `iv` is unset because the rule reads no IV), the same capital and plan. **Its VWAP is the one before SPEC-36:** the 09:15 candle is weighted.

The script is the track's unlanded `.temp/vwapgap/part2.py` (`start`, `state`, `collect`), and the comparison is `.temp/vwapgap/compare.py`:

```
$ release_manager/stacks/strategy_space_test/ssp_test.sh drive --file .temp/vwapgap/part2.py --file .temp/vwapgap/straddle-jump-exact-d56.per-second.json -- study part2.py start
 "warnings": [{"code": "W_SLIPPAGE_UNSET", …}],
 "started": {"seconds": {"run_id": "01a27920-1ab0-7764-8233-b9a1c473e26b", "position_in_queue": 2, …},
             "candles": {"run_id": "01a27920-1f3a-7637-8c0f-f99ddb0a7cb8", "position_in_queue": 3, …}}
$ … -- study part2.py collect > collect.json && python3 -I .temp/vwapgap/compare.py collect.json
seconds 01a27920-1ab0-… {'net_pnl': (-229092, 'paise', 63), 'gross_pnl': (226850, 'paise', 63), 'trades': (39, 'count', 39), 'win_rate': (0.46153846153846156, 'ratio', 39), 'days_traded': (39, 'count', 63)}
   day statuses {'traded': 39, 'no_trade': 24}
candles 01a27920-1f3a-… {'net_pnl': (-2677444, 'paise', 63), 'gross_pnl': (-2232100, 'paise', 63), 'trades': (38, 'count', 38), 'win_rate': (0.2631578947368421, 'ratio', 38), 'days_traded': (38, 'count', 63)}
   day statuses {'traded': 38, 'no_trade': 25}
days by kind {'both, same side': 37, 'neither': 24, 'both, other side': 1, 'seconds only': 1}
same side: entry time gap s median 1 max 779; within 60 s 29, within 120 s 30 of 37
   same strike 34 same exit reason 30 net diff sum -23841.26
```

The runs did not start until after hours. Their jobs queued at 15:24 IST behind the new release's first candle registration (15:19 to 17:26). After the app's restart at 18:14 the builder jobs ran one at a time. The candle run had finished by 18:15. The per-second run started between 18:52 and 18:54, behind two E2 T3 runs, and had finished by 19:02.

### 5.1 The two results

| | positions | puts / calls | won | net ₹ | stop or trail exits, net ₹ | held to 15:10, net ₹ |
| --- | ---: | --- | ---: | ---: | --- | --- |
| seconds | 39 | 29 / 10 | 18 | −2,290.92 | 31, −12,726.57 | 8, +10,435.86 |
| candles | 38 | 28 / 10 | 10 | −26,774.44 | 35, −27,653.50 | 3, +879.25 |

The per-second run gives exactly the figures that D56's study recorded on 2026-12-02 (`.temp/strategies/straddle-jump/README.md`). So the per-second engine still trades this rule as it did then. The net figures are the runs' own `net_pnl`. The table below sums each position's trades instead, which comes to −₹2,290.72 and −₹26,774.25, a few paise off because charges are rounded per day and segment.

### 5.2 Entries agree; exits do not

**Entries:**
- 37 of the per-second run's 39 days have a candle position on the same day and side. One day has the other side (2026-10-19), and one has a per-second position only (2026-11-17). On the 24 other days neither run traded.
- On the 37 days the entries are a median of 1 s apart: the candle fills at the minute's close frame, and the per-second run one second after it, its fill delay. 29 entries are within 60 s, and 34 have the same short strike.
- 8 entries are more than 60 s apart:
  - On 5 of them (2026-09-30, 10-09, 10-15, 10-26, 11-20), the candle run entered at a minute where its close was below its VWAP while the per-second close was above. That is §1 item 3's side difference, and it put the candle run in 2 to 9 minutes earlier. At each candle entry minute the per-second side was `+` and the candle side `-` (`results/NIFTY.tsv`).
  - On 2026-09-18 (+13 min, another strike), 11-03 (−61 s) and 11-09 (+3 min), both sources stood on the same side at the earlier entry's minute. So the other half of the rule differs there: a jump of 5% over the 30-bar low. That was not checked.
- **2026-10-19, the other side.** The archive starts at 09:23:17 that day (§3.3). The candle run, which holds 09:15 onward, found a jump and sold a call at 09:20. The per-second run, with nothing before 09:23:17, sold a put at 09:32.
- **2026-11-17, seconds only.** The per-second run sold a call at 10:23; the candle run never entered that day. Both sources stand below their VWAP at every minute end from 10:15 to 10:24, so the candle run's jump test is what differs. That was not checked.

**Exits** make almost the whole difference:
- **Every one of the candle run's 35 stop or trail exits** fired at a minute's s+30 frame (`exit_candle.frame` `extreme_1`), with the sold leg at its minute high and the bought leg at its minute low. This is SIM-33's adverse path.
- **On 12 same-side days the two nets differ by more than ₹300**, together −₹24,461.60 of the −₹24,483.52 between the runs:
  - On 10 of them (2026-09-07, 09-08, 10-07, 10-14, 10-16, 10-28, 11-02, 11-06, 11-08, 12-01), the candle run met its −₹1,000 stop while the per-second run held to its trail or to 15:10. Those 10 come to −₹23,636.57.
  - On 2 (09-04, 10-09), both runs closed at a profit, the candle run's smaller, for −₹825.03.
  - The other 25 same-side days add +₹620.35 together; 2026-10-19 adds −₹253.48 and 2026-11-17 −₹388.80.
  - Q-129's text says "12 days" stopped. 10 is the exact count.
- **Four candle positions stopped 30 s after entry**, at the first extreme frame: 2026-10-26, 11-06, 11-23 and 12-01. The per-second run stopped none within 60 s.
- **An example, 2026-11-06.** The candle run sold the 24,600 PE and bought the 24,400 PE at 11:02:00.
  - Their 11:02 minutes were o/h/l/c 187.75 / 191.20 / 178.60 / 178.60 and 105.35 / 107.60 / 99.15 / 99.25, so both puts fell through the minute.
  - The adverse frame took the sold put toward its high (191.20) and the bought put toward its low (99.15) at once. The stop filled where the MTM crossed −₹1,000, at 191.15 and 99.30 with the 5 paise slippage, and the position netted −₹1,146.24.
  - The per-second run held the same spread to 15:10 for +₹3,878.52. The sold leg's worst open P&L over the whole trade was −₹156.00 (`mae_paise` −15600).
- In a spread of two puts, or two calls, on one underlying, the sold leg's high and the bought leg's low come at opposite ends of the spot's minute. This is put to the operator as **Q-129**: should a candle minute move every leg of one underlying together, in the spot's order?

**What this says about trusting a candle result.** For this strategy the candle run finds the per-second run's entries: 37 of 39 days, a median of 1 s apart. The candle VWAP's gap (§3) moves only a few of them by minutes. The candle P&L is a different matter: it is about ₹24,500 worse over 63 days, and almost all of that comes from the exit path, not from the VWAP. A candle result for a two-leg spread with a tight MTM stop reads worse than the per-second engine here until Q-129 is answered.

### 5.3 Trade by trade

Each cell gives the side, the entry, the short strike, the exit and how it came, and the position's net. "trail" is a stop exit with a profit (the lock and trail); "stop" is one with a loss; "time" is the 15:10 exit.

| date | seconds: side, entry, short strike → exit, how, net ₹ | candles: the same | candles less seconds ₹ |
| --- | --- | --- | ---: |
| 2026-09-01 | call 09:32 24050 → 10:18 trail +358.81 | call 09:32 24050 → 10:17 trail +388.23 | +29.42 |
| 2026-09-03 | put 09:21 24000 → 11:05 stop -1,166.46 | put 09:21 24000 → 10:43 stop -1,126.41 | +40.05 |
| 2026-09-04 | put 09:46 23950 → 12:10 trail +375.30 | put 09:47 23950 → 15:10 time +37.98 | -337.32 |
| 2026-09-07 | put 12:10 23800 → 15:10 time -300.08 | put 12:10 23800 → 12:54 stop -1,116.87 | -816.79 |
| 2026-09-08 | put 09:36 23700 → 10:25 trail +378.26 | put 09:37 23700 → 12:04 stop -1,110.60 | -1,488.86 |
| 2026-09-10 | put 11:48 23450 → 15:00 stop -1,178.68 | put 11:48 23450 → 14:40 stop -1,122.45 | +56.23 |
| 2026-09-11 | call 10:30 23300 → 11:12 stop -1,097.72 | call 10:30 23300 → 10:45 stop -1,126.49 | -28.77 |
| 2026-09-15 | put 09:45 23450 → 09:50 stop -1,138.68 | put 09:46 23450 → 09:49 stop -1,115.55 | +23.13 |
| 2026-09-16 | put 10:14 23200 → 11:21 trail +285.43 | put 10:14 23200 → 13:11 trail +363.45 | +78.03 |
| 2026-09-17 | put 11:14 23250 → 13:27 trail +882.39 | put 11:14 23250 → 13:26 trail +867.00 | -15.39 |
| 2026-09-18 | put 09:24 23350 → 15:10 time +657.21 | put 09:37 23300 → 15:10 time +748.75 | +91.54 |
| 2026-09-22 | put 11:13 23400 → 11:47 stop -1,167.21 | put 11:13 23400 → 11:46 stop -1,111.66 | +55.54 |
| 2026-09-24 | put 10:04 23250 → 12:35 stop -1,120.40 | put 10:04 23250 → 10:22 stop -1,127.84 | -7.44 |
| 2026-09-25 | put 09:21 23100 → 12:56 stop -1,219.06 | put 09:21 23100 → 09:42 stop -1,124.41 | +94.65 |
| 2026-09-28 | put 09:24 22950 → 09:35 stop -1,103.83 | put 09:25 22950 → 09:30 stop -1,121.76 | -17.94 |
| 2026-09-29 | put 09:43 22650 → 09:50 stop -1,139.25 | put 09:43 22650 → 09:46 stop -1,116.01 | +23.25 |
| 2026-09-30 | put 14:46 22650 → 15:10 time -174.29 | put 14:44 22600 → 15:10 time +92.52 | +266.81 |
| 2026-10-01 | put 12:40 22500 → 12:45 stop -1,062.63 | put 12:40 22500 → 12:43 stop -1,131.04 | -68.41 |
| 2026-10-05 | put 09:24 22550 → 09:59 trail +275.58 | put 09:24 22550 → 09:54 trail +379.81 | +104.23 |
| 2026-10-07 | put 13:13 22600 → 14:51 trail +315.56 | put 13:13 22600 → 14:00 stop -1,140.04 | -1,455.60 |
| 2026-10-09 | put 09:29 22350 → 11:59 trail +859.08 | put 09:27 22350 → 09:38 trail +371.37 | -487.71 |
| 2026-10-12 | put 09:30 22600 → 09:34 stop -1,137.23 | put 09:30 22600 → 09:31 stop -1,122.83 | +14.39 |
| 2026-10-13 | call 09:19 22450 → 09:25 stop -1,195.71 | call 09:20 22450 → 09:25 stop -1,114.57 | +81.13 |
| 2026-10-14 | put 13:29 22600 → 14:11 trail +289.50 | put 13:29 22600 → 13:30 stop -1,138.82 | -1,428.32 |
| 2026-10-15 | call 10:19 22900 → 10:47 stop -1,001.72 | call 10:10 22900 → 10:15 stop -1,129.25 | -127.53 |
| 2026-10-16 | put 09:22 22950 → 15:10 time +2,926.17 | put 09:23 22950 → 09:28 stop -1,129.41 | -4,055.59 |
| 2026-10-19 | put 09:32 23000 → 09:58 trail +1,389.85 | call 09:20 23150 → 09:32 trail +1,136.37 | -253.48 |
| 2026-10-23 | put 10:26 22550 → 10:57 stop -1,175.24 | put 10:26 22550 → 10:31 stop -1,136.59 | +38.65 |
| 2026-10-26 | call 10:05 22650 → 10:07 stop -1,086.36 | call 09:59 22650 → 09:59 stop -1,138.81 | -52.45 |
| 2026-10-28 | put 10:20 22500 → 15:10 time +2,172.09 | put 10:20 22500 → 10:22 stop -1,155.03 | -3,327.13 |
| 2026-11-02 | put 13:19 23250 → 15:10 time +2,045.42 | put 13:19 23250 → 13:35 stop -1,124.63 | -3,170.05 |
| 2026-11-03 | call 09:36 23600 → 10:32 stop -1,180.24 | call 09:35 23600 → 10:17 stop -1,114.12 | +66.12 |
| 2026-11-06 | put 11:02 24600 → 15:10 time +3,878.52 | put 11:02 24600 → 11:02 stop -1,146.24 | -5,024.75 |
| 2026-11-08 | put 14:51 25100 → 15:10 time -769.18 | put 14:51 25100 → 14:56 stop -1,137.41 | -368.23 |
| 2026-11-09 | call 11:39 25050 → 11:47 trail +602.13 | call 11:42 25050 → 11:52 trail +384.91 | -217.22 |
| 2026-11-17 | call 10:23 25400 → 10:55 trail +388.80 | - | -388.80 |
| 2026-11-20 | call 12:38 25700 → 14:08 stop -1,180.98 | call 12:36 25700 → 12:41 stop -1,131.58 | +49.40 |
| 2026-11-23 | put 09:23 25850 → 09:24 stop -1,162.38 | put 09:24 25800 → 09:24 stop -1,119.49 | +42.89 |
| 2026-12-01 | call 09:33 26050 → 12:16 trail +1,386.52 | call 09:33 26050 → 09:33 stop -1,114.74 | -2,501.25 |

## 6. Not checked, and why

- **Only the ATM straddle's VWAP and one strike's single legs** (the 10:00 ATM) were measured. `straddle_vwap` at a fixed strike, and futures' and stocks' VWAPs, were not.
- **Where each source differs inside a minute** was not checked: the order of its trades, and the seconds the archive missed. Only the per-minute price, weight and ATM above were.
- **The 4 schema-1 NIFTY days with no per-second VWAP** (§3.6) and **SENSEX's off-axis candle days** (§4): their causes were not read from the files.
- **Days before 2026-07-23.** The per-second archive starts that day, so no earlier candle day has a per-second day to compare with. The figures here say how close the two sources are on late 2026's market. Whether they hold for 2022 to 2025 was not, and cannot be, checked from the archive.
- **Two diagnostics are the program's own arithmetic, not `ssp-core`'s**: the per-second weight and the ratio in §3.3. Every VWAP figure is `ssp-core`'s own.
- **Straddle-jump on SPEC-36's VWAP.** The test stack had no SPEC-36 build, so E2 T12 re-measures it.
- **Why the jump test differs** on 2026-09-18, 11-03, 11-09 and 11-17 (§5.2): the bars' levels were not read.
- **Other strategies and other slippage figures.** Only straddle-jump's exact rule was run, at 5 paise on candles. The candle run's attribution and margin analyses were not read.

## 7. Cost

- **On `beonedge`.** 41 throwaway containers: `ssp-vwapgap-1`, `-11` to `-17`, `-21` to `-27`, `-31` to `-37`, `-41` to `-47`, `-51` to `-56` and `-61` to `-66`.
  - Each ran with `--cpus 1 --memory 1g --cpu-shares 64`, `nice -n 19`, `--network none`, `--read-only`, read-only mounts and `ionice -c 3` on the host, for 1 to 17 s.
  - There were 522 underlying-days in all, about 1 s each.
  - `ls` listings of the six archive index folders and their six 1-minute chain folders.
  - The only place written was `/srv/backup/STRATEGY_SPACE/scratch/vwapgap/`: the 3.2 MB binary, `run.sh`, `batches.sh`, date lists and result files, 43 MB.
- **On the test stack.**
  - One strategy was saved in the test admin's account (`01a27920-1a8a-…` v1), and two builder runs were made from it.
  - There were about 75 `ssp_test.sh drive` calls: `start`, `collect`, and state polls every 2 to 3 minutes while the runs queued. One `status --on-server` call was made every 10 minutes until the release changed, plus `ls`, `stat` and `strings` reads of the test registry log's size and last keys, to follow the registration.
  - Each `drive` call copies the worktree's stack files to the server. Until 17:07 the worktree stood on `d6ccb00e`, so those calls put back that commit's `profile.sql` over `main`'s `2400818e` (DEP-16, six builder jobs after hours). The coordinator flagged it, the track was rebased onto `main`, and the 17:07 call put `main`'s file back (`sha256` `59abd616…` on both sides).
- **On `falcon`.** One release build of the program, niced under the build lock, into `.temp/agents/target`. The six result files (21 MB) are in the track's `.temp/vwapgap/results/`.

# D73's close: the FYERS candle replay on the test stack (2026-12-08)

D73 lets a replay open a FYERS candle day: `ssp-core::candles` reads the files, `GET /market/candle-days` lists the days, and a replay of `"source": "candles"` serves the series and the chain, each candle stamped at its close ([candles-plan](../../next/candles-plan.md) §3 to §5, [http-api](../../../plans/next/http-api.md) §7 and §8). Its commits on `main` run from `b98c61b` and `8f0fd7f` to `eb886b8`.

This is its close, task 15, done on `beonedge`'s test stack between 12:00 and 12:10 IST, while the market was open. The test stack ran `0.1.1-dev.1370.g74240b06c.dirty`, built from `main` at `74240b06`, which holds every D73 commit. The check read the candle files only through the test stack's read-only mount. It wrote nothing under `/srv/data`, and it never touched the live stack.

## 1. The stack and its start-up mode check

- **`ssp_test.sh status`** (12:00 IST):
  - `ssp-test-app` and `ssp-test-worker` had been up 40 minutes on the 1370 images, and `ssp-test-postgres` 5 days;
  - `/health` answered `{"archive_days":94,"db":"ok","status":"ok"}`;
  - `hold: false`;
  - the last `registry_check` was `done` at 11:19.
- **The mount**, from `docker inspect ssp-test-app`:
  - `bind /srv/data/DATA_DOWNLOADER/OHLC -> /data/candles rw=false`;
  - `SSP_CANDLES_DIR=/data/candles`.
- **The start-up mode check passes.** `status` copied the stack's files to the server, and the sha256 of each server copy equals the repository's: `_ssp_test_up.sh`, `_ssp_test_ops.sh`, `ssp_test.sh`, `compose.ssp_test.yml` and `gate.jq`. The last `up` wrote `version` at 11:19:20, after `check_candle_modes`. The same function, sourced from the server's `_ssp_test_up.sh` and run alone over `/srv/data/DATA_DOWNLOADER/OHLC` as `beonedge`, printed "candle files: /srv/data/DATA_DOWNLOADER/OHLC/1MIN readable by the app as other" and exited 0 in 11.8 s. Every folder under `1MIN` has o+rx and every `.bin.zst` has o+r.

## 2. `check candles` over every NIFTY and SENSEX day

The two runs went one after the other, inside `ssp-test-app`'s caps (4 CPUs, 6 GiB):

```bash
ssh beonedge 'docker exec ssp-test-app nice -n 19 ssp-app check candles --candles /data/candles --underlying NIFTY'
ssh beonedge 'docker exec ssp-test-app nice -n 19 ssp-app check candles --candles /data/candles --underlying SENSEX'
```

The image has no `ionice`, so only the CPU was niced. The box's load average was 6.15 to 6.93 on 8 cores while they ran.

| underlying | files | files refused | frames kept | frames refused | skipped | compressed bytes | body bytes | decode | VmHWM | wall | exit |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| NIFTY | 8,597 | 0 | 3,213,160 | 0 | 0 | 3,626,303,272 | 61,516,905,262 | 147,925 ms | 45,888 KiB | 154 s | 0 |
| SENSEX | 4,331 | 0 | 1,626,191 | 0 | 0 | 1,080,204,589 | 15,313,978,790 | 51,700 ms | 45,092 KiB | 55 s | 0 |

| segment | NIFTY files | NIFTY frames | SENSEX files | SENSEX frames |
| --- | --- | --- | --- | --- |
| INDEX | 2,226 | 831,070 | 1,855 | 691,585 |
| CHAIN | 2,013 | 752,391 | 824 | 308,072 |
| FUTURES | 2,188 | 818,171 | 824 | 309,837 |
| FNO | 2,170 | 811,528 | 828 | 316,697 |

- **What was read.** `--underlying` reads every segment under the name, so the all-strike FNO files were decoded too: 2,745,822,216 of NIFTY's bytes on disk and 654,943,295 of SENSEX's. A replay never reads those files.
- **The other timeframes.** The file counts equal the `1MIN` tree's, so no other timeframe folder holds a NIFTY or SENSEX file.
- **Folders left alone.** No folder was unreadable. `_state`, `_coverage`, `1DAY`, `1MONTH` and `_raw` were not walked.
- **Reports kept.** The JSON reports are in `.temp/milestones/stage-c/candle-close/check-{nifty,sensex}.json`.

**The days on disk** (plan question 8: the CHAIN files exist), counted from `ls` in the same container:

| folder | first | last | days by year |
| --- | --- | --- | --- |
| `CHAIN/NSE/NIFTY` | 2018-10-10 | 2026-12-02 | 2018: 55, 2019: 239, 2020: 252, 2021: 248, 2022: 248, 2023: 246, 2024: 249, 2025: 249, 2026: 227 |
| `INDEX/NSE/NIFTY` | 2017-12-07 | 2026-12-02 | 2017: 16, 2018: 246, 2019: 245, 2020: 252, 2021: 248, 2022: 248, 2023: 246, 2024: 249, 2025: 249, 2026: 227 |
| `CHAIN/BSE/SENSEX` | 2023-08-07 | 2026-12-02 | 2023: 99, 2024: 249, 2025: 249, 2026: 227 |
| `INDEX/BSE/SENSEX` | 2019-05-28 | 2026-12-02 | 2019: 135, 2020: 252, 2021: 248, 2022: 249, 2023: 246, 2024: 249, 2025: 249, 2026: 227 |

## 3. The replay study

Each day was driven through the API by the study T11 wrote, with its defaults: 5 steps, 4 sampled closes, play for 5 s at 60x, and the spot at 09:30, 11:00, 13:00 and 15:00:

```bash
T=release_manager/stacks/strategy_space_test/ssp_test.sh
$T drive --file tools/teststack/candle_replay.py -- study candle_replay.py --underlying NIFTY --date 2019-03-01
$T drive --file tools/teststack/candle_replay.py -- study candle_replay.py --underlying SENSEX --date 2024-06-04
$T drive --file tools/teststack/candle_replay.py -- study candle_replay.py --underlying NIFTY --date 2026-11-27
$T drive --file tools/teststack/candle_replay.py -- study candle_replay.py --underlying NIFTY --date 2026-11-27 --source archive
$T drive --file tools/teststack/candle_replay.py -- study candle_replay.py --underlying NIFTY --date 2018-06-01
```

| day | opened from | listed (spot, chain, VIX) | frames | first close to last | gaps | files the replay read | checks held | wall |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| NIFTY 2019-03-01 | candles | yes, yes, yes | 375 | 09:16:00 to 15:30:00 | 0 | `1MIN/CHAIN/NSE/NIFTY/2019/2019-03-01.bin.zst` | 43 of 43 | 7 s |
| SENSEX 2024-06-04 | candles | yes, yes, yes | 375 | 09:16:00 to 15:30:00 | 0 | `1MIN/CHAIN/BSE/SENSEX/2024/2024-06-04.bin.zst` | 43 of 43 | 7 s |
| NIFTY 2026-11-27 (overlap) | candles | yes, yes, yes | 385 | 09:16:00 to 15:40:00 | 0 | `1MIN/CHAIN/NSE/NIFTY/2026/2026-11-27.bin.zst` | 43 of 43 | 7 s |
| NIFTY 2026-11-27 (overlap) | archive | | 23,100 seconds | 09:15:00 to 15:39:59 | 0 | | 2 of 2 | 2 s |
| NIFTY 2018-06-01 (spot only) | candles | yes, no, yes | 375 | 09:16:00 to 15:30:00 | 0 | its `INDEX/NSE/NIFTY` and `INDEX/NSE/INDIAVIX` files | 38 of 38 | 7 s |

All 169 checks held, and every study answered `"ok": true`. On each candle day the study found the following:

- **The day and its grid.** The day was listed by `GET /market/candle-days` with `step_seconds` 60. The replay answered `source` `candles` and a grid of 60 s steps. Its first second was the first candle's close, 09:16:00, not its 09:15 start. Its gaps were whole missing minutes, and there were none.
- **Steps and play.** Five steps moved the clock 60,000 ms each. Playing for 5 s at 60x moved it 300 s, and 299 s on the spot-only day.
- **The spot and VIX series.** Each was from candles, one close a minute and rising, with open, high, low, volume and OI beside each close. On every bar whose four prices were known, low ≤ open and close ≤ high: 375 bars each on 2019-03-01.
- **The chain.** It was the candle file's, with `greeks_source` `fyers`. No side had a bid, an ask or a security id (70 sides on 2019-03-01), and its strikes were the day's axis.
- **The refused lines.** `atm_iv`, `ce_iv`, `pe_iv`, `straddle_vwap` and `atm_straddle_vwap` each answered `400`. On the spot-only day the chain, `ce`, `pe`, `straddle` and `atm_straddle` each answered `400` "no chain file for this day", and the open answered the same words in `no_chain`.

**No candle before its close.** At each sampled close the study did two seeks:
- one second before the close, the state held the previous minute's close;
- at the close, it held the new one.

On chain days, the chain read one second before each close was stamped at the minute before. Each cell below is the spot one second before the close and then at the close.

| day | close 1 | close 2 | close 3 | close 4 |
| --- | --- | --- | --- | --- |
| NIFTY 2019-03-01 | 09:17: ₹10,855.10 then ₹10,852.80 | 10:49: ₹10,853.00 then ₹10,854.60 | 12:25: ₹10,844.20 then ₹10,843.50 | 13:57: ₹10,828.10 then ₹10,826.50 |
| SENSEX 2024-06-04 | 09:17: ₹74,878.32 then ₹75,352.30 | 10:50: ₹74,312.28 then ₹74,228.12 | 12:23: ₹70,967.16 then ₹70,904.15 | 13:56: ₹73,206.60 then ₹73,073.83 |
| NIFTY 2026-11-27 | 09:17: ₹25,866.10 then ₹25,902.75 | 10:46: ₹25,786.55 then ₹25,793.45 | 12:16: ₹25,721.00 then ₹25,706.95 | 13:45: ₹25,679.80 then ₹25,683.35 |
| NIFTY 2018-06-01 | 09:17: ₹10,721.70 then ₹10,734.60 | 10:50: ₹10,738.60 then ₹10,740.60 | 12:23: ₹10,706.20 then ₹10,702.40 | 13:56: ₹10,721.50 then ₹10,722.70 |

### The legs and the straddles

`candle_replay.py` reads no leg series, so a scratch study read them. It took the strike nearest the day's middle close, read `ce`, `pe` and `straddle` there, and read `atm_straddle`:

```bash
$T drive --file .temp/milestones/stage-c/candle-close/legs.py -- study legs.py NIFTY 2019-03-01 SENSEX 2024-06-04 NIFTY 2026-11-27
```

| day | strike | `ce` known | `pe` known | `straddle` known | `atm_straddle` known | straddle = CE + PE |
| --- | --- | --- | --- | --- | --- | --- |
| NIFTY 2019-03-01 | 10,850 | 375 of 375 | 375 of 375 | 375 of 375 | 375 of 375 | on all 375 |
| SENSEX 2024-06-04 | 71,000 | 0 of 375 | 363 of 375 | 0 of 375 | 121 of 375 | no point had both legs |
| NIFTY 2026-11-27 | 25,700 | 385 of 385 | 385 of 385 | 385 of 385 | 375 of 385 | on all 385 |

- **Every line** carried `source` `candles` and `step_seconds` 60. `ce` and `pe` carried open, high, low, volume and OI.
- **Where a leg was unknown,** the straddle was null at every point, never carried forward.
- **NIFTY 2026-11-27's last 10 minutes.** `atm_straddle` has no strike in them. The day's spot is known on 375 of its 385 closes and stops at the 15:30 close, while the option candles run to 15:40 (`.temp/milestones/stage-c/candle-close/spot_tail.py`).

### FYERS' IV, delta and OI on the chain

A second scratch study read the chain at 09:30, 12:00 and 15:00 and counted the sides that had a close:

```bash
$T drive --file .temp/milestones/stage-c/candle-close/greeks.py -- study greeks.py NIFTY 2019-03-01 SENSEX 2024-06-04 NIFTY 2026-11-27
```

| day | priced sides (09:30, 12:00, 15:00) | with IV and delta | with OI and volume | `greeks_unknown` `fyers_none` |
| --- | --- | --- | --- | --- |
| NIFTY 2019-03-01 (70 sides) | 41, 44, 44 | 25, 27, 25 | all | 16, 17, 19 |
| SENSEX 2024-06-04 (190 sides) | 116, 132, 135 | 71, 99, 103 | all | 45, 33, 32 |
| NIFTY 2026-11-27 (194 sides) | 148, 164, 168 | 0, 0, 0 | all | 148, 164, 168 |

### The overlap day both ways

NIFTY 2026-11-27 is in the archive and in the candle files. The day was opened from each in turn, and each time the study sought to the time and read the state and the chain. It took the strike nearest the candle spot and used the same strike both ways:

```bash
$T drive --file .temp/milestones/stage-c/candle-close/overlap.py -- study overlap.py NIFTY 2026-11-27
```

- **Expiry and axis.** Both chains give the expiry 2026-12-01. The candle chain's axis has 97 strikes and the archive's 99.
- **The spot series.** It has 385 values from candles and 23,100 from the archive.
- **What a value means.** A candle value at *T* is the close of the minute that ends at *T*. An archive value is the last price at or before second *T*.

| time | strike | spot, candles then archive | CE | PE |
| --- | --- | --- | --- | --- |
| 09:30 | 25,800 | ₹25,814.00, ₹25,813.80 | ₹181.40, ₹182.60 | ₹164.45, ₹163.45 |
| 11:00 | 25,750 | ₹25,731.70, ₹25,731.40 | ₹148.10, ₹148.20 | ₹176.70, ₹177.65 |
| 13:00 | 25,700 | ₹25,685.70, ₹25,685.85 | ₹139.25, ₹139.70 | ₹175.10, ₹175.20 |
| 15:00 | 25,650 | ₹25,627.90, ₹25,627.00 | ₹134.70, ₹134.75 | ₹155.10, ₹155.60 |

- **OI.** At 09:30 the OI of both sides was the same both ways: CE 6,979,310 and PE 10,275,655.
- **Volume.** At 09:30 the candle's volume was the minute's, CE 812,370; the archive's was the day's running total, CE 18,737,030.
- **Bid and ask.** The archive chain had a bid and an ask, CE ₹181.60 / ₹182.05. The candle chain had neither.
- **Separate opens.** Each open read only its own source: the candle replay named only its CHAIN file, and the archive replay named no candle file.

The scratch studies and every answer are in `.temp/milestones/stage-c/candle-close/`.

## 4. The live containers keep their ids

`docker ps --filter name=strategy_space` lists nothing on `beonedge`, since no live container's name holds that text. So the live containers were compared by their compose project instead, `docker ps --no-trunc --filter label=com.docker.compose.project=strategy_space`, at 12:01:26 and again at 12:08:00 IST. The four ids and images were the same both times:
- `ssp-app` `23538a5f4068`, `ssp-worker` `a8dc51e64a0f` and `ssp-feed` `e717429579d2`, all on `0.1.1-dev.1281.gbf7394333.dirty` and created 2026-12-04 07:30:48;
- `ssp-postgres` `4308d14cf684`, created 2026-11-22.

## 5. Not done: screenshots

No screenshots were taken. The dashboard's sign-in needs the test admin's password, which is kept only in `env/admin_password` on the server, and this check reads no credential. The operator takes them.

## Open

- **Screenshots** of a candle day in the replay: the picker, the candlesticks, a step and the chain panel. They are the operator's.
- **NIFTY 2026-11-27's candle chain carries no FYERS IV or delta** on any priced side at 09:30, 12:00 or 15:00. The 2019 and 2024 days carry them on 57 to 76% of priced sides. The reader keeps them unknown (`fyers_none`), as rule 5 asks. Whether the newer CHAIN files lack them at the source is a question for the FYERS tools.
- **SENSEX 2024-06-04's legs are sparse.** The 71,000 CE has no candle all day, and `atm_straddle` is known on 121 of 375 minutes. These minutes are absent in the file and stay null.
- **The two chains' axes differ.** The candle chain of NIFTY 2026-11-27 has 97 strikes, and the archive's has 99.
- **`check candles` ran in market hours,** at nice 19 and without `ionice`, while the box's load average stood near 6.5 on 8 cores.
- **Task 14, the docs (T13),** was still on its track `d73docs` when this check ran.

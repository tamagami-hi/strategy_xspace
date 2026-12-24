# The day files of the stocks that left F&O, the new listings and the coarser steps (E32 T4 to T6)

Tried on `beonedge` in the night of 2026-12-25, from 00:58 IST, on the kept answers in `/srv/data/DATA_DOWNLOADER/OHLC`, which was only read. Every file went to a folder of its own, `/srv/dev_stack/E32_LEFT`, removed at the end. No request went to FYERS. The plan is [e32-raw-to-bin](../../../plans/next/board/e32-raw-to-bin.md), the rules the files follow are in [fyers-historical-data](../../reference/fyers-historical-data.md).

## What was built

- **`frames --stage 8`:** the `CHAIN` and `FUTURES` files of the 99 stocks in `_state/left-fno.txt` (T4).
- **The listings since the run date** in stages 2 to 4: 170 cash symbols on this day, no index, no F&O underlying (T4).
- **`frames --underlying NAME` and `--into <folder>`** (T4).
- **`frames --step 3MIN` to `240MIN`** for cash alone, and **`months`** (T5).
- **`tools/fyers/queue.sh`**, the top-up queue that converts what it downloads (T6). Not installed on the server.

## The trials

Every command ran as `nice -n 15 ionice -c 3 python3 -B -m tools.fyers …` under `ulimit -v 3000000`, at most two at a time beside the download and one `expiries` run. "Peak" is `/usr/bin/time`'s maximum resident memory.

| What | Command | Result | Time, peak |
| --- | --- | --- | --- |
| Left stocks, 2018 | `frames --stage 8 --underlying HCC` (then `ACC`, `RAYMOND`) `--from 2018-10-10 --to 2018-12-27 --into …` | 67, 106 and 105 files | 43, 63 and 51 s; 358 MB |
| A stage 4 stock again | `frames --stage 4 --underlying AMBUJACEM --from 2024-01-01 --to 2024-06-30 --into …` | 246 files, each with the bytes of the server's | 193 s, 389 MB |
| December's cash | `frames --stage 3 --from 2026-12-03 --to 2026-12-24 --into …` | 16 files | 757 s, 1,840 MB |
| Stages 1, 2 and 4, December | `frames --stage 1 --stage 2 --stage 4 --from 2026-12-03 --to 2026-12-23 --into …` | 9,519 files, each with the bytes of the server's | 3,256 s, 629 MB |
| 2026's stock year file | `days --only EQUITY/NSE --year 2026`, over links to the files above | 688,153 bars held before, none changed; 24 December and the 170 new symbols added | 424 s, 1,650 MB |
| Three left stocks' futures, whole | `frames --stage 8 --futures-only --underlying ACC --underlying HFCL --underlying "M&MFIN" --from 2018-10-10 --to 2026-12-24 --into …` | 3,389 files | 364 s, 328 MB |
| The three of 2018 again | the first row's, in one command, twice | 278 files with the same bytes, then none written, all up to date | 87 s, then 39 s; 364 MB |
| Coarser steps | `frames --step 3MIN` … `240MIN --from 2017-01-01 --to 2026-12-31 --into …` | 1,710, 268 and 1,045 files at `3MIN`, `5MIN` and `10MIN`; none at the other five; 2.9 MB | 49 to 105 s a step, 277 MB |
| Months | `months --into …` | 20 files, 7 KB | 52 s, 183 MB |

## The checks

Each used a script with none of the writer's code: its own reader of the bytes, and FYERS' JSON as kept.

- **Left stocks:** 24 files of HCC, ACC and RAYMOND (four `CHAIN` and four `FUTURES` each, over the range) compared cell by cell: 147,000 chain cells and 7,615 futures candles, none wrong. The expiry, the ATM, the axis, the spot and India VIX were worked out again from the raw answers. RAYMOND's spot is `NSE:RAYMOND-EQ`'s candle, its contracts are `NSE:RAYMOND-BE`'s. Nine more futures files, of ACC, HFCL and M&MFIN from 2019 to 2025, had none wrong either.
- **December's cash:** all 16 days against the files on the server and the raw answers. Of 17,074,594 candles held before, none changed; 114 to 158 symbols were added a day, 170 in all, 75 of them `-EQ`, and their 769,537 candles equal the raw ones.
- **Coarser steps:** all 272,510 candles equal their raw answers, and none of those the rule keeps is missing. The rest of what FYERS answered, 5,824 candles, repeats a finer step. All 192 months equal theirs.
- **The app's own reader:** `ssp-app check candles` of the live image, `ssp-app:1.9.0`, in a throwaway container without a network, over the left stocks' files, December's cash and the coarser steps: 3,317 files and 332,637 frames read, none refused. It names `1MONTH` as not walked.
- **The market scan:** `ssp-app check scan` over the left stocks' files with 2018's cash and the coarser steps: 3,547 files on 1,770 dates listed, none left out or refused, 27 MB.
- **A run:** `ssp-app check run` of a NIFTY candle strategy, 2024-03-01 to 2024-04-30 (39 days), with and without the coarser folders in place: the same 18 result files, byte for byte.
- **The queue:** its ten tests on fakes pass on the laptop and in a throwaway container on the server (bash 5.2, Python 3.13).

## What the data showed

- **HFCL has no chain.** FYERS refused `NSE:HFCL-BE`, the symbol of the run date's list, and `NSE:HFCL-EQ` was asked from 2026-12-03 only. Its options and futures of 2024-12 to 2025-12 are kept, but without a spot there is no ATM.
- **M&MFIN's options are empty** at FYERS as far as they were downloaded (expiries to early 2019): 81 answers, no candle. Its futures files begin on 2019-10-24.
- **Two of the 99 trade in `-BE` since before the run date** (`RCOM`, `RELINFRA`). They get their files, but StrategySpace takes a cash symbol as a stock only when it ends in `-EQ`, so it does not list them.
- **FYERS rescales history after a split or a rights issue.** Three stocks' coarser candles, asked days after their minutes, are 6, 2 and 0.96 times apart from them. Minutes kept before such an event and those topped up after it are on different scales.
- **FYERS lists some contracts twice for January 2025,** the second name ending in `_OLD`. `frames` refuses those names, as it does in stage 4, so they are in no chain.

## The whole runs

Files go to a staging folder on the data disk, so that moving them into place is a rename. `S` is that folder, `T` the last finished day; each command runs from the folder that holds the new code, under `nice -n 15 ionice -c 3` and `ulimit -v 3000000`.

| Command | Time, one process | Size | Peak |
| --- | --- | --- | --- |
| `frames --stage 8 --from 2018-10-10 --to $T --into $S` | about 20 hours (7 to 27), so 5 to 6 on four processes | at most 77,700 days of each kind: 2 to 7 GB | 0.4 GB each |
| `frames --stage 3 --from 2026-12-03 --to $T --into $S` | 13 minutes | 61 MB | 1.8 GB |
| `for s in 3MIN 5MIN 10MIN; do frames --step $s --from 2017-01-01 --to 2026-12-31 --into $S; done` | 4 minutes | 2.9 MB | 0.3 GB |
| `months --into $S` | 1 minute | 7 KB | 0.2 GB |

- **Stage 8 waits for its download,** about 442,000 contracts at 260 a minute, a day and a half from 2026-12-24 22:25. Run earlier, it writes what is there, and the next run writes again only the stocks with new answers.
- **Its time** is an estimate from 0.35 s for each stock and day (2018's small chains) to 1.2 s (AMBUJACEM's of 2024), and 0.95 s in stage 4's whole run of 8 December.
- **In four parts,** `p` from 0 to 3, each stock in one part, all into the same `$S`:

  ```bash
  names=$(sed -E 's/^[A-Z]+:([^ ]+)-[A-Z0-9]+ .*/\1/' /srv/data/DATA_DOWNLOADER/OHLC/_state/left-fno.txt | awk -v p=$p 'NR % 4 == p {print "--underlying " $1}')
  python3 -B -m tools.fyers frames --stage 8 $names --from 2018-10-10 --to $T --into $S
  ```

## Moving them into place

None of these folders exists under `OHLC` yet (checked for all 99 stocks), so each is one rename, undone by the opposite one: `$S/1MIN/CHAIN/NSE/<stock>`, `$S/1MIN/FUTURES/NSE/<stock>`, `$S/3MIN/EQUITY`, `$S/5MIN/EQUITY`, `$S/10MIN/EQUITY`, `$S/1MONTH/EQUITY`, `$S/1MONTH/INDEX` and the records `$S/_state/left`.

**December's `EQUITY` days replace files.** Each old file is kept by a second name first, on the same disk and outside `OHLC`, then replaced by a rename, so a reader finds the old file or the new one, never neither:

```bash
cd /srv/data/DATA_DOWNLOADER/OHLC/1MIN/EQUITY/NSE/2026 && mkdir -p "$OLD"
for f in "$S"/1MIN/EQUITY/NSE/2026/2026-12-*.bin.zst; do n=${f##*/}; [ ! -e "$n" ] || ln "$n" "$OLD/$n"; mv -f "$f" "$n"; done
```

- **To undo it:** `mv -f "$OLD"/*.bin.zst .` in the same folder.
- **Install the new code first.** The old code's next stage 3 would write these days without the new symbols. The new queue's next stage 3 writes them by itself, so this swap only brings them earlier.
- The year file `1DAY/EQUITY/NSE/2026` follows at the end of the next round, or with `days --only EQUITY/NSE --year 2026` (7 minutes).
- **StrategySpace lists the 75 new `-EQ` names from the next day it scans.** `market_scan` reads a day's stocks once, so the December days it has accepted keep their old lists.

## Swapping the queue

Nothing was installed. Once this track and `fnofiles` have landed:

1. Move the staged files and their records into place, `fno`'s too: without its records the new queue converts all of MCX's history in one process.
2. Send the code: `bash tools/fyers/ship.sh`. It writes new files beside the running script, which is another file.
3. In `_state/topup.log`, check that the last stage's "day files exit" line is there. The old script takes a stage off its queue before converting it, so a stop during a conversion loses that conversion.
4. `tmux kill-session -t fyers-topup`. The download stops where it is; its line stays in `_state/topup.queue`, and the next start resumes it.
5. The old script converts nothing of stages 6 to 8. For each of them it finished since the staged runs, add a line with the stage and its last day: `printf '7 2026-12-24\n' >> _state/topup.convert`.
6. `tmux new-session -d -s fyers-topup 'cd /srv/dev_stack/HISTORICAL_DATA && bash tools/fyers/queue.sh'`. It takes the same lock, so it refuses to start beside the old one.

To go back: kill the session and start `_state/topup-queue2.sh` the same way. It reads the same queue and round files.

## What StrategySpace does with them

- **Most of the left stocks' options and futures cannot be run:** 96 of the 99 have no F&O lot size, and a run is refused with `no_lot_size`. IEX, IREDA and BAJAJHLDNG have one from the expiry of 2026-09-29, so a candle strategy on their options or futures can be run from then to their last expiries (from the admin rows of the test stack, 2026-12-24).
- **Nothing opens the coarser folders:** the scan lists 3,023 more names.

## Not proven

- **The 94 stocks not tried,** and every option after the expiries of December 2018: stage 8 was still downloading them.
- **A stock strategy with the coarser folders in place.** `check run` takes no stocks. That no stock's day list changes is held by a Rust test over the calendar and by reading the code.
- **The queue with the real `fno`,** which was built at the same time on another track, and any real download through it.
- `shellcheck`, which neither machine has; `bash -n` passes.

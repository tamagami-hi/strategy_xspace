# E17: the candle chain's IV and Greeks, from FYERS again and computed from 2026-09-01

The operator's decision of 2026-12-17: SRC-16 (`docs/records/decisions.json`). **Replaced on 2026-12-29 for what the replay and the simulator show: our own IV on every candle day ([E37](e37-own-iv.md)).** Task 1's asking again stands. Track `candlegreeks` builds tasks 1 and 2. Task 3 is the main session's, on `beonedge`.

## What was found (2026-12-17)

NIFTY's 1-minute chain files from 2026-10-06 to 2026-12-02 carry IV and delta on 70–90% of option candles most days, but on none on 12–17 Nov, 25–30 Nov and 2 Dec.

- **12–17 Nov and 25–30 Nov:** FYERS' kept `expired-greeks` answers hold the Greek columns with every value `null`. In the 17 Nov expiry's sampled answer, all 6,235 rows were null.
- **2 Dec:** the 8 Dec contracts were live at the download's run date (2026-12-03), so they were asked from `history`, which serves no Greeks.
- **A probe on 2026-12-17** asked the expired endpoint with Greeks again:
  - NIFTY 25700 CE, 17 Nov expiry: Greeks on all 1,925 candles;
  - NIFTY 25700 CE, 8 Dec expiry: Greeks on all 3,845 candles;
  - NIFTY 20850 PE, 17 Nov expiry (about ₹1): still null.
- A survey of every chain file's first 30 minutes, `.temp/scratch/scripts/data/fyers-day/greeks_survey.py`, lists the days and expiries without them.

## Task 1 (`candlegreeks`): the downloader asks Greeks again (`tools/fyers`)

`python3 -m tools.fyers greeks-again [--stage N] [--underlying NAME] [--from DATE --to DATE]` asks the expired endpoint with Greeks for every option contract of the chosen chains that:
- has a kept `expired-greeks` answer whose Greek values are all null, or
- was kept only from `history` (live at the run date) and has since expired.

**Kept beside the old answers, never over them (raw is never removed or overwritten):**
- the new answers go under a key of their own: the endpoint `expired-greeks-again`, or a dated one, whichever fits `kept.py`'s `parse_key`, `CONTRACT_ENDPOINTS` and `preferred()`;
- `frames` then prefers, window by window, the newest answer that holds Greeks;
- an answer that is still null leaves the older one in use.

**Running it:** the same token, limiter, workers and resume as `download`. A second run asks nothing it already holds. A `--dry-run` counts the requests.

**Tests** with the wide test world: a null-Greek contract is asked once and its new answer wins in the chain file; a still-null answer changes nothing; a live-at-run-date contract is asked once expired; the old answers are untouched; each test has a control.

## Task 2 (`candlegreeks`): computed IV and Greeks from 2026-09-01 where FYERS has none (`ssp-core`, `ssp-app`)

The candle chain view (the replay's and the simulator's chain, the leg Greeks of Payoff and Greeks) reads FYERS' IV and Greeks from the chain files (`IvForm::Fyers` in `ssp-core::candles::iv`) and shows `fyers_none` when the candle has none.

**On a candle day from 2026-09-01:**
- an option candle without FYERS' IV and delta takes them computed by `IvForm::Black76` from the candle's close, the future and the repo rate, as runs already can;
- each such value is marked computed: the chain's header says "IV, FYERS or computed", and a computed cell is marked so (a small "c" or its title);
- where Black-76 cannot price (under intrinsic, no rate, no future), the cause is named as today.

**Before 2026-09-01:** `fyers_none` stays.

**Tests:** a day after 2026-09-01 with a FYERS-less candle reads computed values marked computed; the same candle before the date reads `fyers_none`; a FYERS candle is unchanged; the goldens reproduce; each test has a control.

## Task 3 (main session, `beonedge`): run, reconvert, swap

1. `greeks-again --dry-run --list FILE` over every chain the survey names, then `greeks-again --list FILE` with the day's token (task 4, the operator's ask of 2026-12-18: the scan of the kept answers outlasts a token, so the real run asks the saved list).
2. Reconvert those chain days in a trial under `/srv/backup`, compare with live (only IV and Greek fields may change), back up, swap in, and stamp `candles.changed.json`.
3. Report how many candles hold FYERS' Greeks before and after.

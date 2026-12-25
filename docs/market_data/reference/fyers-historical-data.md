# Fyers history: the research and the plan

**Everything about Fyers is kept in this one file** (the operator, 2026-12-03: "keep all the fyers plan at one place"): the plan the operator decided first, then what was found, then the operator's note on saving.

## The plan (decided 2026-12-03, SRC-10, its downloader moved to tools/fyers the same day)

The operator: "i think today i will be able to get fyers subscription then we need to make a data downloading software and after it we can test on it", and "fyers download is a one time thing, we will do it once and then we will make tickvaults to download ohlc 1min data at end of day and save it per day, so that we never miss anything on data."

1. **Two pieces, in this order** (the operator, the same day: "Leave tick vault for now it comes later after strategy space and data is downloaded from fyers"; "tools fyers is the folder"):
   - **a one-time backfill from FYERS Prime** of everything before the archive, at 1 minute, by a downloader in this repository's `tools/fyers`;
   - **later, a daily end-of-day job in tickvault** (`~/PROJECTS/market_data_dwndr`) that saves each market day's 1-minute OHLC, one file per day, so no day is missed again.

   tickvault owns the `.bin` writer and codec, and its historical design ([tickvault's `docs/40-historical/historical-data.md`](../../../../market_data_dwndr/docs/40-historical/historical-data.md)) already stores candles as `MARKET_DATA/INDICES_HIS/<INDEX>/<date>.bin`, one file per day (BAR-4). The downloader writes through that codec, used read-only as a library and tickvault left unchanged, so the backfill and tickvault's later daily files are one format, as the operator's note below asks.
2. **What the backfill takes first:** for NIFTY and SENSEX (the operator: "i only care about nifty and sensex"), at 1 minute:
   - the spot, `NSE:NIFTY50-INDEX` and `BSE:SENSEX-INDEX`;
   - India VIX, if Fyers serves its history;
   - the current-month future;
   - expired weekly options, calls and puts, ATM ±15 strikes, with open interest.
3. **The order:** 1 Sep to 30 Nov 2026 first, because it overlaps this project's own per-second archive and so can be checked. Then back, a year at a time, to NIFTY's 2018-10-10 and SENSEX's 2023-08-07.
4. **Checked before it is trusted:**
   - minute by minute against the archive on the overlap (the spot and each option's close);
   - a sample against NSE's bhavcopy for the gaps the forum reports (below).

   Every gap is logged and none is filled (rule 5).
5. **Limits and time:**
   - at most 400 requests a minute, under Prime's 500; three breaches of the per-minute limit block the day;
   - about 2,200 requests a year of history, under an hour for 2018 to 2026;
   - it resumes where it stopped.
6. **Credentials are the operator's, and the login is theirs each day** (from FYERS' authentication docs, read 2026-12-03: https://fyers.in/api-docs/v3/api/authentication/individual-app/authentication-flow/):
   - **Once:** create an individual **non-trading** app in the API dashboard (https://fyers.in/web/api-dashboard/user-apps). It is data only, needs no static IP and gets historical data and quotes. Use the redirect URL `https://trade.fyers.in/api-login/redirect-uri/index.html`. The operator places the App ID and secret in a file outside git; the tool reads it and never prints it.
   - **Each day:** the tool prints the login URL, `GET https://api-t1.fyers.in/api/v3/generate-authcode?client_id=<app id>&redirect_uri=<url>&response_type=code&state=<random>`. The operator logs in on FYERS' own page and copies the `auth_code` from the redirect. The tool checks `state`, then posts `/api/v3/validate-authcode` with `grant_type=authorization_code`, `appIdHash` = SHA-256 of `app_id:app_secret`, and `code`. It keeps the `access_token` in a token file outside git and sends `Authorization: app_id:access_token`.
   - **The token** expires at 6:30 AM each day; errors -8, -15, -16 and -17 mean expired or invalid. The docs show a `refresh_token` but give neither its lifetime nor how to use it.
   - **The login is never automated:** no password, PIN or TOTP passes through the tool or Claude.
7. **Testing a strategy on it** is the `ohlc` run, built in C1 and E1 ([candles-plan](../next/candles-plan.md)). With no bid or ask, a fill comes at the next candle, not the next second's touch, so rupee figures differ from the per-second runs. What it tests is whether an edge holds across years and markets.

### Open: the operator's to decide

- **The daily job's source** (later, in tickvault): Fyers, if the subscription is kept, or the broker tickvault records live from.
- ~~How a missing value is stored~~: settled by BAR-5. The candle schema has no bid, ask or depth, and each candle carries flags that say whether it, its volume and its open interest are known (below).
- ~~Where a candle's own OHLC goes~~: settled by BAR-5, the schema's own open, high, low and close, with no `ohlc_*` day fields.
- ~~Where the timeframe is written~~: settled by SRC-11 and BAR-5, in the path and in the header.
- ~~The strike window~~: settled by SRC-11, every listed strike.

## The widened backfill (the operator, 2026-12-03 evening; SRC-11)

The operator: "i don't want to run the downloader script here in this machine, cause obviously its storage problem. do the script will run from my vps /srv/dev_stack/HISTORICAL_DATA and the data that are downloaded will be saved in /srv/data/DATA_DOWNLOADER/OHLC … i would prefer 1 min data up to anything that is available in the one minute data segment, this includes F&O and as well as equity or cash of all the stocks available by fyers, then when 1 min data expires i want the next time frames data like 3min, but don't include the time for which 1min data is available, and so on with 5min, then like this to the day and then at the very last the month. you need to decide the folder structure".

This widens step 2 of the plan above: every instrument FYERS serves, not only NIFTY and SENSEX, and every listed strike.

**Where it runs:**
- **The code:** `/srv/dev_stack/HISTORICAL_DATA` on `beonedge`, a copy of `tools/fyers` from `main`. It is standard-library Python; the VPS has Python 3.14. The folder is root's today, so the operator gives it to the `beonedge` user once.
- **The data:** `/srv/data/DATA_DOWNLOADER/OHLC` on the 1.8 TB data drive, 1.7 TB free on 2026-12-03.
- **Nothing is downloaded to `falcon`.** Only the tool's fixture tests run there.
- **One download at a time:** FYERS' limits are per app. Within it, up to 6 requests are in flight at once (`--workers`), all through the one limiter:
  - **Each request takes its own start slot,** 60 s divided by the per-minute cap after the last one, so at 300 a minute starts are 200 ms apart and at 400, 150 ms. No slot is shorter than 125 ms (`START_GAP_SECONDS`, 8 a second, under Prime's 10; `9286b50`), a floor that binds only if the cap is ever raised past 480. One worker asking at a time was bound by FYERS' answer time, about 63 a minute (2026-12-03).
  - **`--per-minute N` lowers the cap** (1 to 400, 400 by default), so more workers can fill FYERS' slow hours without the fast hours running at the 400 where FYERS answered rate-limit twice on 2026-12-04 00:55.
  - **One burst is one breach** (`98c9579`). A rate-limit answer counts a new breach only when its request started after the last counted breach's 65-second pause ended. An answer to a request started earlier, one in flight when the first came back, belongs to that breach. No request starts inside a pause: a worker whose slot falls in one gives it up and waits. So `_state/limits.json` counts breaches, not answers: `status` prints it as "Rate-limit breaches today: N (a run stops at 2)", and the stop reads "2 rate-limit breaches today, each burst of rate-limit answers counted once" (the fyersfollow track; until then both said "answers" and "times").
  - **Kept answers are read again only where a walk goes further than its coverage record** (the fyerswalk track; "A restart resumes each walk" below). Until then a walk whose finest step stopped refused (most often FYERS' -50 at the oldest window) was walked again on every run, rereading each kept answer to rebuild its gaps: on 2026-12-06 that took stages 1 to 3 about an hour on one core before stage 4 resumed, and on 2026-12-07 36 minutes with six parsers. `--parsers N` reads kept answers (unpack and parse) in N processes, started through forkserver; 1, the default, reads them in the workers' threads.
- **The daily login, over a forwarded port** (the operator, 2026-12-03: "the redirect is set to localhost:45896 … port forward it to this pc over ssh, i will sign in from here using browser … login should be a script in this laptop which does this and does port forwarding and when its done, it should close port forwarding as well"). Built in D69 task 3 (`fb17110`):
  - **The laptop script** (`tools/fyers/login.sh`) runs one `ssh -L 45896:127.0.0.1:45896 -o ExitOnForwardFailure=yes beonedge` that starts the VPS's `python3 -m tools.fyers login --listen 45896`. It opens the printed FYERS login address in the laptop's browser.
  - **The operator signs in** on FYERS' own page. FYERS redirects the browser to `localhost:45896`, which the forward carries to the VPS.
  - **The listener on the VPS** binds 127.0.0.1 only. It takes `auth_code` and `state` from the redirect and checks the state. It then exchanges the code with `appIdHash` from the API keys kept on the VPS, as FYERS documents, and saves the token there. The browser is told the login was received.
  - **When it ends:** once the token is saved, or after a 5-minute timeout, the remote command exits, which ends ssh and closes the forward.
  - The redirect URI in the VPS's credentials file (`redirect_uri`) must match the app's registration exactly, and be `http://localhost:45896/…` (or `127.0.0.1`): the listener refuses any other before it binds, an `https` one included.
  - Port 45896 was free on both machines on 2026-12-03.
  - No password, PIN or TOTP passes through the tool.
  - **Once, on `beonedge`:** the credentials file (JSON with `app_id`, `app_secret` and `redirect_uri`) and the token file live outside `/srv/dev_stack/HISTORICAL_DATA`, which the tool refuses for both. `login.sh` starts the VPS side under `bash -lc`, so `~/.profile` there exports `FYERS_CREDENTIALS`, `FYERS_TOKEN` and `FYERS_OUT=/srv/data/DATA_DOWNLOADER/OHLC`.
  - **Each day, on the laptop:** `bash tools/fyers/login.sh`. It exits with ssh's status: 255 when the laptop's port is taken, 1 when the VPS's is, 124 after 330 seconds.
- **The copy on the VPS** (D69 task 5): `bash tools/fyers/ship.sh` sends `main`'s `tools/fyers` with `git archive`, checks every file's sha256 on both sides, deletes nothing there, and runs `plan --dry-run` with Python 3.14 as the smoke test.

**The timeframe ladder.** For each instrument, 1 minute covers everything FYERS serves at 1 minute. A coarser timeframe is kept only for the time before the finer one's first candle, never for time a finer one covers. The day is the exception: `1DAY` covers every day, from FYERS' daily candles and the minutes (SRC-15). The steps are 1, 3, 5, 10, 15, 30, 60, 120 and 240 minutes, then 1 day, then 1 month. The week is left out, as the operator's order goes from the day to the month.
- **Expected:** FYERS' docs date all minute data from 2017-07-03 [D] and expired options from 2018-10-10. If so, the 3- to 240-minute folders stay empty, and the ladder is 1 minute, then the day before it, then the month before the day. The tool asks rather than assumes: it probes each step only for the span before the finer one starts.
- **Observed (2026-12-06):** FYERS answered -50 "Invalid input" for the 1-minute window 2017-11-20 to 2018-02-27 of 1,421 series (NIFTY, India VIX, 47 other NSE indices, about 1,300 NSE stocks and 77 live futures), and served the window from 2018-02-28 in full (NIFTY's held 25,483 candles). So FYERS' minute history starts somewhere inside that window, not on 2017-07-03.
- **A gap inside a covered span** (a missing minute or day) is logged in the gap log, never filled from another timeframe (rule 5).

**The folders:**
```
/srv/data/DATA_DOWNLOADER/OHLC/
  1MIN/                                   intraday timeframes: one file per day
    INDEX/NSE/NIFTY/2024/2024-03-28.bin     an index's spot (NIFTY, BANKNIFTY, INDIAVIX, ...)
    INDEX/BSE/SENSEX/2024/2024-03-28.bin
    CHAIN/NSE/NIFTY/2024/2024-03-28.bin     NIFTY's nearest-expiry chain, ATM ± 50 listed strikes, one frame a minute (BAR-6)
    CHAIN/BSE/SENSEX/2024/2024-03-28.bin
    CHAIN/NSE/BANKNIFTY/2024/2024-03-28.bin every other index with F&O the same way (BAR-7)
    CHAIN/NSE/RELIANCE/2024/2024-03-28.bin  a stock's options the same way, its cash candle as the spot (BAR-7)
    EXPIRY/NSE/NIFTY/2024/2024-03-28/2024-04-25.bin
                                            a later expiry's chain that day, NIFTY and SENSEX only (SRC-26)
    EXPIRY/BSE/SENSEX/2024/2024-03-28/2024-04-05.bin
    FUTURES/NSE/NIFTY/2024/2024-03-28.bin   an underlying's futures that day, in the candle schema
    FUTURES/NSE/RELIANCE/2024/2024-03-28.bin
    FUTURES/MCX/CRUDEOIL/2024/2024-03-28.bin
                                            a commodity's futures the same way (SRC-27)
    FNO/NSE/BANKNIFTY/2024/2024-03-28.bin   every strike, every expiry and the futures of one underlying that day (SRC-27)
    FNO/BSE/RELIANCE/2024/2024-03-28.bin    BSE's stocks too, which have no chain
    FNO/MCX/CRUDEOIL/2024/2024-03-28.bin    a commodity's futures and options
    EQUITY/NSE/2024/2024-03-28.bin          every stock's cash candles that day, frame by frame
  3MIN/ 5MIN/ 10MIN/ 15MIN/ 30MIN/ 60MIN/ 120MIN/ 240MIN/
                                          EQUITY alone, only the candles before a finer step begins
  1DAY/                                   the indices' and stocks' days, FYERS' daily candles or 1MIN (SRC-15): one file a year
    INDEX/NSE/NIFTY/2024.bin                an index's days in 2024, one frame a day
    EQUITY/NSE/2024.bin                     every stock's days in 2024, frame by frame
  1MONTH/                                 the months before the days begin, one file a year (E32 T5)
    EQUITY/NSE/2006.bin
    INDEX/BSE/DOL100/2025.bin
  _coverage/   per instrument, which timeframe covers which span: what the ladder and a reader use
  _raw/        FYERS' answers as received, zstd: the source for rebuilding any .bin without downloading again
  _state/      checkpoints, the gap log, the error log, the rate-limit breach count, run logs
```
- **Every F&O underlying's options are in `CHAIN`, its futures in `FUTURES`:** NIFTY's and SENSEX's since BAR-6 (`f66f71a`), every other index's of stage 2 and every stock's of stage 4 since BAR-7 (`41f59cc`, the operator's answer to Q-91). `frames` writes no `FNO` day file any more; since E32 (SRC-27) `fno` writes one for every underlying ("The wide files" below). No script removes anything in `_raw`.
- **NIFTY's and SENSEX's later expiries are in `EXPIRY`** (SRC-26, "The expiry files" below), one folder a day and one file an expiry. The nearest expiry is only in `CHAIN`.
- **Why one file per day under the minute folders:** a day is what the engine opens. A chain file per underlying per day matches the archive's `INDICES/<INDEX>/<date>.bin`, and an equity file per day matches the archive's per-day stock file. The year folder keeps each folder near 250 files.
- **The day files (SRC-15, E14):** `python3 -m tools.fyers days` writes `1DAY` for the indices and stocks of stages 1 to 3 only, never a chain, futures or F&O file. A year is one file because a year of days is about 250 frames.
  - **Where a day comes from:** FYERS' own daily candle wherever a kept `1DAY` answer has that day, so its close is the exchange's. Otherwise the day is built from the `1MIN` day file. A minute file is read only for the instruments and days the daily answers lack.
  - **The file:** BAR-5's schema with the timeframe `1DAY` and the year as its period, one frame a day stamped at the day's 00:00 IST. The source says where the bars came from: `fyers 1D`, `fyers 1MIN`, or `fyers 1D+1MIN` when a year holds both. An index's file lists its one instrument. `EQUITY`'s lists every stock of the year, and a stock that did not trade that day has its flags at 0.
  - **A bar built from minutes:** the open is its first minute's open, the high and low are its minutes' extremes, the close is its last minute's close, and the volume is its minutes' sum when every minute's volume is known, else unknown.
  - **An impossible bar is left out as unknown, never repaired** (SRC-23): one whose high is below its open or close, or whose low is above them or below 0. A daily candle that is so gives way to the day's minutes. A bar built from minutes that is so is not written, and the run names it with its prices and its reason. A bar takes all its prices from one source, so the fault is in the minutes themselves: a FYERS minute whose own high or low does not hold its open or close, at the day's extreme or its edge. An earlier year file that holds such a bar is written again without it. Readers take the day as any day a stock did not trade: no bar.
  - **The close is not the exchange's** in a bar built from minutes: the minutes end at 15:29, so NIFTY's bar for 2024-06-04 closes at 21,996.45 where NSE published 21,884.50. Its open, high and low match NSE's for that day.
  - **Gaps:** a day with missing minutes is built from the minutes it has (the gap log names them). A minute file that cannot be read, or holds another day, is named and left out.
  - **Runs:** a year whose file is up to date is not built again unless `--again` is given (E14 T4). `--only INDEX/NSE/NIFTY` and `--year 2026` narrow a run.
    - A year from FYERS' daily candles alone is up to date when its bars are exactly the daily answers' bars: the same instruments on the same days with the same values, and no minute file on any other day. So a stock added on a held day, a bar dropped as impossible and a corrected value each rebuild the year.
    - A year from minutes alone is up to date when it holds a bar for the day of every minute file and none of its bars is impossible. No minute file is read to tell, so a minute file written again for a held day needs `--again`.
    - A year built from both is always built again, reading its minutes, but is written only when its bytes change.
  - **The days after the backfill** (the operator, 2026-12-21: "I would like to now download the data after 2nd December"): `python3 -m tools.fyers topup [--stage 1|2|3|4|6|7|8] [--dry-run]` (6 and 7 are MCX, 8 the stocks that left F&O, both below) asks for the `1MIN` candles since the download's run date (`_state/run.json`), each instrument from the second after its last kept answer, so nothing held is asked again and the next top-up carries on.
    - It needs symbol masters of the last day asked (`python3 -m tools.fyers masters`, no login). Today counts from 16:00 IST; before that it stops at yesterday.
    - Spots and live contracts come from `history` and `history-oi`, contracts expired since the run date from the expired route with Greeks, up to their expiry. FYERS lists expired contracts only up to yesterday (a range that ends today is refused, -50), so a contract expiring on the last day asked waits for the next top-up.
    - **An expired NSE or BSE future is asked whole, once** (E32 T9): the 100 days up to its expiry from the expired route, whatever was kept of it while it was live, because those answers hold other contracts' candles up to the last futures expiry before they were asked ("Which candles of a live future are its own" below). A second top-up asks nothing of it.
      - 100 days, one request, is the whole life: of the 17,691 futures of NSE and BSE that expired from 2018-10-25 to 2026-11-26, the download asked 1,019 for days before that too, and not one had a candle there. The window never starts before FYERS' expired route does (NSE 2018-10-10, BSE 2023-08-07).
      - Options need none of this: a live option's candles are its own, so it goes on from where its answers end.
      - `--dry-run` counts one request for each such future. It counts no contract that expires on the day it runs, since the run asks none.
      - The queue writes the days from the run date on. The earlier ones are written again by hand, `frames --futures-only` and `fno`, each from the first day of that window (2026-09-21 for NSE's December, 2026-09-23 for BSE's).
      - 224 futures of NSE on 30 December and 17 of BSE on 1 January ([the count](../reports/2026-12-25/futures-own-candles.md)).
    - It leaves `run.json` and `_coverage` alone, so `download` still resumes as before. `frames --from <run date> --to <last day>` then writes the new day files. What was listed after the run date's masters has its files too (E32 T4; "What the run date's lists do not name" below).
  - **MCX commodities** (the operator, 2026-12-23: "add this to the downloader job", then "MCX should also contain historical data from when the broker provides, like 2018 till present"): two more stages of the same command, `topup --stage 6` for the futures and `topup --stage 7` for the options, each `1MIN` with open interest since 2018-10-11.
    - The contracts are those of FYERS' own list (`MCX_COM.csv`, now fetched with the other symbol masters: 32 commodities and indices, 10 with options, about 19,300 live contracts on 2026-12-23) and those FYERS lists as expired. The expired lists are asked with a live future's symbol (`MCX:CRUDEOIL27JANFUT`); the files are kept under `MCX:CRUDEOIL`, whichever future was asked.
    - A live contract is walked back to its first candle, then topped up by day; once expired it is asked whole from the expired route. MCX trades to 23:30 or 23:55, so the last day asked is always yesterday. The newest expiries come first, and crude oil, natural gas, gold and silver before the rest of the live contracts.
    - FYERS gives no IV or Greeks for MCX, so none are asked. A commodity with no contract listed today cannot be asked for its expired ones, so any that MCX has dropped since 2018 are missing.
    - The answers are kept raw (`_raw/`), and `fno --exchange MCX` writes their day files, `FNO/MCX` and `FUTURES/MCX` ("The wide files" below). Nothing reads them yet: StrategySpace knows NSE and BSE only.
    - **A live MCX future's candles start before its own listing**, as SRC-14 found for NSE: `CRUDEOIL27FEBFUT` answers from 2018-06-28, so its early days are other contracts' candles, up to the last expiry before it was asked ("Which candles of a live future are its own" below); the expired route gives each older contract by itself.
    - Tested on FYERS on 2026-12-23: 414 options and one future listed for crude oil's December 2026 expiries; `CRUDEOIL26DECFUT` gave 11,635 candles for 2 to 18 December, 09:00 to 23:54.
  - **Stocks that left F&O** (SRC-25, E26 T5): `topup --stage 8` asks for the `1MIN` futures and options, since 2018-10-10, of the NSE stocks that are still listed and were out of F&O at the run date or are today. The other stages ask only for the underlyings of the day's list, so ACC, MRF, IGL, ZEEL and the like were never asked. Dhan gives no expired futures, and options only for five years and near the money, so FYERS is the one source.
    - **Finding them:** every stock of the newest `NSE_CM` list that is not in F&O on both days is asked for its expiry lists, nine windows of 366 days up to yesterday, about 19,000 requests for 2,100 stocks. No window is left out because a stock's minutes start later: a minute walk ends at its first empty 100 days, and a renamed stock's minutes may start at the new name, so neither proves there was no F&O. A symbol refused with -50 for both its newest and its oldest window is passed over, and asked those two again on the next run.
    - `_state/left-fno.txt` lists the stocks found, one a line: the symbol, the first expiry, the last. `_state/left-fno-asked.jsonl` holds the day each stock was asked to, so a run on a later day does not ask the newest window again; after 28 days it does, in case the stock came back and left.
    - **The order:** the contract lists, every future, then the options of expiries before 2022-01-01, then those since, each part from its oldest expiry, because Dhan's window grows from the recent end.
    - A contract is walked, kept and recorded in `_coverage` as stage 4's expired ones are, options with the Greeks. Its gaps are checked against NIFTY's days up to the run date. `frames --stage 8` writes its day files (E32 T4; "What the run date's lists do not name" below).
    - `--dry-run` needs no token: it counts the expiry lists not held, then, from the lists held, the contract lists, futures and options left, one request each or more.
    - **Not found this way:** a stock whose symbol is gone (`HDFC`, `PVR` and `MINDTREE` are refused). A stock that now trades in another series is found under its new symbol: FYERS lists RAYMOND's contracts of 2018 and 2019 under `NSE:RAYMOND-BE`.
    - Tested on FYERS by hand on 2026-12-24: `NSE:ACC-EQ` lists twelve futures and option expiries in 2022, and `NSE:ACC22JUNFUT` has minute candles.
  - **Contract lists FYERS answered short** (SRC-30, E26 T7): `python3 -m tools.fyers lists-again [--expiry <day>]... [--underlying <name>]... [--dry-run]` asks a stock's short contract list once more, then for the contracts the new list adds. No other command asks a kept list again.
    - **The rule:** a list of an NSE or BSE stock is short when it names no future and holds fewer than a quarter of the contracts usual for that stock, the median of its lists of up to three expiries before and three after. Both halves are needed, as the kept lists of 2026-12-25 show:
      - ten other lists since 2018 are under a quarter of their neighbours, and each names its future (OFSS's of September 2019 is its future alone);
      - 171 lists of 29 June 2023 name no future and are whole, because that expiry was moved to the 28th, whose lists name it.
      - An index's weekly lists name no future and MCX lists futures and options under different days, so neither is judged. A stock with one list alone is not judged either.
    - **What it finds:** the 49 lists of 27 October 2026 and no other, by a dry run on `beonedge` on 2026-12-25 (26 s).
    - **What it keeps:** the second answer goes under a key of its own, `lists/contracts-again/<underlying>/<expiry>`, and the first stays as it was. Whatever reads a contract list then takes the one with more contracts, the first when they are equal: `download`, `topup`, the dry runs of `plan` and stage 8, and the progress page. The day files' writers and `unconverted` read no contract list; they go by the kept candles.
    - **The contracts:** it asks for each contract of those lists as `download --stage 4` would, futures first, under the same keys and coverage, so nothing held is asked again. `download --stage 4` would find them too, but it first walks every stock and asks again what FYERS has refused. `topup` would not: it asks nothing of an expiry before the run date. For an expiry since the run date it is the other way round: this command asks the list alone and `topup` the contracts.
    - It names each list that still has no future or is under a quarter, and each one FYERS did not answer. An answered list is never asked a third time; one FYERS refused is asked on the next run. The login's end, the limit guard and a lost network stop it with `download`'s exit codes (3, 4, 5), and the next run goes on from there.
    - `--dry-run` needs no token: it names the short lists and counts the requests, the contracts from the neighbouring lists until the list has been asked again, then exactly.
    - It is a download like the others, so stop the queue first (one download at a time). For October 2026, from `/srv/dev_stack/HISTORICAL_DATA`: `lists-again --expiry 2026-10-27 --dry-run`, then the same without `--dry-run` and with `--per-minute 300`. Run on 2026-12-25 between 11:37 and 12:08: 49 lists, all whole, and 7,793 contracts.
    - **The day files after it,** by hand: `frames --stage 4` and `fno --exchange NSE`, each `--from 2026-07-20 --to 2026-10-27` (the 100 days asked of an October contract) with an `--underlying NAME` for each stock. `unconverted` names the new answers until `fno` has written them, but not the `CHAIN` files, because it takes one day file inside an answer's window as enough.
  - `topup --to <day>` caps the last day asked; for stage 8, the last expiry.
  - **The queue** (E32 T6, `tools/fyers/queue.sh`; before it, `_state/topup-queue2.sh` on `beonedge`): the top-up from the run date to the current day, in tmux `fyers-topup`, until it is stopped (`tmux kill-session -t fyers-topup`). `bash tools/fyers/queue.sh`, from `/srv/dev_stack/HISTORICAL_DATA`; one copy at a time.
    - Each line of `_state/topup.queue` is one `topup --stage` call, asked in order; a line leaves when its download is done. With the queue empty and every conversion finished, it writes the `1DAY` year files, and once a newer weekday is over it begins a new round: stages 1, 2, 3, 6, 4, 7.
    - **Every stage's download is followed by all its day files,** in the background, while the next stage downloads:

      | stage | commands | days |
      | --- | --- | --- |
      | 1 | `frames --stage 1`, `expiries`, `fno` | from the run date |
      | 2, 4 | `frames --stage N`, `fno` | from the run date |
      | 3 | `frames --stage 3` | from the run date |
      | 6, 7 | `fno --exchange MCX` | from 2018-10-11, since an MCX contract is asked whole again once it expires |
      | 8 | `frames --stage 8`, then one `fno --exchange NSE` with an `--underlying NAME` for each stock of `left-fno.txt` | from 2018-10-10 |

    - One conversion runs at a time, under `nice -n 15`, `ionice -c 3` and `ulimit -v` (3,000,000 KB; `MEMORY_KB` changes it). Its output goes to `_state/frames/topup-stageN.log`, its exit code and last line to `_state/topup.log`.
    - What waits to be converted is in `_state/topup.convert`, one stage and last day a line. A line leaves when its conversions have run, so the next start goes on with those a stop cut short. One that fails is named in the log and not run again by itself.
    - A rejected token waits for the next login, a network error asks again after a minute, the limit guard waits for midnight, and any other failure stops the queue with its exit code.
    - **Stage 8 is in no round.** A stock that leaves F&O at an expiry is out of the next day's lists, so no round asks for the last days of its contracts. Add a line `8` to `_state/topup.queue` after such an expiry.
  - **The daily candles:** `python3 -m tools.fyers daily [--stage 1|2|3]` asks for them with the day's token, under the same limiter as `download`.
    - For each spot and stock it walks back from its first minute in stage 5's windows, so the daily answers stage 5 kept (283 instruments on `beonedge`, some from 1997) are read again rather than asked.
    - It then asks the span its minutes cover, in windows of 366 days.
    - A second run asks nothing.
  - **Measured:** on `beonedge`, NIFTY's 2,226 days built from minutes (2017-12-07 to 2026-12-02) took 14 s and matched a separate recount of every minute file.
  - **Readers:** the market data API's `1d` candles (`ssp-core::candles::year`, E29).
- **The spot has a file of its own and rides in its chain:** an index's candles are in `INDEX` and a stock's in `EQUITY`, and every `CHAIN` file also carries its spot's candle (for a stock, its own cash candle, read from the same kept answers as `EQUITY`) and India VIX's. The futures are in `FUTURES` under the chain's name.
- **A group's folder is its master name made safe** (`aa24541`, `names.folder_name`): each character outside A-Z, a-z, 0-9, `.`, `_` and `-` becomes `_`, so `SME IPO` is `SME_IPO` and `M&M` is `M_M`. A name already safe is its own folder, so the 61 folders on `beonedge` written before 2026-12-07 keep their paths. On the masters of 2026-12-03, 111 names change: 109 stage 2 index names with spaces (`NIFTY 200` to `NIFTY_200`, `Nifty Waves` to `Nifty_Waves`) and stage 4's `M&M` and `GVT&D` (`M_M`, `GVT_D`). `BAJAJ-AUTO` and `NAM-INDIA` keep their names.
- **Two groups never share a folder** (`df6266b`). `frames` names every stage's groups on every run, whichever stages it writes. A folder two groups would share (two names made alike, or one name for two symbols) stops the run before any day file is written: exit 1, with the folder and both groups named. The masters of 2026-12-03 have no such pair.
- **Who reads the folders:** `check` finds a day by the archive's index folder name (`NIFTY`, `SENSEX`, ...), and those names are all safe already. Besides `check`, the Rust crates read the tree since D73: `ssp-core::candles` reads each file, the app's `SSP_CANDLES_DIR` points at the root, `GET /api/v1/market/candle-days` lists the days from the file names, and the replay opens a day with `"source": "candles"` and the dashboard draws it ([http-api](../../plans/next/http-api.md) §7; `ssp-app check candles` decodes a root's files). The replay reads `1MIN` only, an `ohlc` run `1MIN` to `60MIN` (E1), neither a `.partial` or a misnamed file, and nothing writes there; the dashboard reads it through the app. tickvault does not read it. tickvault's daily end-of-day saver (SRC-10), when built, writes the same layout, so it must name folders by the same rule and keep the master's name in the header.
- **The `.bin` format** follows the operator's saving rule below and tickvault's codec (BAR-4). BAR-5 settled the two points left open above: a missing value is marked by each candle's flags, and a candle's own OHLC is the schema's own open, high, low and close. "The candle files" and "The chain files" below give the layouts.

**The order:**
1. NIFTY and SENSEX: the spot, India VIX, futures and options. 1 Sep to 30 Nov 2026 first, checked minute by minute against the archive, then back to the start.
2. The other indices' spots and F&O (BANKNIFTY, FINNIFTY, MIDCPNIFTY, BANKEX).
3. Every NSE stock's cash candles.
4. Every stock's F&O.
5. The coarser timeframes, for the spans before 1 minute starts.

`topup` adds stages 6 and 7 (MCX futures and options) and 8 (the F&O of NSE stocks that left it), described with the top-up above.

**Scale (estimates, not measured):**
- **NSE cash:** about 2,000 stocks × 35 requests (100 days each since 2017-07-03) is about 70,000 requests, about 3 hours at 400 a minute.
- **Index options with every strike:** a few hundred thousand requests.
- **Stock options:** around a million or more.
- **Altogether:** several days at 400 a minute, under the 500,000-a-day cap. The download stops each morning when the token expires at 06:30 and resumes after the operator's login. One month of Prime should be enough.

**Known limits:**
- **Survivorship:** FYERS' symbol master lists today's instruments, so stocks delisted or renamed before today may be missing. The same holds for F&O: stages 1 to 4 find expired contracts only for underlyings with a contract in the day's master; stage 8 of `topup` finds those of stocks still listed.
- **Stock F&O:** whether the expired endpoint serves stock F&O, and from when, is checked in step 1's probe.

**Running it (D69 task 4).** On `beonedge`, in `/srv/dev_stack/HISTORICAL_DATA`, with the day's token:
- `python3 -m tools.fyers masters` fetches the four public symbol masters (`NSE_CM`, `BSE_CM`, `NSE_FO`, `BSE_FO`) into `_raw/masters/<date>/`. No login is needed, and a download refuses to start without them.
- **Answers come gzip** (`3d7514a`): every request, the masters' too, asks `Accept-Encoding: gzip`. An answer marked gzip, an error's too, is unpacked before it is read; any other answer is read as it came. The kept `_raw` answers are the same decoded JSON as before. Until then every answer crossed `beonedge`'s line as plain JSON: on 2026-12-06 the kept answers held about 162.8 GB of it in 787,502 files, 5.5 times their zstd size.
- `python3 -m tools.fyers plan --dry-run` counts the requests per stage at 1 minute, for stage 5 per coarser step, and the Greek re-asks, calling nothing. It counts to the day before the pinned run date (today, before a download has pinned one) and reads that date's masters, or the newest kept when that day has none. Contracts are counted exactly once their expiry and contract lists are kept; while only some contract lists are kept, the expiries not yet listed are counted at the kept lists' mean; before any, they are estimated from those masters' contracts, which undercounts (on 2026-12-03 NIFTY's first 14 weekly lists held 501 contracts each, against the master's guess of a few dozen).
- `python3 -m tools.fyers download [--stage N]` runs stages 1 to 4 at 1 minute, then stage 5, the coarser steps, over the same instruments. It resumes from `_state/checkpoints.jsonl`.
- **A contract listed twice is asked once** (D69 task 8, `66aa72d`; the run of 2026-12-03 stopped at 23:44 after 72,800 requests, when FYERS listed `NSE:NIFTY23JUN14200CE` twice and two workers wrote one coverage file through one temporary name). The jobs are made unique before the pool, and every JSON file is written through a temporary name of its own process and thread.
- **A restart resumes each walk from its coverage record** (D69 task 10, after the restart of 2026-12-03 23:58 read all 79,700 kept answers again; then the fyerswalk track). The record is used when it answers the walk about to be made: the same endpoint (an option kept under `expired` is walked again under `expired-greeks`), and its first window ending at this run's boundary. A record with no window at all is walked again from the start.
  - Each step the record holds as finished is kept without asking FYERS or reading `_raw`.
  - A step whose walk stopped refused asks only the window FYERS refused (a -50 there is first checked for the oldest edge, as "How the ladder walks" says). If FYERS refuses it again, the record stays as it was and none of its kept answers is read: one request, so a lasting -99 is asked once, without its pauses. If FYERS answers, the walk goes on from there, and that step's kept answers are read once to rebuild its gaps.
  - Steps the record does not hold yet, such as the coarser steps when stage 5 first meets an instrument, are walked back from where the finer steps' cover begins. The finer steps' recorded gaps are kept, so stage 5 reads no 1-minute answer.
  - The reference days (NIFTY's, SENSEX's), which the gap check needs, come from those indices' own records the same way: only the windows their records name are read.
  - The expiry and contract lists are still read, because they name the instruments. The run's last line counts the instruments covered before and not read, a walk still refused at its refused window among them.
- **A week of mornings** (D69 task 6):
  - The first download pins its run date in `_state/run.json`, and every resume walks to the day before it with that date's masters, so a resume on a later day asks for nothing it already holds. A run begun before the date was pinned keeps the date its checkpoints show (the day after its newest window). A later backfill starts a new run date when that file is removed.
  - Requests are counted per Indian day in `_state/requests.json`. The run stops cleanly at 490,000, under FYERS' 500,000-a-day cap (400 a minute would reach 576,000).
  - A server error (HTTP 5xx or 408, FYERS' code -99 "Something went wrong. Please contact support" (D69 task 12), or any answer that is not FYERS' JSON, such as a Cloudflare block page; review-130) or a network error is asked again three times, after 30, 60 and 120 seconds. A network error is any answer not received whole: no connection, a reset, a timeout, a gzip body that does not unpack, or an answer cut short before its declared length (every `http.client.HTTPException` since `f821c0a`; before it, a cut-short answer ended the run with exit 1, which the loop does not resume). A server error that lasts is logged and asked on the next run once, without the pauses (a window in `_state/errors.jsonl` from an earlier run gets no retries), so windows FYERS always answers -99 for cost one request a run, not 3.5 minutes; a network error that lasts ends the run with exit 5.
  - A master symbol that could not be kept as a file name is logged as skipped and never asked.
  - The run stops cleanly on a rejected token (exit 3), and at the second breach or the daily stop (exit 4). Answers to the burst that makes the second breach do not add to `_state/limits.json`, so it reads 2 after the stop, not 4 as on 2026-12-05 (`98c9579`).
- `python3 -m tools.fyers status` shows the token, the run date, the masters' date, what is kept by step and kind (with the Greeks refused), the instruments covered, the requests still failing, the skipped symbols, the gaps, the option series and windows still to ask again with Greeks, the day's request count and the day's rate-limit breaches.
  - **Failing is what the next download asks again** (the fyersfollow track). "Failing: N requests, asked again on the next download" counts a request from `_state/errors.jsonl`, not kept since, only when the walk will ask it, decided as the walk decides: it must be on an endpoint the series is walked on for the run date (`history` for a spot, `history-oi` for a live contract, `expired` or `expired-greeks` for an expired one, a contract expiring on the run date included), and either the series has no coverage record yet, its record names another endpoint (so its walk starts again), or that step's walk stopped `refused`. A list FYERS refused is always asked again, but for one `lists-again` asked, which only that command asks. "Not asked again: N refused requests (before a series' first day on FYERS, or on an endpoint the download no longer asks)" counts the rest: the windows and probes refused at an oldest edge whose walk ended `start` (in the fixture world 6 for India VIX at 1 minute, and 3 for each of its coarser intraday steps), and the -300 `history-oi` refusals of the 2026-12-03 SENSEX contracts, now walked on the expired endpoint. Until then every refused key was counted as failing. Without a pinned run date, `status` takes the date the next download would pin.

**How the ladder walks, as built:**
- **Index and cash series** are walked back from yesterday in 100-day windows (366 for the day and the month) until an empty window. Each coarser step is then probed once for the time before the finest start, as the operator asked.
- **Where FYERS' history starts** (the fyerswalk track). A window FYERS refuses with -50 is at the oldest edge when the window before it is refused with -50 too (one request more). The refused window is then bisected by day until the first day FYERS accepts is found, about 7 requests for a 100-day window: each probe asks from a day to just before the oldest day accepted so far, so the accepted probes join without overlap and are kept like any window. The step then stops as `start`, which is no refusal: an index or a stock goes on to the coarser steps before that day, and a contract does not, as for any contract whose walk did not run into an empty window. A coarser step asks the finer step's first day first, so a coarser step whose own first window FYERS refuses costs 4 requests. A -50 whose older window answers, or any other refusal, still stops the walk as refused; the older answer is kept but is no part of the cover or its gaps. A step in which FYERS accepted nothing at all, not even its newest day, stays refused.
- **Contracts** are walked back from their expiry, every listed strike. An underlying's contracts of every expiry, newest first, then its live ones, go to the workers as one queue, so a contract held in a server error's retries (30, 60 and 120 seconds) holds only its own worker; until 2026-12-04 each expiry waited for its slowest contract, and SENSEX futures that FYERS answers -99 for stalled every worker about 3.5 minutes an expiry. A walk stops where the series starts inside a window, without an empty probe, because the expired endpoint serves nothing before NSE's 2018-10-10 or BSE's 2023-08-07 at any resolution. Coarser steps are asked for a contract only when its 1-minute series ran into an empty window.
- **A contract expiring on the run date** (the fyerswalk track) is taken from the masters and walked on the expired endpoint like a listed expired contract: back from the end of its expiry day, an option with the Greeks and a future without, under `<underlying>/<expiry>`, at the head of its underlying's queue as the newest expiry. The expired endpoint's expiry lists stop the day before the run date, so they never name it. The run date 2026-12-03 is a SENSEX weekly expiry: until this, its 520 contracts were asked on `/data/history` as live, which answers -300 once a contract has expired (3,729 refusals by 2026-12-07), and none was kept. Their old `history-oi` records name another endpoint, so they are walked again once. Contracts expiring after the run date stay live (`history-oi`, to the day before the run date). So a run whose date is an expiry day asks that day's contracts on the expired endpoint from the start; what FYERS serves for a contract on the evening of its expiry day is not known.
- **IV and the Greeks** (the operator, 2026-12-04: "download the IV and greeks as well and what every greeks fyers give download them as well"; D69 task 9): every expired option is asked with `include_greeks=1`, which adds `implied_volatility`, `delta`, `gamma`, `theta` and `vega`, each kept by its column name and left null where FYERS has none. Futures are asked without it, because FYERS refuses Greeks for them, and live contracts have none, because `/data/history` serves no Greeks (the option chain gives only today's). An option kept before Greeks were asked is asked again once, after the stage's new work, under its own key. The dry run counts one request for each window its plain walk kept, which is what the re-ask asks, and `status` names the series and the windows. A window whose Greeks FYERS refuses (FYERS' own JSON error, such as code -50) is kept in the checkpoints as `refused` and logged in `_state/errors.jsonl`, and that window is asked plain under `expired`, or read from the plain answer already kept, so no candles are lost; a restart asks neither again (D69 task 11).
- **Greeks asked again** (SRC-16, E17 task 1). In November and December 2026 FYERS answered some expired options with Greek columns that were all null (NIFTY's 17 Nov expiry: all 6,235 rows of a sampled answer), and the 8 Dec contracts, live at the run date 2026-12-03, were kept from `/data/history`, which serves no Greeks. A probe on 2026-12-17 got Greeks for both near the money, and none for a deep out-of-the-money one. `python3 -m tools.fyers greeks-again [--stage N] [--underlying NAME] [--from DATE --to DATE] [--dry-run] [--list FILE]` asks the expired endpoint with `include_greeks=1` again, at 1 minute, for each kept answer of a chosen chain's options that:
  - is an `expired-greeks` answer with candles whose Greek values are all null, or
  - is a `history-oi` answer with candles of a contract that has expired before today (the day the command runs, not the pinned run date) and has no `expired-greeks` answer.
  - Each is asked over the same window as the answer it stands for, and kept under the endpoint `expired-greeks-again`, beside the old answer, which is never changed. `--underlying` takes a chain's name (`NIFTY`, `M&M`) or its underlying's symbol; `--from` and `--to` go together and choose the answers whose windows reach those days; the stages are 1 to 4 (stage 3 has no chains).
  - It runs with the day's token under `download`'s limiter, workers and `--per-minute`. A window already asked again is asked nothing, so a second run asks nothing; one FYERS fails on is logged in `_state/errors.jsonl`, not kept, and asked once more, without the pauses, on the next run. `--dry-run` needs no token and counts the requests, split into null answers and contracts live at the run date. Finding them reads every kept answer of the chosen chains, which on `beonedge` takes most of a day, longer than a day's token lasts, so `--dry-run --list FILE` also saves each request with the time it was saved, and `greeks-again --list FILE` asks exactly those, walking nothing again: a request answered since is kept from the earlier run, and `--list` beside `--stage`, `--underlying`, `--from` or `--to`, or a file a dry run did not write, is refused (E17 task 4). A list saved before a contract expired leaves it to a later scan. A window whose Greeks FYERS refused (kept as `refused`, its plain answer written) is not asked again.
  - The client sends a symbol with `&` (`NSE:M&M…`) percent-encoded, as every request's parameters are.
- **The cut:** an intraday step is asked up to the second before the finer step's first candle, a day step up to the end of the day before it, and a month step up to the end of the month before it. So no step is ever asked for covered time.
- **Gaps** are checked at 1 minute (session minutes on the exchange's trading days, as NIFTY's or SENSEX's own candles give them) and at 1 day. The 3- to 240-minute steps are marked unchecked, because FYERS documents neither where their candles start nor whether a session's last one is partial.

**The files, as built:**
- `_raw/<STEP>/<endpoint>/<symbol>/<from>-<to>.json.zst`: each answer as received, zstd from Python 3.14's `compression.zstd`. The window is in epoch seconds and the endpoint is `history`, `history-oi` (live contracts), `expired` (futures, and options kept before Greeks were asked) `expired-greeks` (options with IV and the Greeks) or `expired-greeks-again` (options asked again for the Greeks by `greeks-again`, SRC-16). A contract's answers sit under `<underlying>/<expiry>/` before its symbol, so no folder holds more than one expiry's strikes.
- `_raw/lists/expiries/…` and `_raw/lists/contracts/…`: the expiry and contract lists. `_raw/lists/contracts-again/…`: the second answers `lists-again` asked for.
- `_coverage/<kind>/<symbol>.json` (a contract's under `<underlying>/<expiry>/`): each step's first and last candle, its windows and why its walk stopped, with the gap counts. A walk stops at `empty` (an empty window), `started` (a contract that started inside a window), `floor` (the 1980 floor), `start` (FYERS' first accepted day, after a -50 at the oldest edge) or `refused` (FYERS refused a window and no first day was found; it is asked again on each run). A refusal behind any other stop is not asked again, so `status` and the progress page count it apart or not at all.
- `_state/`: `checkpoints.jsonl`, `gaps.jsonl`, `errors.jsonl`, `limits.json` and `runs/<start>.jsonl`.
  - **What a process holds of the checkpoint log:** each answer's place in the file, by its key's hash, and not the answers' lines (`checkpoints.py`). Keys that share a hash are told apart by their lines and kept by name. A line is read from the file when it is asked for, the last one of a key wins, and lines another process adds after the reading are not seen until the next start. Over 3,058,720 synthetic lines (687 MB) on the laptop, a top-up of stage 7 peaked at 106 MB where it took 3,838, and stage 3's frames at 172 where they took 3,409; their start took 27 and 30 s where it took 18 and 15. It needs Python's own `sqlite3` module, for a table in memory; nothing is written beside the log.
- `candles.changed.json`: the mark that the candle files changed (SID-6). A `frames` run that writes a day file rewrites it, whole, with `by` (`frames`), `written_at` (UTC), `step`, `stages`, `from`, `to` and `files`; one that writes none leaves it. `ssp-app` queues `market_scan` (`registry_check` before E9) when its modified time changes, at most once a date, and also looks at the root itself once a date after the session for day files newer than the last market scan, so a daily save of minutes that writes no mark is still scanned (SID-6).
- `<TF>/…/<date>.bin.zst`: the candle files (D69 task 2, BAR-5), written by `frames` from `_raw`. Before 2026-12-07 (`aa24541`) stage 2's frames stopped at `BSE:SMEIPO-INDEX` (`ValueError: unsafe key '1MIN/INDEX/BSE/SME IPO'`) in every year from 2017 to 2026. The BSE indices sorted before it were written; those after it (`SMLCAP` to `UTILS`), every NSE index and all of stage 2's F&O were not, until stage 2's frames run again.

**The candle files (BAR-5, D69 task 2).** tickvault's framing exactly: a header, then `[u32 length][payload]` frames, in a zstd stream at level 17 with zstd's content checksum on, so any zstd reader detects a corrupt file. tickvault's primitives throughout: little-endian integers, a `String` is a `u64` length and UTF-8, a `Vec<T>` is a `u64` count and the elements, prices are `i64` paise.
- **Header** (tag 0): `schema_version` 2 (1 before D69 task 9); `"candles"`; the timeframe (`1MIN`, …); the period (the day, `2026-11-24`); the segment (`INDEX`, `EQUITY`, or `FUTURES` for an underlying's futures: NIFTY's and SENSEX's since BAR-6, every F&O underlying's since BAR-7; `FNO` in the all-strike files written before them); the exchange; the group's name as the master gives it (`NIFTY`, `SME IPO`, `M&M`, empty for `EQUITY`), for F&O the root an option's symbol starts with, so it differs from the folder only where the name holds an unsafe character; the source (`fyers`); then each instrument: its FYERS symbol, kind (`index`, `equity`, `future`, `option`), expiry, strike in paise and side (`CE`, `PE`, or empty when not an option).
- **Frame** (tag 1), one per candle period in which any instrument traded: `timestamp_unix_ms` (the candle's start), `sequence`, then twelve vectors in header order: `flags` (`u8`: 1 the candle exists, 2 its volume is known, 4 its open interest is known, 8 its IV, 16 delta, 32 gamma, 64 theta, 128 vega), `open`, `high`, `low`, `close` (`i64` paise), `volume` and `oi` (`u64`), then `iv` (percent, as FYERS gives it), `delta`, `gamma`, `theta` and `vega` (`f64`). A value whose flag is off is written as 0 and means nothing. That is schema 2 (D69 task 9); a schema 1 file has the first seven vectors only and still reads. Where a contract has both a Greeks answer and a plain one for the same window, the frames take the Greeks answer, window by window; a refused window's plain answer is written. An `expired-greeks-again` answer that holds any Greek value takes the place of every other answer of its window (SRC-16); one that holds none is not read, so the older answer stays in use. A kept answer the frames cannot read (a short row, a missing column) is refused with a message naming its key, and the rest are written.
- **Written in the standard library.** The VPS's Python has neither numpy nor zstandard and tickvault's code is not on it, so `tools/fyers/candles.py` writes tickvault's bytes itself. The tests read the files back with tickvault's own `scan_frames` and `layout.Cursor`, imported read-only.
- **A price** is kept only as an exact number of paise: a candle with a missing or fractional-paise price is left out of its frame, not repaired.

**The chain files (BAR-6: `ca102b7`, `60458d0`, `f66f71a`, `ff6c579`, `3e3ad23`, `8f4769e`; widened by BAR-7: `41f59cc`).** For every F&O underlying, `frames` writes each day's options as tickvault's index chain file, one frame a minute, in a schema of its own, `candle-chain` version 1, with BAR-5's framing, primitives and zstd checksum (`tools/fyers/chainfile.py`, `chain.py`). BAR-6 wrote NIFTY's and SENSEX's (stage 1); BAR-7 (the operator's answer to Q-91, 2026-12-07) writes every other index's whose F&O the masters list (stage 2: BANKNIFTY, FINNIFTY, MIDCPNIFTY, BANKEX, FOCIT, NIFTYFPI150 and NIFTYNXT50 on the masters of 2026-12-03) and every stock's (stage 4) the same way.
- **Header** (tag 0): `schema_version` 1; `"candle-chain"`; the timeframe; the trading date; the exchange; the underlying (the root an option's symbol starts with: `NIFTY`, `BANKNIFTY`, `RELIANCE`, `M&M`); the expiry; the source (`fyers`); the spot's symbol (the index's, or a stock's cash symbol such as `NSE:RELIANCE-EQ`); India VIX's symbol (`NSE:INDIAVIX-INDEX` in every chain); the day's ATM strike (`i64` paise). There is no risk-free rate: FYERS gives IV and the Greeks.
- **India VIX in every chain** (BAR-7, the builder's choice): a BSE index's chain and a stock's carry India VIX's candle too, as SENSEX's did from BAR-6. India VIX is market-wide, so the field means one thing in every file; it adds one candle a minute beside up to 202 option sides.
- **A stock's spot** is its own cash candle, read from the same kept answers as its `EQUITY` file (stage 3's download), whichever stages `frames` is asked for. Stage 3 downloads NSE cash only, so stage 4's 14 BSE stock F&O underlyings (`BSE:RELIANCE-A` and the rest) have no spot and get no chain: Q-93, whose meanwhile this is.
- **Frame** (tag 1), in tickvault's order: `timestamp_unix_ms` (the candle's start, `u64`), `sequence` (`u64`), the spot's candle and VIX's candle (each `u8` flags, `i64` open, high, low and close, `u64` volume), `calls` (12 vectors), `strikes` (`Vec<i64>` paise, strictly ascending, at most 101), `puts` (12 vectors). A side's 12 vectors are BAR-5's per instrument: flags, open, high, low, close, volume, OI, IV, delta, gamma, theta and vega; position *i* of every vector is `strikes[i]`. A frame is written for every minute in which the spot, VIX or any strike of the window has a candle. A spot or VIX candle carries only flags 1 and 2.
- **Telling the schemas apart:** every candle file starts with `u32` tag 0, `u32` version, then a String naming its schema: `candles` (BAR-5, versions 1 and 2) or `candle-chain` (BAR-6, version 1). Each version counts within its own name, as tickvault's index and stock versions do, and each reader refuses the other's file.
- **Unknown stays unknown:** a value whose flag is off is 0, and the writer refuses a frame that carries anything else, so an unknown value is never written as a price. The four prices share the candle's flag (1), since a candle is kept only with all four prices as exact paise.
- **The expiry:** the nearest on or after the day (the day's own on an expiry day), from the kept expiry lists and the expiries of the kept option answers. When that expiry has no kept option answers, no chain is written for the day, rather than one at a farther expiry.
- **The strikes,** fixed for the day. ATM is the listed strike nearest the open of the day's first spot candle, a tie going to the higher strike, as tickvault's `get_spot_atm` rounds half up; then up to 50 listed strikes either side, clipped at the ends as tickvault's `option_chain_filter` clips them. FYERS keeps no listing dates, so a strike is on a day's axis only if its call or put has a candle at or before the day's first spot candle: on an earlier day of the range, in a kept window ending before the range, or in that first minute itself (`ff6c579`). A strike that first trades during a day joins the axis the next day, so no frame names a strike from later in its day (rule 6); its candles of that first day stay in `_raw`. A strike on the axis without a candle in a minute is 0 with its flags off.
- **No chain** is written for a day without a spot candle (no ATM), without a known expiry on or after it, when the nearest expiry has no kept option answers, or without a strike of that expiry traded by the first spot candle. `frames` says so once per underlying and reason for the range, with the number of days and the first and last of them (`8f4769e`).
- **Futures** go to `FUTURES/<exchange>/<name>/<year>/<day>.bin`, BAR-5's candle schema 2 with the segment `FUTURES`, ordered by expiry, on every day any future traded, a day without a chain included. Once a future has expired and is asked whole, that answer alone gives the days it covers before its live answers' own candles begin, so a minute only the live answers hold there, another contract's, is left out (E32 T9). From then on a day on which the expired answer holds a candle is that answer's alone, and any other day is the live ones'. The two are never mixed within a day: FYERS rescales live history after a split or a bonus (`TECHM`), and can give a wrong rank. The spot's `INDEX` and `EQUITY` day files are unchanged; the chain carries the spot's candle as well.
- **`frames` writes no `FNO` file** for any underlying since BAR-7. `_raw` keeps every strike and expiry: NIFTY's and SENSEX's later expiries are written from it (SRC-26, below), and every underlying's whole day by `fno` (SRC-27, below).
- The tests read the chain files back with tickvault's `scan_frames` and `layout.Cursor`, as they do the candle files.

**The expiry files (SRC-26, E26 T6).** For NIFTY and SENSEX, and no other underlying, `expiries` writes each day's expiries beyond the nearest one from the same kept answers, asking FYERS nothing.
- **Where:** `1MIN/EXPIRY/<exchange>/<name>/<year>/<day>/<expiry>.bin.zst`. A reader opens one day and wants one or several of its expiries, so a day is a folder whose names are its expiries, and nothing else is read to list them. The nearest expiry is not repeated there.
- **The same bytes as a chain file:** `candle-chain` version 1, whose header names the expiry, with the spot's and India VIX's candles, that expiry's own ATM and up to 50 of its listed strikes either side, under the chain files' rules above (one function builds both, `chain.chain_at`). A strike is on the axis only if it had a candle by the day's first spot candle.
- **What FYERS gives far from an expiry** (read on 2026-12-24 in six NIFTY contracts and in 273 trial files of 2018, 2023, 2024 and 2026):
  - **IV and the Greeks begin late:** about three months before a monthly expiry and nine days before a weekly one. Before that they are unknown, as they are on every contract fetched while it was still alive.
  - **Many candles hold no trade but the last price again:** FYERS answers minutes without a trade with a volume of 0. In six trial files 77,470 of the 77,492 such candles carry the close of the candle before, flat. They are from a third to nearly all of a later expiry's candles, more the farther the expiry. They are kept as received, with their volume known to be 0, under the same rule as `CHAIN`; a reader that needs a traded price must look at the volume, since the flag says only that FYERS gave a candle.
- **Which days an expiry has:** from the first day one of its strikes had a candle to the last day an earlier expiry was still open. The expiry in the header is the date FYERS keeps now: a contract listed years ahead whose expiry day was moved later carries the moved date on every day.
- **Not written, and said once for each reason** with the expiries, the number of days and the first and last of them: a day without a spot candle (no ATM); a day no strike of the axis has a candle, which far expiries have often (the file would hold the spot alone); a day no strike had a candle by the first spot candle; an expiry FYERS lists with no kept option answer, or whose kept answers hold no candle.
- **Nothing that reads the nearest chain sees them.** The calendar, the catalogue, the feed and the market scan open their segment folders by name (`candles::names::Segment`), and `EXPIRY` is not one. `expiries` leaves `candles.changed.json` alone, so no market scan is queued. `ssp-app check candles`, which walks every folder under `1MIN`, counts them as `misnamed` and still passes.
- **The records:** `_state/expiries/<exchange>/<name>/<expiry>.json` keeps, for each expiry, a digest of the answers it was written from, the range, the days written and the days not written. A run skips an expiry whose digest is the same, whose range covers the asked one and whose files are all there, so a restart goes on after the last finished expiry and a later run writes again only the expiries with new answers.

**The wide files (SRC-27, E32 T1 and T2).** StrategySpace opens market data only as `.bin` and `.bin.zst`, so a candle that is only in `_raw` does not exist for it. `fno` writes one `1MIN/FNO/<exchange>/<name>/<year>/<day>.bin.zst` for each underlying and day from the kept answers, asking FYERS nothing.
- **What is in one:** every strike, every expiry and the futures of the underlying that had a candle that day, in the `candles` schema version 2 with the segment `FNO`, IV and the Greeks included, one instrument a contract in the order of their symbols. It has no spot in it and needs none.
- **Which underlyings:** every one with a kept contract answer that holds a candle: the listed ones, the stocks that left F&O, BSE's stocks and MCX's commodities. The name is the root an option's symbol starts with: the masters' for a listed underlying, else the symbol without its exchange and series (`NSE:ACC-EQ` is `ACC`, `MCX:CRUDEOIL` is `CRUDEOIL`). Two underlyings that would share a folder stop the run before anything is written.
- **MCX** is the exchange `MCX`, and a day is the calendar day in India, 09:00 to 23:30 or 23:55. A commodity's futures are also written alone, as `1MIN/FUTURES/MCX/<name>/<year>/<day>.bin.zst`, ordered by expiry like the other exchanges'. FYERS gives no IV or Greeks for MCX, so their flags are off.
- **Which answer is used** where several hold the same candle: the chain files' choice (`kept.preferred`), then, for a future, each day from its expired answer alone when that holds a candle of the day, then the answer kept first. The choice is made window by window, so where FYERS' later answer with the Greeks holds fewer candles than the plain one kept before it, the difference is in no day file, `CHAIN` included. That is 71,601 candles in 63 of 98,033 windows, all of NIFTY's options of June and December 2024; 11 of them traded, the rest repeat the last price with a volume of 0.
- **Which candles of a live future are its own** (measured on 2026-12-25 on all 32 commodities and 11 NSE and BSE underlyings). FYERS' history of a live future is a series by rank, not by contract: `NIFTY26DECFUT`, the nearest future in December, holds `NIFTY26NOVFUT`'s candles from 28 October to 23 November, `NIFTY26OCTFUT`'s from 30 September to 27 October, and so on back. So a live future's candles are its own only after the last futures expiry before the answer was asked. On 1,996 days of live futures after that expiry not one held another contract's candles. Of the 8,197 days before it since August, 5,392 did; the others are mostly days when a contract still live held the rank, whose own candles of then are not kept. `fno` leaves out the days up to that expiry; when an answer was asked is taken from the newest window of its walk or top-up. A top-up of more than 100 days, asked in more than one window, would need this looked at again.
  - **So never top up with a `--to` before an expiry that has passed since:** the answer would end before that expiry and be read as the contract's own. A window that ends on an expiry day, or crosses one, is left out up to that day for the contracts still live, so their last days before an expiry must be topped up before it.
  - **The contract that held the rank** was checked on all 241 NSE and BSE underlyings from 29 July to 2 December 2026: 92.8% of the nearest future's minutes, 89.6% of the second's and 98.9% of the third's equal it in all six values. So a contract's early candles are kept under the name of a later one; nothing is written from there ([the report](../reports/2026-12-25/futures-own-candles.md)).
  - **FYERS has given a wrong rank once:** `MIDCPNIFTY26DECFUT` of 3 December holds the January contract's candles to 2 December. Its expired answer will replace them.
  - **49 NSE stocks had no October 2026 future and almost no option of 27 October** (HDFCBANK, TCS, BAJFINANCE, BHARTIARTL and others): FYERS had answered their contract lists of that expiry with 138 contracts in all, where the neighbouring months' would make about 7,800. `lists-again` asked them once more on 2026-12-25 ("Contract lists FYERS answered short" above; [the names](../reports/2026-12-25/futures-own-candles.md)): all 49 came whole, and their chains, futures and wide files hold October since.
- **`FUTURES` of NSE and BSE follows the same rule** (E32 T10, SRC-29; both writers call `rolls.own_since`). Until then SRC-14 had it: from the contract's listing, three monthly expiries before its own, so that the days between the listing and the last expiry held another contract's candles.
  - A live future has no candle in `FUTURES` before that day. December's and January's contracts of 2026 begin there on 25 November (BSE 27 November) until each is asked whole after its expiry.
  - A live contract that is not its month's last futures expiry is still not written.
  - A day left with no future loses its file, as `frames` removes any futures day it no longer writes.
- **A contract FYERS lists under two expiries** (an expiry day that was moved: `NIFTY23JUN...` under 28 and 29 June 2023, 8,657 contracts with candles in all) is one instrument. Its expiry is the first of the two on or after the last candle of the contracts listed under both.
- **A symbol that names no strike** (25 with candles, such as `ADANIGREEN25JAN720PE_OLD`, a contract of before a corporate action) is written under its symbol with the strike 0 and no side, as the `FNO` files always did.
- **Compressed at zstd level 9,** not 17: on three real days level 17 took 15 to 18 times as long and saved 6 to 9% of the bytes, and it would have been about two thirds of the whole run.
- **A file that is already there** is not written again when it would be the same. Any other is replaced only by one that holds every value it held, the copied candles of live futures apart; if a value would be lost, the older file stays and the day is named with the first such value. The candles of a live future also give way to those of its expired answer, on the days that answer covers. Older day files `fno` writes nothing for are named and left as they are.
- **How it works:** one underlying and one year at a time, its answers read from the newest window back, each once, or twice when its window crosses a year, and a day written when no answer still to be read reaches it. A year too large for memory (NIFTY's) puts its earliest days under `_state/spill/` meanwhile.
- **The records:** `_state/fno/<exchange>/<name>/<year>.json` holds the parts of the year written so far, each with its range, a digest of its answers, how far the log had been read, its days, the days whose older file stayed, and the answers it could not read. A part is up to date while its answers and files are as it says, and a run writes only the days no such part has, so a restart goes on where it stopped and a later day costs that day alone. A new answer inside a part's range makes that whole part old.

**Writing and checking them.**
- `python3 -m tools.fyers frames --from <day> --to <day> [--stage N] [--step 1MIN]` writes the day files of the chosen stages (minute steps only): stages 1 and 2 as `INDEX`, `CHAIN` and `FUTURES` files, stage 3 as `EQUITY` files, and stage 4 as `CHAIN` and `FUTURES` files. It reads each kept answer once, spills its candles by day under `_state/spill/`, writes each day, and removes the spill. On `beonedge`, in `/srv/dev_stack/HISTORICAL_DATA`, `python3 -m tools.fyers frames --from <day> --to <day> --stage 2 --stage 4` rewrites stage 2's and stage 4's F&O as chains (BAR-7); it writes stage 2's `INDEX` files again with the same bytes and leaves the `FNO` files already there.
- **What the run date's lists do not name** (E32 T4, `later.py`). `frames` takes its folders from the symbol lists of the run date, and adds:
  - **The stocks that left F&O:** `frames --stage 8` writes the `CHAIN` and `FUTURES` files of the stocks in `_state/left-fno.txt`, by stage 4's rules and code; stages 1 to 4, the default, leave them out.
    - The folder and the header's name are the symbol without its series: `NSE:RAYMOND-BE` is `RAYMOND`, `NSE:M&MFIN-EQ` is `M_MFIN`.
    - **The spot is the cash candle of the series the stock traded in that day:** its F&O symbol's own when that has a candle that day, else another series of the same name. RAYMOND's contracts are kept under `NSE:RAYMOND-BE` and its cash of 2018 under `NSE:RAYMOND-EQ`, so its chain headers name `NSE:RAYMOND-EQ`.
    - Only the days from its first kept contract answer to its last expiry are read.
    - **The records:** `_state/left/<exchange>/<folder>.json` keeps, for each stock, a digest of the answers its files were written from, the expiries known, the range and the number of files. A run skips a stock whose answers and expiries are the same, whose range covers the asked one and whose files are all there, so a stopped run goes on with the next stock and the days topped up later change nothing. Removing a record writes its stock again. With `--into` the records go with the files.
    - **A folder is never shared with a stock in F&O.** When a stock of stage 4 holds the folder under another symbol, the left stock's files are not written and `frames` says so. A stock that left and came back is the same symbol in both stages, with all its contracts, old and new, under it in `_raw`, so either stage writes the same bytes.
    - Run it when stage 8's options are complete. A chain written while an expiry is still downloading holds the strikes kept so far, and is written whole by the next run.
  - **The listings since the run date:** the cash symbols, indices and F&O underlyings that `topup` downloaded and the run date's lists lack.
    - A cash symbol or an index counts once it has a kept `history` answer, so one that came and went between two top-ups is written too. An index takes its name from the newest lists.
    - `EQUITY` is one file a day for every stock, so its days from 2026-12-03 are written again with the new symbols beside the ones they held; no earlier day changes, because `topup` asks a new symbol only from the run date on.
    - On 2026-12-25 these were 170 cash symbols, no index and no F&O underlying. 53 of the 170 have a name the run date's lists lack; the others are stocks that changed series (`NSE:A2ZINFRA-EQ` to `-BE`). A stock that changed between two top-ups has the same candles under both symbols on the days both were asked for, and both are kept.
    - A new index or underlying whose folder is taken is not written, and named.
- **The coarser steps** (E32 T5). `python3 -m tools.fyers frames --step 3MIN --from <day> --to <day>` writes a coarser step's `EQUITY` days, and `python3 -m tools.fyers months` the `1MONTH` year files (`months.py`). Both take `--into`.
  - **What stage 5's answers hold,** read whole on 2026-12-25. Of the 5,949 answers from `3MIN` to `240MIN` that hold a candle, 5,825 hold one candle only.
    - **5,824 candles repeat a finer step.** A coarser walk is asked up to the second before the finer step's first candle, so the coarser candle that holds that first candle comes back with it. 5,799 of them hold a series' first minute, and 5,789 of those equal the minutes they span, prices and volume. The other 10 are of three stocks whose history FYERS rescaled between the two downloads (`NSE:CKKRETAIL-ST`, `NSE:USHAFIN-ST`, `NSE:WOMANCART-SM`).
    - **272,510 candles are held nowhere else,** all cash of 15 NSE stocks for years FYERS has no minutes of: `3MIN` 244,707 (`NSE:BCG-EQ` 193,053 of them, from 2017-12-12 to 2024-12-30), `5MIN` 12,645 and `10MIN` 15,158. From `15MIN` on there is none.
    - The indices', futures' and options' candles are all repeats.
  - **The rule:** a coarser candle is written only when its whole period ends before its answer does. The answer ends where the finer step begins, so no time is held twice.
  - **Only cash is written.** `frames` refuses any stage but 3 at a coarser step. A run takes a coarser `CHAIN`, and `backtest::candle::candle_days` lists the days of every step's `INDEX`, so either would change a run's days (`ohlc_bars.rs`, `calendar.rs`). Nothing opens a coarser `EQUITY`: the market scan lists its names, and no day list, picker or run changes.
  - **Futures by the day and the month are not written.** The 31 `1DAY` and 3 `1MONTH` candles kept are of four BSE contracts, months before each was listed, so they are other contracts' (SRC-14).
  - **A month file** is `1DAY`'s year file with the timeframe `1MONTH` and the source `fyers 1M`: one frame a month, stamped at 00:00 IST of its first day. An impossible bar is left out and named, as in `days`. The 192 months kept are 187 of `NSE:GVKPIL-BE`, from 2006-02 to 2021-08, and one each of `NSE:KALYANI-BE`, `NSE:KSOLVES-EQ`, `BSE:DOL30-INDEX`, `BSE:DOL100-INDEX` and `BSE:DOL200-INDEX`. StrategySpace does not read `1MONTH`.
- `frames --underlying NAME` (more than once) writes those chains alone, and `--into <folder>` puts the files under another folder, leaving FYERS_OUT and its `candles.changed.json` untouched.
- `python3 -m tools.fyers expiries --from <day> --to <day> [--underlying NIFTY] [--into <folder>]` writes the expiry files of NIFTY and SENSEX (any other name is refused), one summary line for each. It works through one expiry at a time and reads each of its answers once, only those with candles on a day it writes, so a long range costs less than the same range month by month. An expiry's candles past 256 MiB wait under `_state/spill/`. `--into` puts the files and their records under another folder and leaves FYERS_OUT untouched. Measured on `beonedge` on 2026-12-24 (`/usr/bin/time -v`, one process under `nice` and `ulimit -v 2000000`): NIFTY's 2024, 249 days, took 28 minutes and 793 MB at its peak for 2,470 files of 305 MB; starting costs about 35 s of it, and a restart with nothing to write takes 39 s for both indices.
- `python3 -m tools.fyers fno --from <day> --to <day> [--exchange NSE|BSE|MCX]... [--underlying NAME]... [--part 1/4] [--into <folder>]` writes the wide files, one summary line for each underlying and year. Without `--exchange` it writes NSE and BSE; MCX must be asked for. `--underlying` takes the name (`M&MFIN`, `RAYMOND`), more than once when wanted. `--part K/N` takes the Kth of N shares: N processes with the same `--from` and `--to` share the work and touch no common file. `--into` puts the files, their records and the spill under another folder and compares with, and leaves alone, what is in FYERS_OUT. It leaves `candles.changed.json` alone.
  - **Measured** on `beonedge` on 2026-12-25 ([the report](../reports/2026-12-25/fno-files.md)): 67,000 to 164,000 candles a second in one process and 866 MB at most (NIFTY's 2026, 88.9 million candles in 13 minutes, 568 MB). The whole run of that night, four shares side by side, read 6,447 million candles and wrote 440,232 files of 31 GB in 4 hours 20 minutes, 14 hours of one core ([its report](../reports/2026-12-25/whole-conversion.md)). Starting takes about a minute, so a restart with nothing to write takes no longer.
  - **Run the days before and after the run date apart** while top-ups are still to come: `--to 2026-12-02`, then `--from 2026-12-03`. A top-up's answers begin at 3 December, so a later one makes only the second part old, not the whole of 2026.
- **Moving a run made with `--into` into place** takes four renames on the same disk. A whole run's folder holds every day file, the ones that stayed as they were included, so the old folder is set aside, not merged:
  ```
  O=/srv/data/DATA_DOWNLOADER/OHLC; S=<the folder given to --into>; B=<a folder outside OHLC on the same disk>
  mv -T "$O/1MIN/FNO" "$B"
  mv -T "$S/1MIN/FNO" "$O/1MIN/FNO"
  mv -T "$S/1MIN/FUTURES/MCX" "$O/1MIN/FUTURES/MCX"
  mv -T "$S/_state/fno" "$O/_state/fno"
  ```
  The records hold no path of the folder, so the next `fno` without `--into` finds everything up to date. To undo it, rename back.
- `python3 -m tools.fyers unconverted [--into <folder>]... [--list <file>]` names every raw answer that holds a candle and is in no day file, grouped by kind, with the command that writes it, and exits 6 when there is one and 0 when there is none (E32 T3). `--into` counts a folder not yet moved into place; `--list` saves every answer, where the output shows three of a kind.
  - A 1-minute contract is looked for in `fno`'s records: its window, from the first day FYERS serves expired contracts of its exchange (NSE 2018-10-10, MCX 2018-10-11, BSE 2023-08-07), must lie inside the ranges written after it was kept. An answer `fno` could not read is named by itself, and so is a day that keeps an older file.
  - Everything else is looked for by the names of the day files, which it lists but does not open: a spot in `INDEX`, cash in `EQUITY`, an NSE or BSE future in `FUTURES`, an option in `CHAIN` while its expiry is the nearest and its spot has a file, and the coarser steps in their own folders. One day file inside an answer's window is enough. A stock listed after the run date is looked for in the header of the `EQUITY` file.
  - An option that is missing from `CHAIN` is opened, to leave out an expiry no strike of which had traded by an open, since no chain can be written for it. A live future's window that ends before its own candles begin is left out too.
  - A coarser answer of one candle is opened: 5,824 of the 5,825 such answers hold only the bar that runs into the finer step's first minutes, which belongs in no file. Those, and a live future's coarser candles, which are other contracts', are counted as left out by rule.
- `python3 -m tools.fyers check --day <day> --underlying NIFTY [--archive /srv/data/DATA_DOWNLOADER/ARCHIVE]` compares that day's FYERS minutes with tickvault's per-second archive, which it only reads. Each minute's archive close is its last known value (a price of 0 is unknown). It reports, for the spot and every strike and side of the archive's expiry: minutes compared, equal, within a tick (5 paise), apart, the worst gap, and the minutes found on one side only. A schema 1 day is not compared (row 28), and a frame that does not decode is refused and counted. The archive's options are compared with the day's `CHAIN` file when there is one, at the chain's expiry only, so no option is compared when the chain's expiry is not the archive's; with no `CHAIN` file, with its `FNO` file at the archive's expiry, as before BAR-6 (the days `frames` has not rewritten as chains since BAR-6 and BAR-7; `3e3ad23`). The report names the file kind in `options_from` (`CHAIN`, `FNO` or empty) and FYERS' expiry in `fyers_expiry`. The report is kept in `_state/checks/<day>-<underlying>.json`.
- **Who runs the check:** the archive's files belong to tickvault's uid 10001 with mode 0600 ([tickvault-archive](tickvault-archive.md)), so the check needs a user who can read them. That is the operator's to arrange; the agent may not read the archive.

**Watching it (D69 task 7).** The operator: "make simple web page with calendar like structure showing each complete day … once i type "stop" to the terminal that should stop."
- **On the laptop:** `bash tools/fyers/progress.sh`. It runs one `ssh -L 45897:127.0.0.1:45897 -o ExitOnForwardFailure=yes beonedge` that starts `python3 -B -m tools.fyers.progress --listen 45897 --out /srv/data/DATA_DOWNLOADER/OHLC` in `/srv/dev_stack/HISTORICAL_DATA`, and opens `http://localhost:45897`. Typing `stop` (or Ctrl-C) closes the server's stdin; the server exits, then ssh, then the forward. Port 45897 was free on both machines on 2026-12-03.
- **The server** binds 127.0.0.1 only, writes no file, and reads `_state` (checkpoints, errors, gaps, `run.json`), `_coverage`, and the masters and expiry lists in `_raw`, each log from where it last stopped. It serves the page, `/progress.json` (a fresh reading on each request) and `/events`, a server-sent event stream: while a page is open, the server starts the next reading as soon as the last one ends (at most one a second) and sends each to every open page, so the page never asks. One reading took about 1 s on `beonedge` with 10,514 requests kept, and 5 to 9 s with 774,168 (2026-12-06), so the page then updates every 5 to 9 s, and one core stays busy while a page is open. With no page open it reads nothing. `progress.sh` runs the server under `nice -n 10`, so the download and the live stacks come first. The page also shows requests a minute (from `_state/requests.json`, between readings, over up to 10 minutes) and the storage (below). Stage 5 has its own calendar: each kept coarser window marks its days, and it may reach back to 2000, before the 2015 floor of the 1-minute stages.
- **The storage** (`cbec7cf`): while a page is open, the server counts `_raw` and the day-file folders in a process of its own, started through forkserver at niceness 19, so the walk shares no interpreter lock with the readings. The next count starts 10 minutes after one ends. A count gives the compressed size of the raw answers, their uncompressed size scaled from the zstd headers of 1 file in 100, and the size of the `.bin` day files, with the times the walk started and ended ("counted from 23:10 to 03:41"). A count that fails (an error in the walk, or its process ending or never starting) keeps the last figures, and the page says when it failed and why. Typing `stop` during a count ends its process with the server. Until 2026-12-07 the walk ran in a thread of the server and its figures carried the walk's start: the first count on `beonedge`, over about 1.1 million raw files, took over 4.5 hours beside 5 to 9 s readings.
- **The bar:** requests kept of planned, overall and per stage. Planned is kept plus what is still to ask: each spot back to 2017-07-03 until its walk ends, one request per listed contract not yet asked and one more window for a walk still going, and, for an expiry whose contract list is not fetched yet, the mean of that underlying's fetched lists (today's master only before any is fetched; `plan --dry-run` estimates the same way). A `~` marks a count that holds such a guess; stage 5 is "at least". Each stage names how many of its listed expiries have their contract lists fetched, and the requests FYERS refused that the next download asks again, by the rule `status` uses ("Failing is what the next download asks again" above; the fyersfollow track). A refusal the walk will not ask again is no part of the plan: the windows before a series' first day on FYERS, refused at an oldest edge whose walk ended `start`, are not planned at all, at 1 minute or in stage 5, and a refusal on an endpoint the series is no longer walked on is dropped. Until then each was counted as refused and asked again each run, and the days before a series' first day stayed purple. A Greeks window kept as `refused` is no such request: it counts once, by its plain answer (D69 close).
- **The calendar:** one month grid per month, Monday to Friday, for the stage chosen (the first one with work left) or all of them. A day is complete (green) when every request planned to cover it is kept, partial (amber) when some are, and not started (grey) when none are. It is marked "only FYERS fails" (purple, `0e3a776`) when every request still missing for it is one FYERS refused or errored on when last asked (from `_state/errors.jsonl`) and that the next download asks again, as for the 75 SENSEX weekly futures FYERS answers -99 for, whether or not anything on the day is kept. A weekday without NIFTY candles is struck out, and a dot marks a gap logged in a spot, future or stock (options without a trade miss minutes, so they are counted in the day's tooltip only). A live contract is walked last for each underlying, so until it is, only its newest window is planned. A contract the masters list as expiring on the run date is planned as the download walks it, on the expired endpoint through its expiry day, and counts where it is kept, under `expired-greeks` or `expired`; its old -300 `history-oi` refusals count for nothing (the fyersfollow track). Until then the page planned the SENSEX contracts of 2026-12-03 as live and counted each one's refusal as a request asked again each run. An expiry's contracts are counted once each: FYERS's lists can name a contract twice (NIFTY's 2022-12-29 list has 495 entries, 487 contracts) or under two expiries (28 and 29 June 2023), and the download asks each contract once per expiry it is listed under, so the page counts the distinct contracts of the saved list and a contract under every expiry it was asked for.

## The research

What follows records what the Fyers API v3 documentation and its community forum said on 2026-12-03, read by a research agent at the operator's request ("check fyers api docs and endpoints and what does it says about historical data"). The aim was to find data before 2026-09-01, where this project's own archive begins.

Nothing here was tested on an account. Each fact is tagged:
- **[D]** the official docs;
- **[F]** the community forum;
- **[?]** not found.

Buying a plan, the API credentials and any download are the operator's. No order is ever placed (RULES.md rule 1).

### The verdict

Fyers can give at least one year, and up to about eight, of NIFTY index and option history, but only at 1-minute resolution and only on the paid **FYERS Prime** plan. The free plan can't do it in practice.

- **What Prime gives:**
  - 1-minute candles for index spot and futures, 5+ years back;
  - 1-minute candles for **expired** NIFTY and BANKNIFTY options, with open interest and Greeks, from 2018-10-10;
  - SENSEX options from 2023-08-07.
- **Finer than 1 minute:** nothing is confirmed for past years.
- **Gaps:** users report gaps against NSE's bhavcopy, so a download must be audited before it is trusted.

### Plans and cost [D]

- **Standard (free):**
  - daily candles 5 years back, intraday 1 year, no seconds;
  - expired F&O: daily 2 years, intraday **10 requests a day**.
- **Prime:** ₹499 a month or ₹4,990 a year, plus 18% GST.
  - daily candles 25+ years, intraday 5+ years, seconds candles for the last 30 days;
  - expired F&O intraday at the full rate limits.
- Sources: https://fyers.in/prime and https://fyers.in/api-docs/v3/getting-started/plans-and-limits/

### The history endpoint (active contracts only) [D]

- `https://api-t1.fyers.in/data/history`, or `fyers.history()` in the `fyers-apiv3` Python SDK.
- **Parameters:**
  - `symbol` and `resolution`;
  - `date_format`: 0 for epoch, 1 for yyyy-mm-dd;
  - `range_from` and `range_to`;
  - `cont_flag=1`: continuous futures and options;
  - `oi_flag=1`: open interest with each candle.
- **Resolutions:** 5S, 10S, 15S, 30S, 45S; 1, 2, 3, 5, 10, 15, 20, 30, 60, 120, 240 minutes (the limits text also names 45 and 180); 1D, 1W, 1M. A resolution is the length of one candle: 240 is a four-hour candle, not a limit of 240 minutes a day.
- **Span per request:** 100 days for minute candles, 366 days for daily and longer, 30 trading days for seconds.
- **History:** minute data from 2017-07-03. The docs don't split this by equity, index, futures or options.
- **Contracts:** active only. Fyers staff said so in Dec 2025 and Aug 2026 [F]: https://fyers.in/community/t/nifty-historical-option-chain-data/22327
- Docs: https://fyers.in/api-docs/v3/api/market-data/historical-data/ and the changelog https://fyers.in/api-docs/v3/changelog/

### Expired F&O contracts [D]

- **Endpoint:** a family of calls under `/data/history/fno/expired`, new on 2026-09-06. The docs give the root, not every sub-path.
- **The calls:**
  - `expiry_dates`: up to 366 days per request.
  - `history_underlying_symbols`: lists the exact contract symbols of an expiry, so symbols need not be built by hand.
  - `fno_historical_data`: resolutions 5S, 1 to 240 minutes, 1D, 1W, with `include_oi` and `include_greeks`.
- **Span per request:** 100 days for minutes, 30 days for 5S.
- **Data from:** NSE 2018-10-10, BSE 2023-08-07.
- **Empty values:** open interest and Greeks can be null, and the API does not copy the previous candle into a gap. That agrees with this project's rule 5.
- **Symbols** (https://fyers.in/api-docs/v3/api/appendix/symbology-format/):
  - weekly: `NSE:NIFTY{YY}{M}{dd}{strike}{CE|PE}`, e.g. `NSE:NIFTY20D1025000CE`;
  - monthly: `NSE:NIFTY25MAR23000CE`.
  - In a week where the monthly contract expires, the weekly form is invalid [F].
  - The public symbol master holds no expired contracts [F, staff].
- **Not found:** how far back 5S data goes for expired contracts [?].
- Docs:
  - https://fyers.in/api-docs/v3/api/market-data/expired-fo-data/get-expired-fo-data/
  - https://fyers.in/api-docs/v3/api/market-data/expired-fo-data/get-expired-contracts/
  - https://fyers.in/api-docs/v3/api/market-data/expired-fo-data/get-expiry-dates/

### Candle times

A resolution is a candle's length, so a 240-minute candle covers four hours of the session, not 240 minutes a day.

- **Timestamps [D]:** each candle's epoch is its **start**, in plain Unix seconds, to be converted to Asia/Kolkata.
  - FYERS support: https://support.fyers.in/portal/en/kb/articles/does-the-timestamp-in-each-candle-from-the-history-api-indicate-its-starting-time
  - https://fyers.in/api-docs/ai/skills/market-data/
- **Where 120, 180 and 240-minute candles start [?]:** neither the docs nor the forum say.
  - One user's 30-minute pull returned 09:15 and 09:45, which suggests candles anchored to the 09:15 open. Anchored that way, a 240-minute candle would be 09:15–13:15, followed by a partial 13:15–15:30 (the close in force until 2026-12-07). Not confirmed: https://fyers.in/community/t/api-historical-data-fetching-issue/22572
  - Whether the day's last candle is partial is not documented. The docs say only that asking for the current minute returns a partial candle.
- **1-minute coverage [?]:** whether NSE's pre-open (09:00–09:08) or the closing session is included is not documented. One user saw NIFTY history start at 09:00, and the thread was never resolved: https://fyers.in/community/questions-5gz5j8db/post/fyers-nifty50-index-data-shows-from-9-00-am-4EGJouc90JktLg1
- **Minutes with no trades [F]:** a 2023 report of missing minutes in a stock suggests they are left out, not carried forward. Staff denied it: https://fyers.in/community/t/candle-missing/19819
- **BSE and expired contracts:** no separate notes; the expired endpoint documents only Unix epoch seconds.
- **To settle it:** one 240-minute and one 1-minute call for a single day on a Prime account.

### Indices, VIX, seconds and ticks

- **Index symbols:** `NSE:NIFTY50-INDEX` and `BSE:SENSEX-INDEX` [D]; `NSE:NIFTYBANK-INDEX` [F].
- **India VIX:** `NSE:INDIAVIX-INDEX` answers the quotes call [F, 2023]. Whether its history is served: [?].
- **Seconds candles:** the last 30 days only, on Prime [D]. Researched on 2026-12-18 (`5S` to `45S`, 30 trading days rolling; `.temp/data/fyers-5s/findings.md`), and a 5-second job was built (E21 T1, `8bc6ee75`) then withdrawn the same evening (E21 T2): the operator, "i don't need fyers 5 sec data cause i have 1 sec data available from tickvaults daily saves and from 1sep 2026". Nothing was downloaded.
- **Ticks:** live only, on the tick-by-tick socket (1 symbol on Standard, 15 on Prime). There is no tick-history endpoint [D].

### Rate limits [D]

- Data APIs on Standard: 5 a second, 50 a minute, 5,000 a day.
- On Prime: 10 a second, 500 a minute, 500,000 a day.
- Going over returns -429. Going over the per-minute limit three times in a day blocks the user for the rest of the day.

### Data quality [F]

- **One Prime user's comparison with NSE bhavcopy (2026-11-25)** found three kinds of gap:
  - contracts whose expiry date was moved return nothing before the move (e.g. `NIFTY23JUN18800CE`);
  - whole days are missing, futures included (`NIFTY23SEPFUT` on 2023-09-12, 13 and 28);
  - liquid contracts have single-day holes (`NIFTY24MAR22000CE` on 2024-03-20).
- **The replies:** an answer without a staff badge said the data was now available (2026-11-26). Another user reported remaining gaps and wrong values for NIFTY, BANKNIFTY and stock F&O on 2026-12-01; that post is unanswered.
- Sources:
  - https://fyers.in/community/t/expired-f-o-data-api-nifty-history-missing-before-expiry-date-changes-whole-days-missing-prime/25531
  - https://fyers.in/community/t/missing-option-data/25535
- **Timestamps:** Unix epoch seconds [D].
- **Not documented:** whether prices are adjusted, and whether minutes with no trades are left out for illiquid strikes [?].

### What a download would take

- **One year of NIFTY weekly expiries:** about 52 expiries at ATM ±10 strikes, calls and puts, is 42 contracts each. With one 100-day request per contract, that is about 2,200 requests.
  - About 3,300 at ±15 strikes, enough to follow the ATM through the week.
  - Plus about 52 contract-list calls and a dozen for spot, futures and VIX.
- **2018 to 2026:** about 420 expiries, roughly 18,000 requests.
- **Time on Prime,** at a safe 400 a minute: about 6 minutes for one year, under an hour for everything. One month of Prime would be enough to download and keep it all.
- **On Standard,** at 10 intraday requests a day, one year would take about 220 days.

### What it would mean here

It is the only source found so far that could take the spike strategy back to 2018, through falling markets as well as the rising Sep–Nov 2026 the strategy was built on. That is what the evidence about its edge waits for.

The data is 1-minute candles, not per-second.
- **A run on it** is an `ohlc` run (C1, E1, [candles-plan](../next/candles-plan.md)), with fills at the next candle rather than the next second.
- **Rupee figures would differ** from the per-second runs. What it can test is whether the signal's edge over random entry times holds across years.

**Before relying on it, check on a Prime account:**
- how far back 5S data goes for expired contracts;
- whether India VIX history is served;
- a sample of downloads against bhavcopy for gaps.

## The operator's note on saving (2026-12-03)

The rule the plan's writer follows (part of SRC-10 since the plan was decided):

> "Saving format should be the same as how I have saved the bin files, our own archive. If no structure exists on api we will build it frame by frame and then save it. The saves should match exactly how our current archive is being saved, and anything else should be calculated like how we are doing now with our own archive."

So any download is to be written as frames in tickvault's exact layout ([tickvault-archive](tickvault-archive.md)), the chain built minute by minute where the API serves only single contracts. Everything else, such as ATM IV, the straddles and the per-minute table, is worked out as the engine does for the archive today, and a missing minute stays unknown (rule 5).

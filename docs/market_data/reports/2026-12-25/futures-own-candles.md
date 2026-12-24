# A future's own candles, tried on `beonedge`, 2026-12-25

**Written by the `ownfut` track, from runs between 03:12 and 04:30 IST.** E32 task 9 ([the plan](../../../plans/next/board/e32-raw-to-bin.md), [the reference](../../reference/fyers-historical-data.md)). `OHLC` was only read, no request went to FYERS, and every file went to a folder of its own.

**The fact behind it:** FYERS' history of a live future is a series by rank, not by contract ([found on the same day](fno-files.md#live-futures-hold-other-contracts-candles)). `NIFTY26DECFUT`, downloaded on 3 December, holds the October contract's candles in October and the November contract's in November. The `expired` route gives a contract by itself, once it has expired.

## An expired future is asked whole

- **Before:** `topup` asked an expired contract only from where its answers ended, so December's early days would have stayed another contract's.
- **Now** it asks an expired NSE or BSE future once for the 100 days up to its expiry, unless that very answer is kept. The next top-up asks nothing of it.
- **Why 100 days:** 17,691 futures of NSE and BSE expired from 2018-10-25 to 2026-11-26 and were asked on that route. 1,019 of them were also asked for days before their last 100, and not one had a candle there. So one request is a whole life, and the dry run can count it exactly.
- **Options need none of this.** A live option's candles are its own: those of NIFTY's 8 and 15 December and SENSEX's 10 December, 1,502 contracts, are each one window long and begin five weeks before the expiry at the earliest, where `NIFTY26DECFUT` goes back to 2018. They go on from where their answers end.
- **What it will ask,** counted from the log with the lists of 24 December, by the dry run's own code:

  | Day it runs | Futures asked whole | NSE | BSE |
  | --- | --- | --- | --- |
  | 25 December | 0 | | |
  | 29 December | 0: FYERS lists an expiry from the day after | | |
  | 30 December | 224 | 1 of stage 1, 5 of stage 2, 218 of stage 4 | |
  | 1 January, with none asked on 30 December | 241 | the same 224 | 1, 2 and 14 |

  The options that expire with them are far more: the dry run of stages 1, 2 and 4 on 30 December counts about 100,000 requests, 5.6 hours at 300 a minute.

**The writers.** `frames` and `fno` now take the expired answer before the live ones.

- On the days before the live answers' own candles begin, a minute only the live answers hold is left out.
- After that, a day on which the expired answer holds a candle is that answer's alone, and any other day is the live ones'. The answer kept first used to win minute by minute, which would have been the live one.
- **No day mixes the two,** because they can be on different scales: FYERS halved TECHM's live history and doubled its volume after its split or bonus (769.10 for 1,538.20 on 1 October), and not its expired answers.
- **That matters after the roll too.** `MIDCPNIFTY26DECFUT` as downloaded on 3 December holds the January contract's candles to 2 December: an open interest of 64,920 that day and of 1,794,240 the next. The rule of the last expiry does not see it, because FYERS gave the wrong rank. It is in `FUTURES` from 25 November to 2 December, and `fno` writes it too; December's expired answer will replace it. No other future in `FUTURES` repeats another on any day from 24 November to 24 December.

**Nothing changes today,** since no future is kept from both routes yet: NIFTY, SENSEX, M&M, AMBUJACEM and MIDCPNIFTY from 25 September to 24 December came out with the bytes of the 308 files in place, and one more, AMBUJACEM's of 24 December, which is downloaded and not yet converted. BANKNIFTY's 16 wide files of December are those of the night's whole run, byte for byte.

## What the data showed

- **October 2026 is missing for 49 NSE stocks, and could still be asked.** FYERS answered their contract lists of the expiry of 27 October with 138 contracts in all and no future, where the three months on each side would make about 7,800. A kept list is never asked again, so nothing here will notice: their October futures and nearly all their October options are in no raw answer. Asking those 49 lists again, before Prime ends, is a step no command has yet. 18 other lists since 2018 are as short, at most three on any one expiry.

  360ONE, ABCAPITAL, ADANIENSOL, ADANIPORTS, AMBUJACEM, APLAPOLLO, AUROPHARMA, BAJFINANCE, BANDHANBNK, BHARTIARTL, BLUESTARCO, BRITANNIA, CGPOWER, CHOLAFIN, CIPLA, COCHINSHIP, CROMPTON, DIVISLAB, DRREDDY, EICHERMOT, ETERNAL, GODFRYPHLP, HCLTECH, HDFCBANK, HINDUNILVR, HINDZINC, IRFC, ITC, KALYANKJIL, LICI, LTF, LTM, MANAPPURAM, MANKIND, MARUTI, MOTHERSON, NAM-INDIA, NAUKRI, NESTLEIND, NHPC, PATANJALI, PGEL, PHOENIXLTD, RECLTD, SAIL, SWIGGY, TATASTEEL, TCS, ULTRACEMCO.
- **The early candles of December and January are kept, under other names.** Every live future of 241 underlyings was compared, from 29 July to 2 December, with the contract that held its rank on the day. All six values are equal in 92.8% of 6.65 million minutes of the nearest, 89.6% of 4.61 million of the second and 98.9% of 2.36 million of the third. So `27FEBFUT` holds December's own candles from 30 September to 27 October and January's from 28 October to 23 November, and `27JANFUT` holds December's from 28 October to 23 November (BSE by its own expiries). FYERS' expired route cannot give January's before Prime ends; this could. Nothing is written from it: using one contract's answer for another is the operator's to decide, and December's expired answers will show how exact it is.
- **BSE's days begin earlier.** Its September expiry was the 24th, so its files hold copied candles from 25 September, NSE's from 30 September. NSE's November expiry was the 23rd, BSE's the 26th.
- **FYERS has no candles of some November futures.** COROMANDEL, CUB, KARURVYSYA and SYRMA have futures from 28 October, and the expired answer of their November one is empty. IDEA's was refused with -99 each time it was asked.
- **Answers asked on the day itself hold its minutes twice.** The live futures' answers have every minute of 21, 23 and 24 December twice; in 51,065 of the 237,614 repeated minutes of NSE the two differ, in the open and with it the high or low. The writers take the first. Whether spots and options have it too was not looked at.

## Not proven

- **A real request.** The asking was tried on fakes, and counted on the real log.
- **An expired answer asked the day after the expiry.** Those looked at were asked two to six days after, and hold the expiry day. A future is asked only once, so look at the last candle after the run of 30 December.
- What FYERS gives for `MIDCPNIFTY26DECFUT` and `IDEA26DECFUT` once they have expired.

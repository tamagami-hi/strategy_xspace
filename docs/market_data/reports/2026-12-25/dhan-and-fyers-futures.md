# January's future from Dhan and from FYERS, compared

**2026-12-25, on `beonedge`, from answers already kept.** Read-only: no request was made and no file written.

**Why.** FYERS gives a live future its own candles only for the time since the last expiry; its earlier days come right only once the contract has expired ([futures-own-candles](futures-own-candles.md)). January 2027's contract expires after FYERS Prime ends, so its days from 28 October to 23 November 2026 (BSE to 26 November) would stay missing. Dhan's history gives a live future its own candles now. Dhan does not serve an expired one, by its documents; that has not been tried. So the question was whether Dhan's candles are good enough to fill the gap.

**How January could be checked at all.** FYERS answered `27FEBFUT` over those days with the contract that held its rank, which was January's. So the same contract's candles exist from both sources, minute by minute.

## The result

| Underlying | Minutes | Closes equal | All four prices equal | Worst close apart |
| --- | --- | --- | --- | --- |
| NIFTY | 6,820 | 97.5% | 83.9% | 0.09% |
| BANKNIFTY | 6,817 | 98.8% | 92.0% | 0.16% |
| RELIANCE | 6,818 | 98.6% | 88.5% | 0.25% |
| M&M | 6,781 | 99.7% | 98.0% | 0.26% |
| SENSEX | 6,242 | 99.9% | 98.8% | 0.28% |

- **On every day the high, the low and the last price are equal,** and so is the volume.
- **Where the prices differ, it is mostly the open.** Dhan's open is often the last price of the minute before.
- **No minute is missing on one side but for a handful:** four of M&M's, three of SENSEX's and one of BANKNIFTY's.

**The measure to hold this against** is FYERS with itself: November's contract, asked before and after its expiry, is equal in all four prices in 98.1% to 99.9% of its minutes. So two answers of one source agree better than two sources do, and both agree on what a day did.

**December's contract** was compared the same way, and over the days since 25 November, when both sources hold its own candles: closes equal in 87.1% (NIFTY) to 99.8% (SENSEX) of the minutes, never more than 0.17% apart.

## What was decided

SRC-32, the operator's "Yes, use Dhan" (2026-12-25): the nightly Dhan job asks every live future for the days its own candles lack, and adds them to the day files from the day it takes them over. A candle that is already in a file is not changed.

## Not proven

- **An expired answer against Dhan's for the same contract.** December's NSE contracts expire on 29 December; FYERS then serves them whole, and the comparison can be made on the same evening.
- Options, and days before 28 October.

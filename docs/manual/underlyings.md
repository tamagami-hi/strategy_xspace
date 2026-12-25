# What can be backtested: the underlyings

**Status: built (the platform's [PRJ-9](../plans/decisions.md)): the dashboard's API serves it since A6 (2026-10-31, `45bf79e`), and the market data API since B10 (2026-11-05).** This page says what they answer. The full field list is [http-api](../plans/next/http-api.md) §8.

StrategySpace backtests whatever tickvault saves: every index chain (NIFTY, BANKNIFTY, FINNIFTY, MIDCPNIFTY, SENSEX, BANKEX today), India VIX, the index futures, and the F&O stocks with their futures. The exchange matters only where it changes a number or a name: the key's spelling, the charges, the session hours and the holidays. It comes from one classifier compiled into the code ([architecture](../plans/next/architecture.md) §2): BANKEX and SENSEX are BSE's (their options and futures on BFO), every other index and India VIX are NSE's (NFO), and every F&O stock is NSE's. A strategy never names an exchange.

## Asking

From the dashboard, signed in (the browser sends the session and the Access cookie):

```
GET https://strategyspace.beonedge.in/api/v1/market/underlyings?from=2026-09-01&to=2026-10-29
```

From another application, with its Cloudflare Access service token ([the market data API](feed-api.md)), the same answer inside the feed's envelope:

```bash
curl -s "${AUTH[@]}" "$FEED/underlyings?from=2026-09-01&to=2026-10-29"
```

The dashboard's route answers from memory: `ssp-app` reads the archive's listing, the scan records (`source_days`) and the admin rows at its start and again after each `market_scan` and each change to the admin rows it reads, so a request opens no file. Until that first read succeeds, or with no archive configured, it answers `422 unconfigured`; a `from` after `to` is `400`.

Both ranges are optional; without them each instrument is checked over every day the archive holds. `include_untrusted_days=true` (the feed's `allow_untrusted=1`) counts the schema-1 index days of row 28 as usable, as a run that asks for them does.

## What it answers

For each underlying, indices first and then stocks, by name:

- **its name, its kind** (`index` or `stock`) **and its exchange** from the classifier (`NSE` or `BSE`, with the derivatives segment `NFO` or `BFO`), or `null` when the classifier has no row for it;
- **which instruments exist** (`spot`, `options`, `futures`, `equity`), each with the archive folder it comes from, its first and last day and its day count; options also give how many of those days have a trusted strike axis;
- **a stock's splits and bonuses** (`splits`, ENG-23), when the admin's table has any: a run of its futures or options puts the share's older prices back as they traded and leaves out a confirmed one's own contract month (ENG-28), and a position held over one is left out of every figure;
- **its untrusted days** (row 28: the schema-1 index days, 2026-07-23 to 2026-08-31) and the days not scanned yet (`unscanned_days`: listed chain days without an accepted scan record);
- **whether it can be backtested**, per tradable instrument and for the underlying as a whole, with the reasons when it cannot;
- **which data holds it** (`sources`, `seconds` and `minutes`), and what the minute candles hold of it (`minute_instruments`).

The dashboard's underlying picker, the builder's validation and a run's refusal (`422 not_backtestable`) read this same answer.

## When something cannot be backtested

Each reason names what is missing. Nothing is filled in (RULES.md rule 7) but a lot size or a charge from before the first one entered: the first one stands in, and the setups, the run and its result name it (SIM-41).

| reason | what it means | what to do |
| --- | --- | --- |
| `unclassified` | tickvault saves an index the classifier has no row for | confirm its exchange to the build (a question row); a release adds its row, and the next market scan reads its days |
| `minutes_only` | the archive holds no day of it, and FYERS' minute candles do | run it on minutes, or open one of its candle days in the replay or the simulator |
| `no_tradable_instrument` | the archive holds no option, future or equity of it (India VIX) | nothing: strategies read India VIX as a filter |
| `no_days` | the range holds no day of that instrument | choose a range the archive holds |
| `no_trusted_days` | every options day in the range has an untrusted strike axis (row 28) | choose later days, or ask for untrusted days explicitly |
| `no_lot_size` | no lot size applies to, or can stand in for, a contract the range's days trade, whether or not it expires in the range (each options day's own expiry, and from B3 each future listed on those days) | enter it on the admin's costs page (`/admin/costs`) |
| `no_charge_rate` | a charge the table levies for that exchange and kind has no rate in force on the range's first day and none that can stand in, or the table has no trading rows of that kind at all; the message says "settlement rate" when the missing one is charged at expiry rather than on a trade | enter or verify the rate on `/admin/costs/charges` |
| `no_session` | no F&O (or cash, for equity) session of that exchange is in force on the range's first day | enter the session on `/admin/costs/sessions` |

## A new underlying

When tickvault starts saving an index, its folder appears under the archive's `INDICES/`, and the catalogue lists it on its next build with its days and the reason `unclassified`. Nothing is run for it until a release adds its classifier row, once the operator has confirmed its exchange, because its keys are kept for good (SID-3). The next market scan then reads its days, and it can be backtested once its lot sizes are entered; the charges and sessions are already per exchange.

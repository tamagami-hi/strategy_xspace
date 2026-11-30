# Why the option chain's deltas read unknown, 2026-12-01

**Written by the `chainview` track on 2026-12-01 (D52) from 36 chains read on the test stack on `beonedge`, read only, with the market shut.** The operator asked, of the chain opened by "Show the option chain": "some deltas are still shown as unknown, check and find why they are unknown, if whether they are due to rust datatypes or needs some special care for handling such values."

**The answer: none of them comes from a datatype, an overflow or rounding.** Every unknown delta in the sample is a side where Black-76 has no value to give: 80.5% are quoted with a mid of bid and ask at or under the option's intrinsic value, almost all deep in the money, and the rest have no bid or no ask. No side failed in the solver, and no frame lacked a rate, a session or a forward.

## How it was measured

[chain-deltas.py](chain-deltas.py) is a `study(client, args)` for the test stack's driver (`docs/manual/test-stack.md`). For each day it opens a replay (`POST /api/v1/replays`), seeks to 15:29:00, reads `GET /api/v1/replays/{id}/chain` at six seconds and closes the replay; it also checks that `GET /api/v1/market/chain` answers the same chain at 09:16:00 (it did, on all six days). It reads the admin's session rows for each expiry instant. Each side whose delta is null is put to `greeks.rs`'s own tests in that order, in Python's f64, from the answer's own fields: a frame-wide cause (no rate, no forward, at or after the expiry), then the quote (`usable_mid`: a bid and an ask above 0, the ask not under the bid), then the bounds (the mid at or under the discounted intrinsic value, or at or over the discounted upper bound, from the answer's forward), and anything left is the solver's. For a side the solver failed, it tries an f64 bisection of Black-76 and replays the `blackscholes` crate's f32 arithmetic, to tell a precision fault from no value. For every known delta it works the f64 delta at the same IV and keeps the largest gap. It prints counts only; no quote leaves the server and no file was copied.

```
T=release_manager/stacks/strategy_space_test/ssp_test.sh
$T drive --file chain-deltas.py -- study chain-deltas.py count \
  NIFTY:2026-11-23,NIFTY:2026-11-17,NIFTY:2026-11-12,NIFTY:2026-11-27,SENSEX:2026-11-26,SENSEX:2026-11-20 \
  09:16:00,09:30:00,11:00:00,13:00:00,15:00:00,15:29:00
```

The answer, whole, is [chain-deltas.json](chain-deltas.json). The stack ran the live release's images (`0.1.1-dev.1075.g1eac4dce4.dirty`), with the admin tables copied from live: a risk-free rate in force on every day, and NSE's and BSE's F&O sessions closing at 15:40 from 2026-08-03.

## What it found

| | sides | known delta | unknown | at or under intrinsic | no bid | no ask |
| --- | --- | --- | --- | --- | --- | --- |
| NIFTY 2026-11-23, expiry day | 1,134 | 886 | 248 | 191 | 39 | 18 |
| NIFTY 2026-11-17, expiry day | 1,212 | 983 | 229 | 137 | 92 | 0 |
| NIFTY 2026-11-12, expiry 2026-11-17 | 1,212 | 1,012 | 200 | 194 | 0 | 6 |
| NIFTY 2026-11-27, expiry 2026-12-01 | 1,188 | 1,047 | 141 | 139 | 0 | 2 |
| SENSEX 2026-11-26, expiry day | 1,212 | 924 | 288 | 195 | 77 | 16 |
| SENSEX 2026-11-20, expiry 2026-11-26 | 1,212 | 1,030 | 182 | 181 | 0 | 1 |
| **all** | **7,170** | **5,882** | **1,288** | **1,037** | **208** | **43** |

No side fell to the solver (0), no side had an IV with a null delta (the mark of a NaN, 0), no side had an ask under its bid (0), and no frame lacked its rate, session or forward (0).

- **At or under intrinsic, 1,037 sides.** The book straddles the intrinsic value and its mid lands under it on 1,005 of them: a wide, lopsided spread on an illiquid strike. On the other 32 the ask too is at or under it, a stale or crossed quote. 929 are more than 3% in the money against the forward, 87 are 1 to 3%, and 21 within 1%; 754 sit more than ₹5 under the intrinsic value, 202 between ₹0.50 and ₹5, 74 between 5 and 50 paise and 7 under 5 paise. Calls and puts are hit alike (488 and 549), each on its own in-the-money side, so a wrong forward does not explain them: it would push one side under and lift the other.
- **No bid, 208 sides, all on expiry days,** far from the money (204 more than 2% from the spot): options worth nothing at the close that no one bids for. **No ask, 43 sides,** 2 to 10% from the spot.
- **The expiry day's last minutes hold most of them:** at 15:29 the expiry days had 88 of 198, 119 of 202 and 124 of 202 sides unknown, against 7 to 42 at the other seconds, as time value collapses and in-the-money options trade at or under parity.

## The datatypes

- **Prices are integer paise (`i64`) end to end and the Greeks are worked in `f64`,** except inside the `blackscholes` 0.24 crate, which takes and returns `f32`. Over the 5,882 known deltas the largest gap between Rust's delta and an f64 Black-76 delta at the same IV is 0.000131 (0.000002 to 0.000131 by day), under a seventieth of the table's 0.01 step. The crate's f32 cannot have made an unknown here: every null was decided by the f64 tests before the crate was called.
- **One latent fault, now fixed (D52 task 1).** A volatility below f32's range (1e-50, say) reached the crate as 0, its d₁ became 0/0, and `black76` returned NaN Greeks as values; `serde_json` writes a NaN as `null`, so such a side would have read unknown with no cause. None occurred in the sample. `black76` now refuses any value that is not finite as `Unknown::Solver` (`tests/unit/core/greeks_unknown.rs`).

## What changed

Each side of `GET /api/v1/market/chain` and `GET /api/v1/replays/{id}/chain` now carries `greeks_unknown` beside a null IV and delta, the cause's code (`no_bid`, `under_intrinsic`, …), null when they are known; the feed's chain carries it too when `greeks=1`. The two causes that were one each are split so the words can be plain: `NoQuote` into `no_quote`, `no_bid`, `no_ask` and `ask_under_bid`, and `OutsideBounds` into `under_intrinsic` and `over_upper_bound`. The chain table says it once for both cells, "unknown: under intrinsic value", with the whole sentence on hover, and counts the causes under the forward. A delta is never estimated where the model has none.

**Special care, if wanted, is the operator's choice.** A deep in-the-money option's delta tends to ±1 (discounted), and its IV could be read from the ask, the last price or a parity-adjusted mid instead of a mid under parity; each would show a number the quotes do not give, so the chain keeps them unknown and says why.

## Open interest, for max pain

OI is a `u64` in the archive and 0 is a value there, never unknown (`tickvault-archive.md`, rule 5): no side in the sample had a null OI, 593 of 7,170 (8.3%) had an OI of 0, and no frame had an OI of 0 on every strike.

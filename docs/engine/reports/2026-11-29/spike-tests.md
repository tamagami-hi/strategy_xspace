# The spike score on the archive, 2026-11-29

D38's spike score (SPEC-9, `spike()`), tested on `beonedge` at 0.1.1-dev.1075 (`main` at `1eac4dc`). There were four tests:
1. Does it take trades?
2. Do its entries beat random entries?
3. How big a rise does each threshold need?
4. Does ATM IV fall back after a spike?

Nothing was changed on the VPS. The strategies and sweeps are TEST ones in the operator's account, and the minute table was only read.

**How the scripts ran:**
- **The `.js` files:** Playwright functions run in a signed-in browser session against the live app's API (`page.evaluate` with the session's CSRF token).
- **The `.py` files:** run inside the worker, read-only, as `ssh beonedge 'docker exec -i ssp-worker python3 -' < threshold.py`. They read `/app/data/market/minutes/<U>.parquet`.
- **`null-analysis.js`:** takes `null-direction.json` in place of `__DIR__`.

## 1. Does it take trades?

**The sweeps:** six grid sweeps (`spike-create.js`), 22 trials, read with `spike-results.js`.
- **Range and fills:** 2026-07-23 to 2026-11-27, untrusted days excluded, 60 days run; `next_touch` with a 1 s delay.
- **Figures:** one lot per leg, net P&L excluding brokerage.
- **Every strategy:**
  - sells the ATM option and buys the 4th strike further OTM on the same side;
  - enters on its condition between 09:20 and 15:00 while flat;
  - exits at 15:15, with no stops.

**The two detectors:**
- **z:** `spike("atm_iv", 15m, 20, 5m).up >= param("k")`, with `spot > ago(spot, 15m)` for a call credit or `spot < ago(spot, 15m)` for a put credit; k swept over 2 to 5.
- **raw:** CalSpread Spike's rule, `(straddle("min") / lowest(straddle("min"), 30m) - 1) * 100 >= param("pct")`, with the same spot condition, NIFTY only; pct swept over 3, 5 and 8.

**When each could trade:**
- The score needs 20 complete earlier sessions, so it first traded on 2026-10-12, about 33 trading days to 27 Nov.
- `spike-complete.js` checked that every minute from 09:15 to 15:39 is known for spot, the ATM straddle and ATM IV on seven sample days.

**Entries (spreads) and net P&L:**

| Strategy | k = 2 | k = 3 | k = 4 | k = 5 |
| --- | --- | --- | --- | --- |
| z NIFTY call credit | 26, −₹21,551 | 18, −₹10,484 | 11, −₹5,041 | 6, +₹1,863 |
| z NIFTY put credit | 30, +₹6,449 | 24, +₹16,051 | 13, +₹11,332 | 5, +₹8,358 |
| z SENSEX call credit | 28, −₹20,143 | 22, −₹11,682 | 9, −₹7,367 | 5, +₹1,667 |
| z SENSEX put credit | 30, +₹7,147 | 26, +₹5,956 | 13, −₹275 | 5, −₹2,239 |

| Strategy | pct = 3 | pct = 5 | pct = 8 |
| --- | --- | --- | --- |
| raw NIFTY call credit | 55, −₹12,461 | 45, −₹12,036 | 31, −₹7,554 |
| raw NIFTY put credit | 53, −₹10,868 | 48, −₹6,238 | 37, −₹8,334 |

**Per spread, gross, at k = 3 and pct = 5:**

| Strategy | Spreads | Won | Mean | Best | Worst | Before 09:45 |
| --- | --- | --- | --- | --- | --- | --- |
| z NIFTY call | 18 | 8 | −₹556 | +₹3,279 | −₹5,905 | 2 |
| z NIFTY put | 24 | 17 | +₹695 | +₹4,505 | −₹4,898 | 6 |
| z SENSEX call | 22 | 12 | −₹500 | +₹2,992 | −₹4,823 | 3 |
| z SENSEX put | 26 | 17 | +₹259 | +₹2,775 | −₹2,829 | 4 |
| raw NIFTY call | 45 | 24 | −₹239 | +₹4,329 | −₹7,975 | 28 |
| raw NIFTY put | 48 | 25 | −₹105 | +₹4,592 | −₹8,476 | 28 |

**What it shows:**
- **The score trades through the day.** At k = 3, only 2 to 6 of 18 to 26 entries came before 09:45.
- **The raw rule still catches the open.** It entered on 31 to 55 of 60 days, about 60% of its entries in the first half hour.

## 2. Do its entries beat random entries?

**The null grid:** four TEST null strategies (`null-create.js`) hold the same spreads, entered `at_time`.
- **Entry:** `timing.entry.at` swept every 5 minutes from 09:20 to 15:00 (69 values).
- **Range and fills:** 2026-10-12 to 2026-11-27, with the same fills.
- **Size:** 276 runs, finished in under 15 minutes.
- **Cells:** 2,206 NIFTY and 2,205 SENSEX day-and-time cells.
- **Days covered:**
  - 33 days, one of them the Sunday special session of 2026-11-08 (late cells only);
  - 2026-10-19 has no cells before about 09:40.

**The test (`null-analysis.js`):**
- **Matching:** each spike spread is placed on its nearest 5-minute slot and draws one cell from its pool.
- **Draws:** 9,999 per comparison (seed 20261129); `p = (1 + #{null mean ≥ spike mean}) / (9,999 + 1)`, one-sided.
- **Pools:**
  - the same slot on days of the same DTE (the main test, 3 to 7 days per pool);
  - the same slot on any day;
  - the same slot and DTE where the spot moved toward the short strike over the 15 minutes before, as the spike entries require. The spot's direction comes from the replay series (`null-direction.js`, `null-direction.json`).

**The null alone:** any 5-minute entry, every day, held to 15:15.

| Spread | Mean net per spread | Won |
| --- | --- | --- |
| NIFTY put credit | +₹261 | 1,342 of 2,206 (61%) |
| NIFTY call credit | −₹478 | 1,022 of 2,206 (46%) |
| SENSEX put credit | +₹197 | 1,270 of 2,205 (58%) |
| SENSEX call credit | −₹374 | 968 of 2,205 (44%) |

**Spike entries against the time-and-DTE null** (spreads: spike mean against null mean, p):

| Strategy | k = 2 | k = 3 | k = 4 | k = 5 |
| --- | --- | --- | --- | --- |
| NIFTY put | 30: +₹215 vs +₹296, 0.57 | 24: +₹669 vs +₹427, 0.32 | 13: +₹872 vs +₹530, 0.23 | 5: +₹1,672 vs +₹798, 0.09 |
| SENSEX put | 30: +₹238 vs +₹103, 0.29 | 26: +₹229 vs +₹212, 0.47 | 13: −₹21 vs +₹153, 0.71 | 5: −₹448 vs −₹123, 0.73 |
| NIFTY call | 26: −₹829 vs −₹647, 0.65 | 18: −₹582 vs −₹649, 0.46 | 11: −₹458 vs −₹371, 0.57 | 6: +₹311 vs −₹401, 0.29 |
| SENSEX call | 28: −₹719 vs −₹662, 0.57 | 22: −₹531 vs −₹459, 0.58 | 9: −₹819 vs −₹693, 0.57 | 5: +₹333 vs −₹648, 0.13 |

**Adding the spot direction to the null** leaves NIFTY put at p 0.32, 0.32 and 0.23 for k = 3, 4 and 5. Its lowest p anywhere is 0.058 (SENSEX call, k = 5, 5 spreads).

**The spread of one trade's P&L:** the sample SD is ₹2,273 for k = 3's NIFTY put spreads, ₹1,927 for the null at 12:00 and ₹3,404 at 09:20. Telling a ₹240 excess from noise at two standard errors takes about 350 spreads; a ₹700 excess about 40.

**What it shows:**
- **No trial beat random entry.** The lowest p under the main null is 0.09 (5 spreads), across 16 trials.
- **The put credits' profit is the spell's.** Put credits made money, and call credits lost, at almost every time of day.

## 3. How big a rise does each k need?

`threshold.py` (output `threshold.json`) works SPEC-9's profile and level exactly as `expr::indicators::profile` and `spike` do: a 7-term least-squares fit of ln mean moves over the 20 most recent complete earlier sessions. It does this on each day from 2026-10-12 to 2026-11-27.

The rise needed is IV now over its 15-minute low, `e^(k × L × √Σ s(m)²) − 1`.

**NIFTY on the median day** (rise above the 15-minute low; median ATM IV in brackets):

| Time | Normal 15-min move | k = 2 | k = 3 | k = 4 | k = 5 |
| --- | --- | --- | --- | --- | --- |
| 09:30 (17.3%) | 2.3% | 6.1% | 9.2% | 12.5% | 15.8% |
| 10:00 (16.7%) | 2.1% | 4.5% | 6.8% | 9.2% | 11.6% |
| 11:00 (16.5%) | 1.4% | 2.8% | 4.3% | 5.7% | 7.2% |
| 12:00 (16.0%) | 1.4% | 2.7% | 4.1% | 5.6% | 7.0% |
| 13:00 (15.8%) | 1.5% | 3.0% | 4.6% | 6.1% | 7.7% |
| 14:00 (15.6%) | 1.7% | 3.3% | 5.0% | 6.8% | 8.5% |
| 15:00 (15.3%) | 1.6% | 3.4% | 5.2% | 7.0% | 8.8% |

**SENSEX** needs about the same from 11:00 on (4.2% to 5.7% at k = 3) and more at the open: 12.0% at 09:30, from IV near 19.7%.

**The level L at 11:00, by weekday:**
- **NIFTY:** 1.86 on the expiry Tuesday (4 days) and 1.72 on Monday, against 0.78 on Wednesday.
- **SENSEX:** 2.13 on the expiry Thursday, against 0.80 on Friday.

An expiry day therefore needs about twice the rise: at 11:00 and k = 3, NIFTY needs 7.9% (+1.3 vol points) on Tuesday and 3.3% (+0.5) on Wednesday.

**Across days,** NIFTY at k = 3 needs between 3.0% and 9.3% at 11:00 (the 10th to 90th percentile), and between 6.7% and 24% at 09:30.

## 4. Does ATM IV fall back after a spike?

**`iv-after.py`** (output `iv-after.json`; the first pass with means is `iv-after-means.py`):
- **Events:** the minute table's 33 NIFTY and 32 SENSEX days from 2026-10-12. The score is worked at minute resolution, so the 15-minute low is the lowest minute value. An event is each minute where z first reaches k, from 09:20 to 15:00.
- **Outcome:** ln(IV after h / IV at the event), against the same minute on every other day.
- **Statistic:** the median, against 9,999 medians of same-minute random draws (seed 20261129).
- **Expiry days** (DTE 0, from the null runs' trades) are shown apart, since ATM IV on an expiry afternoon is unstable.
- **Why medians:** the means pass is dominated by a few 20–40% expiry-afternoon moves.

**NIFTY without expiry days** (median % change of IV, event against random, p that it falls more):

| Events | Count (days) | 15 min | 30 min | 60 min | to 15:15 |
| --- | --- | --- | --- | --- | --- |
| k = 3, any | 41 (12) | −1.03 vs −0.52, 0.011 | −1.75 vs −1.23, 0.025 | −2.50 vs −2.21, 0.25 | −5.37 vs −4.74, 0.19 |
| k = 3, spot down | 24 (10) | −1.36 vs −0.54, 0.002 | −1.84 vs −1.17, 0.034 | −2.80 vs −2.27, 0.17 | −6.04 vs −4.94, 0.14 |
| k = 3, spot up | 17 (7) | −0.60 vs −0.50, 0.38 | −1.60 vs −1.26, 0.16 | −0.24 vs −2.13 (stays up) | −3.69 vs −4.36 |
| k = 4, any | 8 (8) | −1.58 vs −0.54, 0.016 | −2.69 vs −1.04, 0.009 | −4.25 vs −2.08, 0.005 | −5.36 vs −4.97 |

**NIFTY on all days, spot-up spikes at k = 3 (28 events, 11 days):** IV rose a further 0.95% in 5 minutes (random −0.17%). It ended +3.04% by 15:15, against −2.16% for random moments.

**SENSEX without expiry days, k = 3 (28 events, 11 days):**
- IV fell 0.62% more than random only in the first 5 minutes (p 0.001).
- After spot-down spikes it rose for 15 minutes (+0.86% vs −0.47%) while NIFTY's fell back. The two indices' spots move almost alike (`null-direction.json`), so the split looks like noise.

**What it shows:**
- **A small reversion on NIFTY outside expiry days:** after a k = 3 spike, IV fell about 0.5% of its level more than random moments over 15–30 minutes. That is about 0.085 vol points, a tenth of the spike's own median rise of about 5.6%, and it is gone by 60 minutes.
- **Too small to trade.** These are estimates, not measurements:
  - **The gain:** at about ₹1,050 of ATM straddle vega per vol point per NIFTY lot at 3 DTE (F 22,500, vega ≈ F·φ(0)·√T), the reversion is worth about ₹90 a lot.
  - **The cost:** an iron fly's round trip costs about ₹360, or about ₹170 without brokerage. That is eight fills crossing about ₹15 of half-spread each, about ₹52 of charges, and ₹189 of brokerage with GST at ₹20 an order.
- **Caveats:**
  - Events cluster within days, so the p-values overstate the evidence; the share of events below random is 57–67% in the best groups.
  - About 180 comparisons were made.
  - The data covers one spell of 32–33 days.

## 5. Reading the four together

1. **The score does what it was built for.** It fires through the session on a rise measured against that minute's normal move, and not mostly at the open as a fixed percentage rule does.
2. **Its entries add nothing detectable to a credit spread held to 15:15.** The put side's profit is the market spell's.
3. **The premise of fading a spike holds only weakly:**
   - on NIFTY outside expiry days, by about 0.085 vol points for 15–30 minutes, which is less than the cost of trading it;
   - after spot-up and expiry-day spikes, IV tends to keep rising.
4. **Next would be more days and a locked hold-out,** and the same null run again on them. The score's warm-up uses the first 20 complete sessions of any range.

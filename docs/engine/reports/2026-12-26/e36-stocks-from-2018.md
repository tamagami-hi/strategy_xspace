# Release 1.12.0 on real data: stocks from 2018 (E36, 2026-12-26)

**Result: no wrong figure was found in about 50 runs, and the release is live since 10:17. The rights issues and demergers of seven stocks were entered on live at 10:34, with 66 older lots: without them those seven choose wrong strikes on dates before the event, without a warning.**

- **Where:** `beonedge`'s test stack, `1.11.1-dev.2267.ga33642433` (`main` at `a3364243`, the code of `e391d6f6`), 2026-12-26 from 09:12 to 09:50 IST, after its market scan had ended.
- **How:** stored runs asked again and compared; new runs over dates around real events; fills, lots and charges worked out again from the tables; then a short walk over the live site.

## 1. What must not have changed

| Runs | Result |
| --- | --- |
| NIFTY per second, BANKNIFTY on candles from 2018 to 2026, NIFTY hybrid, NIFTY overnight in 2024, ITC's share and future | every metric, day, fill, trade, equity point and cost row the same, up to 8,028 fills |
| RELIANCE overnight, late 2026 | the same but its costs: the stored run is older than the stocks' brokerage rows |
| Five stored runs read before and after the upgrade | the same answers, byte for byte |

## 2. Old share prices on the scale of their options (ENG-28)

| Asked | What came out |
| --- | --- |
| RELIANCE, September to November 2024 | 19 days put back × 2; the 20 days of the bonus's contract month left out by name; on 20 September 2024 the strike 2,960 with the share at 2,953 |
| HDFCBANK 2019 and 2025, NESTLEIND 2023 and 2024, WIPRO 2019 | stocks with two events: × 4 then × 2, × 20 then × 2, × 2.6667 then × 2 |
| ADANIENT, UPL and VEDL, their rows and older lots entered | × 1.0315, × 1.0422 (2019: × 1.5633) and × 2.67; the days with no fitting scale left out by name |
| The same three, the row entered but no older lot | every day before the event left out, with the reason |
| CANBK 2022, ANGELONE 2025, PERSISTENT 2023 | days whose files fit no scale left out by name |
| RELIANCE's share held over 28 October 2024 | the position left out whole, with the bonus named |
| RELIANCE and ADANIENT in the replay | the share as it traded, with the factor and the event in words |

All 799 traded days of seven stocks took the nearest strike that the files hold.

## 3. An exit with no later price (ENG-29)

SBIN's straddle from October 2018 to March 2019 has a known total. 17 October 2018 is named: its put last traded at 15:14, and its charges are worked out on that price. A view without that day differs by exactly that day. A new run of a stock without any event changes too: INFY from 2018 to 2026 has three days back that were left out before, all named.

## 4. Dates before the first lot size or charge (SIM-41)

For BHARTIARTL, SIEMENS, ADANIENT, UPL and VEDL the lot that stands in is named before Start and above the result, in the same words. Runs whose dates have all rows name none.

## 5. Worked out again by hand and by table

- One fill of RELIANCE, one of SBIN and one day held over two sessions, to the last digit.
- The charges of 13,649 fills, and every day's and run's total: no difference. Seven fills at an expiry were not worked out again.
- 792 fills read in pages of 50, 100, 499 and 500: the same fills.

## 6. On the live site

All 16 pages a plain user has opened without an error, Replay and Simulator under Explore. All six tabs opened on two stored runs, one of 1,931 days. Four small new runs were right and are removed again: BANKNIFTY and SBIN in October 2018, RELIANCE in September 2024, NIFTY per second in December 2026. After the admin's rows were in, the replay named the right factor for ADANIENT, UPL and VEDL.

## What is open

- **A rights issue or a demerger that nobody has entered.** Before this release a stock's oldest dates were refused for want of a lot; now a lot that stands in lets them start. Without the event's row ADANIENT took another strike on all 31 days compared, and UPL on all 18, and nothing said so. IDEA, BHARTIARTL, UPL, SIEMENS, TMPV, ADANIENT and VEDL have their rows on live now; the next such event is only as safe as its entry, for which the admin's bell names each lot that rose without a reason.
- **Share runs before 1 October 2018:** the charges that would stand in are listed, and Start is then refused because no session row is in force.
- **CANBK loses 10 of 23 days** in May and June 2022, because its future stood 3% below the share.
- **"The last price in the data" can be data that ends early:** some of INFY's options of 23 January 2024 end between 15:06 and 15:09 while others trade on. The label says what it is.

## Not checked

- An index with a stand-in, and a charge that stands in inside a run: every index option day held has its own rows.
- A lot carried over an ordinary split or bonus: no stock held has that gap.
- The bell's lines for a raised lot, charges to look at and an undated rate: nothing to show that day.

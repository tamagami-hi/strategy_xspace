# The option simulator page

**Status:** planned 2026-12-11 on the operator's ask, with AlgoTest's option simulator as the example: "I would like to add another page for the live stack, a simulator page like this … include this in the plan as well and lay it out in the 15dec stretch". It is milestone E3 on the board. The operator answered Q-110 to Q-115 the same day: PRJ-11 to PRJ-16. **Built** 2026-12-11 to 2026-12-14 as E3, tasks 2 to 5 and 7 to 12 (`aca8801` to `570bc26`), and closed with task 6 (2026-12-15). The routes as built are [http-api](../../plans/next/http-api.md) §7's, the page is [dashboard](../../plans/next/dashboard.md)'s "The option simulator", and [the simulator manual](../../manual/simulator.md) is the user's guide; where this plan and they differ, they describe the code (rule 20). Since: an order fills at the second the page showed (RA-R2), the book's charges can be turned on (PRJ-19, E8), a manual fill names its price's age (PRJ-20), and an exit before a leg's later exit is refused (PRJ-21).

## 1. What it is

A page where a user picks an underlying, a day and a second, and trades options and futures by hand against that day's recorded prices. The user then steps or plays time forward and watches the book's MTM, payoff, Greeks and margin. Nothing is a backtest and nothing is stored as a run. The page answers "what if I had placed these legs at 09:16 on this day".

## 2. What it reuses

The simulator is a replay with no strategy attached (http-api §replays, ENG-5). A replay already gives:
- **the day:** an archive day, or a FYERS candle day with `source: "candles"` (D73);
- **the transport:** seek, step, play and speed (`POST /replays/{id}/control`), and `Transport.tsx`;
- **prices:** the chain at any second (`GET /replays/{id}/chain`, §8 and D52), and the spot, VIX and IV lines (`/series`);
- **charts:** the candlestick and line charts of the replay page (D17 to D43);
- **margin:** C2's margin over a book at a second (`/margin`, D55), and Black-76 Greeks in `ssp-core`.

What is new is a **manual book**: the legs a user places at the replay's current second.

## 3. The manual book (server)

- **`POST /api/v1/replays/{id}/orders`** takes `{"instrument": {"kind": "CE"|"PE"|"FUT", "expiry", "strike_paise"?}, "side": "buy"|"sell", "lots", "ts"?, "key"?}`: `ts` the second the page showed, `key` the order's own, so a double click books once.
  - It fills at once at the last traded price of its second (`ts`'s, else the replay's), with no delay and no slippage (PRJ-11). It can show charges (PRJ-19, the operator's answer to row 248 of 2026-12-14): STT, the exchange's, SEBI's, stamp duty, GST and a chosen brokerage plan, from the same tables and costs code a run uses, off until turned on, so its P&L can read net of costs; its gross reads "gross at LTP". Its lot is the one in force for the underlying's own kind, which the replay knows from the day it opened (an index's day or a stock's): an option's `index_option` or `stock_option` row, never told from the name (Q233). On a candle day that price is the minute's close. Archive and candle days work alike (PRJ-12).
  - A future fills at its own last traded price from the day's futures file: an index's `INDICES_FnO` file, or a stock's `STOCKS` file. On a candle day it fills at the close of the last minute closed by the replay's second, from the day's `1MIN/FUTURES/<exchange>/<name>/` file, which the day's memory budget counts (E3 T8). A day with no such file, or no row for the underlying, refuses a future and names which; a candle day names the file it looked for.
  - An instrument with no price at that second is refused, and the refusal names why (rule 5).
- **`GET /api/v1/replays/{id}/book`** gives each leg's entry, its price now and its MTM, then the realised, unrealised and total MTM.
- **Exiting a leg** (`POST …/orders` with the opposite side) realises its MTM. A leg's include switch is the client's, for the payoff and Greeks only.
- **The stream** carries the book's MTM with each state event, as it carries a strategy's positions. `PositionList` and `PnlCard` read it unchanged.
- **`GET /replays/{id}/margin`** answers for the manual book when no strategy is attached.
- **Export and import:** `GET …/book?format=json` and `POST …/book` (a book exported from the same underlying), checked against the day's instruments.
- **Where the book lives:** in the replay session's memory, as the session does (one per user, closed after 30 idle minutes), with Export and Import (PRJ-13).

## 4. Payoff and Greeks (server)

**`GET /api/v1/replays/{id}/payoff?ts&include=<leg ids>`** prices the included legs with `ssp-core`'s Black-76, each at its own IV at that second. The rate is the repo rate in force (ENG-8), and time runs to each leg's expiry session close. It gives:
- **the curves:** the expiry payoff and the T+0 curve, over a spot range of ±8% in 200 steps;
- **the summary:** breakevens, max profit and max loss (marked unbounded when a wing is open), POP and risk/reward;
- **Greeks:** each leg's delta, gamma, theta and vega, and their total;
- **its basis:** how every figure was worked out.

POP is the probability that the expiry payoff is above zero, under a risk-neutral lognormal spot at the nearest included leg's expiry with that expiry's ATM IV, summed exactly over the payoff's profitable intervals (PRJ-15). An unknown IV makes its leg's T+0 and Greeks unknown, and says why.

## 5. The page

- **Where it is:** the route `/simulator`, as **Simulator** in the menu's Test group, for every signed-in user (PRJ-16). It uses the new look (UI-2) in both themes at 1280.
- **The top bar:**
  - the day's slider from the session open to the close;
  - −1d, SOD, −1h, −30m, −15m, −5m, −1m, the date and time pickers, +1m, +5m, +15m, +30m, +1h, EOD and +1d;
  - Autoplay with the replay's speeds.
- **Left, the Option Chain tab:**
  - the underlying with its spot and change, and the near future;
  - the expiry tabs, each with its days to expiry;
  - the chain (D52's) with a Buy and a Sell button and a lots field on each strike's call and put, and the synthetic future at the ATM.
- **Left, the Positions tab:**
  - the legs, each with its include switch, side, name, entry, price now, MTM and Exit;
  - Realised, Unrealised and Total at the foot;
  - Export and Import.
- **Right, the Payoff tab:**
  - Total MTM, Max profit, Max loss, Margin (SPAN + ELM, D55's line), POP, Risk/reward and Breakevens;
  - Delta, Gamma, Theta and Vega, with a switch to multiply them by the lot size;
  - the payoff chart: the expiry payoff as gain and loss areas, the T+0 line, the spot and the MTM marker.
- **Right, the other tabs:**
  - **Greeks:** a table per leg and a total.
  - **Charts:** the underlying's candles (the replay's chart), the book's MTM line, or both.
  - **Activity:** each order, fill and exit, with its second.

## 6. Alerts (PRJ-14), and what is not in this cut

**Alerts are in this cut.** The book can carry an overall target and an overall stop-loss on its MTM, delta alerts and underlying alerts, set and edited on the page (Add/Edit). Each is checked at every second the replay plays, and an alert that fires is listed in Activity with its second.

**Not in this cut:** drawing tools on the chart, and more than one book per user.

## 7. Tasks (milestone E3; each lands on its day)

| # | Day | Task |
| --- | --- | --- |
| 1 | Thu 11 | This plan, and Q-110 to Q-115 |
| 2 | Fri 12 | The manual book (§3): orders, fills, the book, exits, MTM in the stream, margin over it, export and import. Tests first |
| 3 | Sat 13 | Payoff and Greeks (§4). Tests first, each figure worked by hand for a short straddle and an iron condor |
| 4 | Sun 14 | The page, part one (§5): route, menu, top bar, Option Chain and Positions |
| 5 | Mon 15 | The page, part two: Payoff, Greeks, Charts and Activity; journeys at 1280 in both themes and at 375 |
| 6 | Mon 15 | Close: the docs (http-api, dashboard, the manual), the build log, the checks; deployed with E1 |
| 7 | Mon 15 | Alerts (§6) |

## 8. The operator's answers (2026-12-11)

| Question | Decision |
| --- | --- |
| Q-110, the fill price | PRJ-11: at once, at the last traded price, no delay and no slippage |
| Q-111, which days | PRJ-12: every day, per second and FYERS 1-minute |
| Q-112, keeping the book | PRJ-13: with the session, plus Export and Import |
| Q-113, alerts | PRJ-14: yes, all of them |
| Q-114, POP | PRJ-15: left to the builder, as §4 says |
| Q-115, who sees it | PRJ-16: every signed-in user |

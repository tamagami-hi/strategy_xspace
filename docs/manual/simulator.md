# Trading a day by hand: the option simulator

The **Simulator** page, in the menu's Explore group, lets you pick an underlying and a day, place option and futures orders by hand at the day's recorded prices, and then move time forward and watch the book: its MTM, its payoff at expiry and today, its Greeks and the margin it would need. Nothing on the page is a backtest and nothing is stored as a run. It answers "what if I had placed these legs at 09:16 on this day".

Every signed-in user sees it, and each user's book is their own.

## Opening a day

Pick the **Underlying** (an index with its option chain, or an F&O stock), the **Day**, and, for a day held both as seconds and as FYERS minute candles, which to open. Then press **Open the day**. A link to the page may fill the underlying and the day for you; nothing opens until you press the button.

- **A day of seconds** is the archive's: prices move second by second.
- **A day of minute candles** is FYERS': prices move a minute at a time, and the price at any second is the close of the last minute that has closed by then, so at 09:15:59 no minute has closed and at 09:16:00 the 09:15 minute has.
- **A stock's day** has no option chain: only its future can be traded. A stock's candle day with no cash candle (the files hold only its futures that day) says "Spot unknown: no cash candle that day" where the spot would be, and the day list says the same beside the day.

The simulator and the [Replay page](getting-started.md#watching-a-day-the-replay) share one replay per user. Opening a day here closes a replay open on the Replay page, and the page says so before you open. **Change the day** in the header brings the opener back.

**The book lives with the day's replay.** It goes when the replay closes: when you open another day, here or on the Replay page, or after 30 minutes paused and unused. Export it first (below) to keep it.

**The page fills the window.** Under the time bar, the panel with the Option Chain and Positions tabs reaches the window's bottom, and the chain scrolls up and down inside it, never sideways. When the page is wide enough, about 1,710 px with the menu open, 1,510 with it collapsed, the analysis panel sits beside it, as tall; on a narrower window, as at 1,280, it follows under the chain.

## Moving through the day

The time bar shows the time (IST) and moves the day in steps:

| Control | What it does |
| --- | --- |
| −1d, +1d | open the day before or after that the data holds, at the same time of day; off when there is none |
| SOD, EOD | the start or the end of the day |
| −1h, −30m, −15m, −5m, −1m, +1m, +5m, +15m, +30m, +1h | back or on by that much; a step past either end of the day stops at it |
| Date | open any day the data holds |
| Time | type a time (HH:MM:SS) and press Enter or leave the field |
| Autoplay, Pause | play the day at 1x, 2x, 5x, 10x, 30x or 60x |
| The slider | any second from the open to the close |

Space plays or pauses. The arrow keys step one second (one minute with Shift), or on a candle day one minute (five with Shift).

When the book holds a leg, opening another day asks first, since the book goes with its day.

## Placing orders

The **Option Chain** tab shows the underlying, its spot and its change since the day's first known spot, and the nearest future by expiry with its price and its own lots field and **B** and **S** buttons. Below it, the day's expiry with its days to expiry (a day's chain holds its nearest expiry only), the chain at the second, and the **synthetic future** at the ATM strike: the strike plus its call's last price less its put's.

Each strike's call and put has a lots field (whole lots, 1 or more) with **B** to buy and **S** to sell. The chain is set compactly to fit its panel: small figures, a fixed width for each column, and a whole strike without its paise (₹25,850).

**B and S show what you hold, and a second press undoes it.** While the book holds an open bought leg of a contract at the second shown, its **B** is filled in green; while it holds an open sold leg, its **S** is filled in red. Press a filled button again to **undo** the position: its leg is removed from the book as if it had never been placed, with no exit, no realised P&L, no charges and no line in Activity. Press the other button of a held contract to switch sides: the held leg is undone and the new order placed. The lots field is not read for an undo. The near future's **B** and **S** work the same way. A leg with an exit (from Positions, or in an imported book) cannot be undone, and the page says so; **Exit** on Positions stays the way to close a leg at the price of the second.

**An order fills at once,** at the last traded price of the second shown, with no delay and no slippage. While the day plays, that is the second the page showed when you pressed, even when the replay has moved on by the time the order arrives. On a candle day that is the close of the last minute closed by then. The quantity is the lots times the lot size in force for the contract's expiry, from the admin's lot sizes. On a day before the first lot size or charge entered, the first one is used, and Positions names it with the date it is really from. Pressing a button twice before the first order has filled places it once. Each fill is named above the tabs with the time of the price it took and how old that price was: the archive holds a contract's last price at each frame, and when no frame falls on the second shown, the latest before it is used, so the price can be some seconds old (on a candle day, since the minute closed). No price is refused for its age, but a price more than 5 s old is warned of beside the fill, "Warning: the price is 30 s old, from 09:14:30, more than 5 s before the order" (PRJ-20); the fill stands. Every figure is gross at the last traded price until you turn the charges on (below).

An order is refused, with the reason in words, and nothing is placed when:

- the contract has no price at that second (its strike is not on that second's chain, or it has not traded);
- the day does not hold the contract (another expiry, a strike off the chain, no futures file for the day);
- no lot size is in force for it and none can stand in; where a demerger, a rights issue or a split that breaks a share is in the way, the reason names it;
- the day has no option chain (a stock's day, or a candle day with only the spot);
- after moving back, it is on the other side of a leg placed earlier whose lots are closed after the second shown ("leg 1 is closed later, at 10:30:00, so it cannot be closed again at 10:15:00", PRJ-21).

**An order on the other side of a contract you hold is an exit:** it closes that many lots, the oldest first, each realised at the fill, and any lots left over open a new leg on the order's side. Positions' **Exit** sends such an order; the chain's and the future's **B** and **S** undo instead, as above.

## Positions

The **Positions** tab lists every leg: whether it is included in the payoff, its side, the contract ("NIFTY 25,000 CE 2026-11-03", or "NIFTY future 2026-11-24"), the lots still open of those entered, the entry price and time, the price now and the MTM. **Exit** sends the opposite order for the leg's open lots, at the current price; a closed leg stays in the list with what it realised.

The foot shows **Realised**, **Unrealised** and **Total**, the total marked "gross at LTP". When a leg has no price at the second, Unrealised and Total say "unknown" and why, rather than a number made up.

**Show charges** under them is off until you turn it on (PRJ-19). On, the book is charged as a run's fills are, from the same tables: STT, the exchange's charge, SEBI's fee, stamp duty and GST, and brokerage when you choose a **Brokerage plan** ("none (excl. brokerage)" until you do). Each order is charged once, however many legs it closes, and an order above the freeze quantity in force pays brokerage for each slice it would be split into (SIM-29); with no freeze quantity in force for an F&O contract, Charges says "brokerage at least" and Net "at most". A stock bought or sold in the cash market is always one order and never "at least", since the cash market has no freeze quantity (SIM-30). **Charges** and **Net** (the total less the charges) then show beside the total; a charge with no rate in force for the day, or a plan with no row for the contract's kind on the day, makes Charges and Net "unknown", naming why. The fills do not change: still at the last traded price, with no delay and no slippage.

Moving the time moves the prices, and the book shows what was placed by the second shown: move back before a leg was placed, or before an exit, and the leg or the exit is hidden until the time reaches it again; nothing is removed. An order placed after moving back closes only lots of legs placed by that second, so it never closes a leg placed later.

The include switch is for the payoff and the Greeks only: a leg left out still counts in the MTM.

## Saving and loading a book

**Export** downloads the book as a file, `book-<underlying>-<date>.json`: each leg's contract, side, lots, entry and exits. **Import** loads such a file back, replacing the book. It is refused, and the book left as it was, when the file is not an exported book, is another day's or another underlying's, names a contract the day lacks, has an entry or exit at a time off the replay's day or after the time the replay has reached (move the replay there first), or at a price other than the contract's last traded price at that time, the refusal naming the leg. Each imported leg takes the lot size in force now. An import replaces the whole book, so an order sent again after it is placed anew, even one sent before it (PRJ-20). Alerts are not in the file.

## Payoff

The **Payoff** tab works out the included legs at the second shown:

- **Margin in use:** SPAN, exposure and premium, from the exchange's SPAN files for the day, as the replay works out a strategy's margin. With nothing held it says so; where the files cannot give a figure it says why.
- **Total MTM**, the whole book's, every leg included or not, gross at LTP, and the included legs' **Max profit**, **Max loss**, **POP**, **Risk/reward** and **Breakevens**.
- **Delta, Gamma, Theta and Vega**, with **Whole position (lots × lot size)**.
- Each tile holds its label and its figure; the ⓘ beside a label says what the figure is (POP's basis, Total MTM's "gross at LTP", the Greeks' "per unit of the lot size") and, for an unknown figure, why it is unknown.
- **The chart:** the payoff at expiry as gain and loss areas with its line, today's payoff (T+0) as a dashed line, the spot as a dotted line and the included legs' MTM now, realised and open, as a marker (none while one of them has no price), over the spot ±8%.

How the figures are made:

- **At expiry:** each included leg's value at the horizon, less its entry, times its quantity, plus what its exits have realised. The horizon is the nearest expiry among the included legs; a future that expires later is carried to it at the repo rate.
- **Max profit, Max loss and Breakevens** are exact, from the payoff's corners and its slope beyond the last strike. A side with no cap reads **Unlimited**.
- **Risk/reward** is the size of the max loss over the max profit: 2.00 risks ₹2 for each ₹1 the book can make. It is unknown, and says why, when either side is unlimited or unknown, or the book has no profit or no loss at expiry.
- **POP** is the chance that the expiry payoff is above zero, with the spot at the horizon lognormal about the forward at that expiry's ATM IV (risk-neutral), summed over the payoff's profitable stretches between its breakevens; the ⓘ beside POP names this basis in the server's words.
- **Today (T+0) and the Greeks** are Black-76 at each option's own IV at the second: on a day of seconds from the chain's bid and ask, on a candle day from the minute's closes, at the repo rate in force, with time run to the expiry's close. The IV is our own on every day, never the one that FYERS saves beside its candles, and the chain, the at-the-money IV line, the payoff, a delta stop and a delta alert all use the same one. So an option you enter now has earned nothing at the index's present level. An option that closes at or under what it is worth exercised holds no volatility of its own; it takes the IV of the other side at the same strike, marked "pe" on a call and "ce" on a put.

A figure that cannot be worked out reads "unknown", and its ⓘ says why: no leg placed by the second, the spot unknown, an option with no IV at the second, an untrusted strike axis, no chain on the day, or an option that expires after the horizon a future sets. A leg placed after the second shown but by the second the replay has reached is left out and named; after moving back, a leg placed after the replay's second is neither priced nor named, and the delta alert and the chain's Greeks leave it out too, until the time reaches it again.

## Legs

The **Legs** tab, between Payoff and Greeks, at the same height as every other tab and scrolling inside it, gives each leg you placed its own rules, the ones a strategy's legs take in the builder, run by the same code as a backtest's legs (PRJ-22):

- **Stop** and **Target**, each in a unit you choose: **% of premium** (of the leg's entry price), **premium points** (₹ of premium from the entry), **underlying points** (₹ the underlying moves from its price at the leg's entry: a sold call or a bought put stops when it rises that far, a bought call or a sold put when it falls) or **delta** (the leg's delta, as a number from 0 to 1: a sold leg stops when its delta grows to it, a bought leg when its delta shrinks to it, SPEC-37). A stop above, a target below for a sold leg; the reverse for a bought one.
- **Trailing**: each move in your favour of X moves the stop Y closer, in the stop's own unit (% or points of premium, or underlying points), never back; it can wait a while after entry (90s, 5m), and **lock and trail** keeps a profit once the premium has moved your way by an amount, then more for every further amount. A delta stop does not trail.
- **Re-entry**: after a stop, a target or either, at once or once the price comes back to the leg's first entry price, on the same side or the other, at most the number of times you give.

Each leg's rules fold under its card behind **Settings**, closed at first; folding them keeps what you typed. **Stop in**, **Target in** and **Steps in** each start at **None**, which sets nothing; choosing a unit shows its amount, and Save asks for it ("Enter the stop, or choose None."). Trailing steps move the stop, so with the stop at None, Steps in offers None only.

Press **Save** to set them and **Clear** to take them off; nothing is filled in for you, and Save stays off while something cannot be sent, saying what. Rules act from the next second, or the next minute on a candle day, and act on the leg as it plays: a stop or target exits the leg one second after the second that reached it, at the price an order then takes, named "by its stop", "by its target" or "by its trailed stop" in Activity and on the leg's card; a re-entry is a new leg, numbered as any other, carrying the same rules. The card shows the stop as it stands now (after trailing), the target, how far each is from the price in the unit you chose, the trail as one line ("Trail: each 10% of premium in its favour moves the stop 5% of premium, from 5m after entry", lock and trail after it as "once the premium is ₹20.00 in its favour the stop keeps ₹5.00 a unit, then ₹5.00 more for each further ₹10.00", or "No trail"), the re-entries made and left, and every exit and re-entry the rules made with its time and price. Moving back in time shows the leg as its rules left it at that second, as playing on to it does. Undoing a leg undoes what its rules did; a re-entry follows its leg and cannot be undone by itself.

**On a candle day** each minute is judged on its high and low, the one against the leg first, so a minute that touched both the stop and the target counts as the stop (SIM-39). Each level shows two readings side by side: "High/low, worst first: hit at 10:42", the one acted on, and "Close: not hit", what a rule that read only each minute's close would have seen, with this line above them: "Minute candles keep only open, high, low and close, so a price can cross a level inside the minute and be back by its close. The simulator acts on the high and low, the adverse one first, the safer reading; the close shows what a close-only rule would have done."

The simulator holds each contract's last price only, so the rules read that, never a bid or ask. A level whose value is unknown at a second (no price, no spot, no delta) is not judged there. **A stop, a target or a trail on the underlying is judged even while the leg itself has no price** (no trade in its minute, its strike off the chain for a while), as in a backtest: the leg's card says "Exit waits: the leg had no price where its level was reached", and the leg leaves at its next price. Change or clear the leg's rules before then and that exit is given up; with no price left that day the leg stays open. Delta on a day of seconds needs the day's bid and ask, read once when a delta rule is saved, and a rate in force; a rule's exit that finds no price is named and tried again at the next second. An exported book carries the rules' exits and re-entries as plain exits and legs, not the rules.

## Greeks

The **Greeks** tab lists each included leg with its IV (a future has none) and its delta, gamma, theta and vega, and their total. Delta is per rupee of the forward, gamma per rupee, theta in rupees per calendar day and vega in rupees per volatility point. They are per unit by default, signed for the side: each leg's row one unit of the underlying whatever the lots held, and the total the whole position over the lot size, "per unit of the lot size", so a leg of 2 lots weighs twice a leg of 1 (Q193); **Whole position (lots × lot size)** shows them for the whole quantity (UI-19). A future's delta is its quantity. A leg whose IV is unknown shows why across its row, and the total is then unknown too.

## Charts

**Show** picks the underlying's chart (the replay's own chart, with its timeframes and indicators, the Fibonacci ladder among them), the book's MTM, or both. The MTM line is the book's total at each second watched since the day was opened here, with each fill and exit marked; a seek back cuts it back to the second sought, and it carries on from there.

## Alerts

The **Alerts** tab sets alerts on the book:

| Alert on | Fires when |
| --- | --- |
| Target on the MTM | the book's total MTM is at or above the level, in ₹ |
| Stop-loss on the MTM | the total MTM is at or below minus the level, in ₹ |
| Delta | the book's total delta (as the Greeks show it with Whole position ticked) crosses the level the way you chose |
| The underlying | the spot crosses the level, in ₹, the way you chose |

Type the level (rupees to the paisa, or a number for delta), for a delta or underlying alert choose its **Direction**, **Crosses above** or **Crosses below**, and press **Add**; no level or direction is filled in for you. A "crosses above" alert fires when the value, once seen below the level, reaches it, and "crosses below" the other way; set with the value already past the level, it waits for the value to come back and cross ("Waiting for a known value below the level").

The server checks every alert at every second the replay passes, whatever the speed, so a 60x play or a jump forward never skips one. **Each alert fires once,** at the first second its condition holds, and stays fired; an unknown value never fires it. An alert that has not fired has **Edit** and **Remove**; moving back in time looks again from the second you land on for the value on the starting side.

## Activity

The **Activity** tab lists, in time order with the second of each, every fill and exit ("Sold 1 lot of NIFTY 25,000 CE 2026-11-03 at ₹101.70", an exit with what it realised), every order refused with the refusal's words ("Refused: buy 2 lots of NIFTY 26,000 CE 2026-11-03: strike 26000 is not on the day's chain") and every alert that fired. A refused order is not marked on the charts.

## What it does not do

- It places no real order: StrategySpace has no way to.
- A strategy cannot be attached here; the Replay page plays a strategy's day.
- Only the day's nearest expiry is on the chain.
- Fills take no slippage and no delay, charges are left out until turned on, and the book is not stored beyond its exported file.

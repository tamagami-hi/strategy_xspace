# What if: the ways the rest of a day could go

The **What if** page, in the menu's Explore group, takes one minute of a day and draws 2,000 ways the index could go from there to the close, with the prices of its options on each of them. It answers "what would this option be worth if the day went like that". It does not say which way comes.

Every signed-in user sees it. It sends no order, tests no strategy and stores no run.

**How far it is tested stands above the charts.** While it says "Tried on open days, not yet on unseen ones", the drawing has been held against past days that were open while What if was built, and not yet against the days kept unseen for that purpose. Until then look at it, and rest nothing on it.

## What is real and what is drawn

**The candles are the real market. Everything else is drawn.** The candles end at the picture's minute, the last whole minute the page knows, and there the paths begin. On a running day one more candle stands after it, that of the minute still going on. A **path** is one drawn way of the index from that minute to the close, minute by minute. No path lies over the minutes that the market has already drawn, and no path is a forecast.

**The page never knows a later price.** A picture is made from the day up to its minute and from days before that day, and from nothing else. On a past day you see what really came by letting the clock run, or at once with the switch **The whole real day** in the tab Lines. That switch only draws the real day beside the paths; it never reaches them.

**The first price of every path is the market's.** The index starts at its real price, and every option at the price the option chain says at that minute.

## Starting

The first line of the page chooses the data:

- **Historical data** is a past day, **By the second** (the archive) or **By the minute** (FYERS' minute candles). Pick the underlying, the **Day** and the **Minute**, and press **Start**. Every start throws new dice, so the coloured lines differ from one start to the next while the cloud hardly changes; the page's address keeps the dice.
- **Live data** is the running day; see [below](#a-running-day). It opens by itself when the market does and shuts at the close.

A replay has the link **What if, from this minute**. The page's address holds the whole question, so the same link opens the same picture.

After the start the clock is yours: **Space** plays and stops, the arrow keys step a minute, and the speed goes from 1x to 60x. With every minute that ends a new picture is drawn from what was known then. When minutes go by faster than pictures can be drawn, the newest one is taken, and the line above the charts counts those left out.

### Why a day cannot be opened

| The page says | What it means |
| --- | --- |
| no rule made only from earlier days exists | the rule for the prices needs years of past days before it, and this day comes too soon |
| kept unseen until the tool has been tested on it | the day belongs to those that judge What if at the end; whoever looked at it before would spoil that test |
| its options expire in a way the tool does not price | the expiry of that day is not of the common kind |
| its files could not be read | the day's data is broken or not all there; tell an admin |
| held by the minute alone, held by the second alone | the day is there, but only with the other choice of data |

## An example

The prices in this example are made up. It is an expiry day, 10:00, and NIFTY stands at 25,000. The 25,000 call costs ₹82 and the put ₹78, so the **straddle**, the two together, costs ₹160.

Point at 13:00. The page says what the call would be worth then on three of the paths:

| On this line | The index at 13:00 | The call |
| --- | --- | --- |
| Upper extreme | 25,170 | ₹182 |
| Normal | 25,020 | ₹70 |
| Lower extreme | 24,840 | ₹10 |

**On the Normal line the index rose and the call lost.** The tab **Why** splits the ₹12: the 20 points of the index gave ₹12, three hours took ₹23, and calmer volatility took ₹1.

The tab **Time** says it beforehand. If the index stood at 25,000 again at 13:00, the straddle would be worth ₹114, so time alone takes ₹46 by then. Beside it stands the move that makes it good, in this example 135 points up or down.

Then let the clock run. The real candles go on through the cloud, and with every minute the cloud is drawn anew.

## What a chart shows

| In the chart | What it is |
| --- | --- |
| candles | the real market: hollow when the price rose in that time, filled when it fell |
| the cloud | all 2,000 paths, darker where more of them pass |
| two thin solid lines | the **edges**: at any minute 98 of 100 paths lie between them |
| thin dashed lines | where the middle half of the paths lies |
| **Normal** (white, dark on the light theme) | the one path that runs nearest the middle of all |
| **Upper extreme** (green), **Lower extreme** (red) | the one path that runs nearest the upper and the lower edge |
| a dashed line in a colour | the line you added |
| ten thin lines in ten colours | the paths [closest so far](#the-paths-closest-so-far) |
| a thin dashed line in the chart of the contract chosen in the tab Time | what the contract would be worth if nothing moved |

Point at any minute, and the figures of every chart, the chain and the other tabs show the same one. The crosshair itself stands only on the chart under the mouse, and on none while the mouse is on no chart.

**Every chart fits itself:** the whole day from left to right, with every price that is drawn, again with every new picture. Drag the chart or pull its price scale to look closer, and it stays where you put it. The button **Fit** in its head brings the whole day back.

**Green and red mean upper and lower, not good and bad.** A put is dear on the red line and cheap on the green one.

**An option's chart shows the same 2,000 paths.** Path 17 in the chart of a call is path 17 of the index, priced. So the lines of two charts belong together: the Normal line of a call is what the call is worth while the index takes its Normal line.

**The at-the-money straddle changes its strike along each path,** and so does the real day's. It is always the one whose strike is nearest to the level that the options' own prices give the index at the expiry, for there the call and the put cost about the same. With days left that level can stand most of a strike above the index, so this strike and the one the Chain marks can be neighbours. So its chart shows how the premium decays, and not what one straddle once bought or sold is worth. For that, add the chart of a straddle at a fixed strike. A dot under the real day marks a minute in which its own strike changed. After 15:00 on an expiry day it jumps with every such change, on real days as on the paths, so the paths closest so far end there in this chart.

**A chart of a volatility has no paths.** **Volatility** is how much movement the price of an option pays for. The prices of the options on the paths hold it already.

## The paths closest so far

The page holds one picture against the market: the first one, or the present one from the moment you press **Keep this picture** above the charts. It always says since when. After 15 minutes the ten of its paths that the market has stayed closest to show in the charts and in a table in the tab Lines, with their average gap in points. From the present minute on each of them goes on from the present price.

**That a path was close until now says nothing certain about the rest of the day.** The page writes it under the table. The ten show how the day could go on for paths that have moved like the market so far, and they part again from there.

## What time takes, and why an option can lose although the index went its way

The price of an option has two parts. One is what it would pay if it settled at once. The rest is paid for what can still happen until the expiry, its **time value**, and that part goes with the clock. An option gains only if the index moves further, in its direction, than time takes meanwhile. Volatility can turn it either way: when the market expects less movement than before, every option gets cheaper.

- **On the expiry day the clock weighs most.** All the time value that is left goes before the day ends, whatever the index does.
- **Several days before the expiry an hour takes little,** and a change of volatility can weigh more than the hour.
- **The further a strike is from the index,** the more its price hangs on volatility and the less on the clock.

The tab **Time** gives it for the option you choose, at any listed strike, as a straddle, a call or a put: what goes in the next 15 and 60 minutes, by 15:00 and by the expiry (on the day before, by today's close and by tomorrow's start too), if the index is then where it is now. Beside each stands the move, up or down, that makes it good: it gives the money back to whoever bought, and takes it from whoever sold. Parts of the day in which this did not fit real premiums are not shown, and the page says so.

**The Greeks** stand below: what the contract gains or loses for a small move, with time and with volatility. They are counted for the next hour, by how much the market usually moves in it. The Replay page counts by the wall clock, so its theta is another number.

## Can a peak come back

After a fast move an option can fall although the index has hardly come back: time has passed, and volatility has cooled. So the old price needs more than the old level of the index.

The block **The peak** in the tab Time says, for the contract you choose, its highest price since the move began, where the index stood then, where the premium went since, and where the index would have to stand **now** to see that price again. That level moves away with every minute. It stands as a thin line in the index's chart.

Look where that line lies in the cloud. If hardly any path gets there, hardly any of the past days behind the paths went that far from such an hour. That is no promise to a seller: after a fast move it can happen within minutes. Where the rule has not been held against real premiums after such a move, the page says so and names no level.

## The two sides

On the left stand one, two or four big charts, as the buttons above say. The index is always there. On the right a column with nine tabs scrolls by itself. The big charts take 70 of 100 of the width and the column 30. Drag the line between them to give either more room, and press it twice to go back to 70 to 30. The page remembers where you left it.

In the tab **Charts**, the plus below the last chart adds as many small charts as you like: a call, a put, a straddle, the at-the-money straddle, a volatility or India VIX. The arrows move a chart up and down, the swap button changes places with a big one, and the page remembers the list. A strike is remembered by its distance from the index, so that the list makes sense on another day.

The tab **Dictionary** says what the words of the page mean, tab by tab.

## Lines

The tab **Lines** holds a table with a column for each line and, for the minutes gone by, one for the real day: the close, the change, the lowest and highest, the largest hour, and the straddle's figures.

**Add a line** asks for one path of your choice:

- **an ordinary day:** one that falls clearly, falls a little, stays, rises a little or rises clearly;
- **a target:** the index at a level, or so many points above or below the present price, by a time you give;
- **a move by the close,** down or up by 3, 5 or 8 percent;
- **a named extreme day,** a day that is known for its move. It is one real day and not a likelihood.

The first is one of the 2,000. A target and a move bend the most fitting path so that it gets there. When hardly any path goes that way the page says "This one is pushed".

**Shown in the charts** switches the cloud, the day's first cloud as an outline, the edges as they were drawn 60 minutes before, the ten closest, the levels of the day before and the whole real day. **Draw again** throws new dice: 2,000 other paths from the same past days.

### If a share moves

Below stands a question on the five heaviest shares of NIFTY and on its banks: where does the index stand in an hour **if** this share falls or rises by so much? Give the percent and press **Show it.** The answer lies as thin lines in the chart of the index, with a sentence under the question. It goes off when you choose another share.

It is learned from past hours in which the share went that way, together with all that usually came along. So the answer is more than its weight alone; what that weight does by itself is said beside it. It does not foretell that the share will move.

- **It is open only at some minutes.** At the others the answer missed its test on past days, so nothing is asked there.
- **There is a largest move,** because larger ones came too seldom to test the answer on them.
- **It answers for the next hour and for the index alone.** What options would cost then has not been tested, so it is not shown.

## Chain

The option chain at the minute you point at, on a line you choose: each price with its price at the start. Press a price to add its chart.

- **The spread,** the gap between what a buyer pays and a seller gets, is left out at first. Choose it as measured, or 3 or 10 times as wide.
- On a running day the tab opens on **Real**, the market's own prices, moving every second. Point at an earlier minute in a chart and Real shows the prices of that minute, until the pointer leaves the chart.
- "Beyond the last strike that traded at the start" marks a price that rests on no trade.

## Why

- **Why the price moved:** the move of one contract split in rupees into the index, time, volatility, the **smile** (that strikes far from the index carry another volatility than near ones) and the gap between the future and the index. On a drawn line the parts add up to the paisa. On the real day one more part, "not explained", is what the rule does not know.
- **Priced in against what came:** the move that the options had priced for the rest of the day beside the one that came, on each line and on the real day.
- **The smile,** at the start and at the minute you point at.

## Days that turn

How many of the 2,000 paths fall hard and come back, or rise hard and fall back, beside how many past days did so from the same hour. Which of them comes is not foretold.

## Table

What an option is worth **if** the index stands at a level at a time. Each table is for one straddle, call or put. It goes along with the replay, minute by minute. On a running day it follows every price of the market, once a second. The plus buttons below add more tables.

- **Down the side** stand nine levels of the index, with their distance from now. The one nearest to the index has the accent's colour.
- **Across** go now, the next 15, 30, 60, 90 and 120 minutes, and the end, which is the settlement. On the day of the expiry there is none after 15:00, because the last half hour is already part of the settlement. **Now** counts the move as made in a quarter of an hour, since the index does not stand elsewhere at once. Where there is less room, some of the times are left out.
- **The colours** say less than now or more than now, and get deeper with the distance.
- **Press a cell** to see what its price is made of: what the option would pay with the index there ("worth now", for a later time "worth then"), and the time value on top. Below it stands how much of the change comes from the index's way, from time and from volatility: **Price now** and these three add up to the cell. In the column **now** no time has passed, so time has no part there. Last comes what one lot gains or loses. Charges and spread are left out.
- **A question mark** stands where the rule does not say what the option is worth. The reason stands below the table.

**Type a figure** into one of the four fields and it takes the place of the market's, while the others go on following it: where the index stands, what the option costs, the time, and the price you want to see again. If you type only a level or a time, our price rule says what the option costs there. It was measured up to 3 percent away and 135 minutes ahead; beyond that the page asks you for a price too. **Back to live** lets all of them follow again.

**The price to see** is the highest one since 9:30. A higher price of the first quarter of an hour is offered beside it, because the first minutes trade seldom.

**The table begins at the last trade** of the option, the same as **Price now**. If that trade cannot fit the other prices of the moment, it begins at our rule's price and says so.

Under **Choices** you set how far the levels lie apart, whether the cells show the worth, the change or rupees for one lot, and whether volatility goes as our rule expects or to a level of your own. The switch **Volatility** puts volatility across in place of time: from 0.8 to 2 times what it is, at this minute or later.

The table does not say how likely a level is. Which level a price would need at a time is not shown until that has been held against past days.

## A running day

Press **Live data** between the opening and the close of a session. The option chain moves with the market every second. **A picture is made once a minute,** when a whole minute has ended, and its paths begin there. Between two pictures the last candle of the index, India VIX, a straddle, a call or a put follows the newest price about once a second, and the paths stay where they are.

The line at the top says where the prices come from, the app's own line to the exchange or the recorder's file, and how old the last one is. If the line breaks, it says so with the reason, and the picture that stands is the last one that could be drawn; a new one is tried with every whole minute. A minute without a price stays missing and is never filled with the price before it. With too many missing, nothing is drawn.

There is no clock to move and no start to choose. **After the close the last picture stays as a snapshot.** Once the archive holds the day, the page says how many of its minutes are the same there, and a button opens its replay.

## Where the paths come from

Each path follows the index of one past day, from this minute to the close, move by move. Two things are changed before it is drawn:

- **Its size.** A lively past day is made smaller and a calm one larger, to the size that is expected today. India VIX, how lively today has been so far and the last days decide what is expected.
- **Its volatility.** How the options' volatility changes on the path follows a rule measured on past premiums, and what the rule cannot explain is taken from a second past day with as many days left to the expiry.

Past days whose India VIX was near today's are taken more often. No formula for chance is behind the paths: fast falls, quiet hours that end suddenly and lively first and last minutes are in the paths because they were in the days.

**The lines of two days can look alike.** Each of them is one past day, brought to the size of the day on the page, and the same past day can stand nearest to an edge on both.

**The dice are the same from minute to minute.** Path 17 keeps its past day while it can, so a new picture is the one before with a minute more known, and not 2,000 other paths.

## What it rests on

The tab **Basis** tells what stands behind the picture you see: the events of the day that are known, how many past days had as much time left, which tests have an outcome, what is to be known of each chart you have on the page, and, once there are some, notes laid down on this server about the tests. What is special about the day also stands as a small button above the charts. Press it to read the whole of it.

- **How many past days:** the index on the paths may come from any past day, one with a near India VIX more often. How the options' volatility moves by itself comes only from the days with as much time left to the expiry and a near India VIX, which are far fewer. Basis tells both numbers.
- **Few days:** few of those had as much time left and a near India VIX, so the edges of a premium may hang on one or two of them.
- **A start before 09:45:** how lively today is rests there on few minutes, so one quiet minute narrows the cloud more than it does later in the day, and one lively minute widens it more. India VIX counts from 09:30 on; until then the page takes the one of the evening before, because the first minutes of a day move it too much.
- **Budget day, RBI day, the count of an election:** the paths do not know what is announced. Look at the earlier ones that the tab lists.
- **The last hour of an expiry day:** nothing vouches for the prices drawn there.
- **The straddle's band:** on each day with 0 or 1 day left the server counts whether the straddle at the money at 09:45 stood inside its band of 90 of 100 paths an hour later. A band that is right holds it on about 18 of 20 such days. When it held on 13 or fewer of the last 20, a line above the charts begins with "Careful", on days with 0 or 1 day left. The bands may then be too narrow or too high just now; no price, path or band is changed by it. Basis tells the count, and how many days are counted while there are fewer than 20. Only days before the one on the screen count.

## How to judge it

- **One crossing is no fault.** Even with a perfect tool the real price crosses an edge at some moment on about 1 day in 7.
- **Judge it by the edges drawn earlier.** A cloud that is redrawn every minute always looks right. The switch for the edges as drawn 60 minutes before shows what the page said then.
- **Look at many days.** The tab Basis counts, day by day, how often the real close lay outside.
- **The edges rest on real days.** There are only as many different lines as past days, so far out a few days make the edge. What has never happened is not in it.

## What it can never say

- which way the market will go, or which path is the right one;
- a chance in percent. "98 of 100 paths" counts paths; whether real days keep to it is what the unseen days will judge;
- the chance of a crash, or of anything that the past days do not hold;
- what an announcement will do;
- that one option jumps while the index stands still;
- what you would have been filled at. The price is the middle one, between what a buyer pays and a seller gets;
- what to buy or sell.

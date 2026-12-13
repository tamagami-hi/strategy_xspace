# Round 5: the choices made and the questions left (2026-12-13)

Round 5 of the cloud branch `claude/strategy-space-work` built rows 14, 16, 29 to 35 of the board from [the answers](answers.md). Where the answers left a choice open, it is built as written below and waits for the operator's answer; none is decided in the records. They are numbered from row 175 so that the board can take them as they are.

## Not built yet

- Row 36 (E6 T5, ANA-39 Greek attribution) and row 37 (E5 T2 and the closes' docs) are the next round.
- Q122's later part, the previous session's last spot, waits on a route that serves it.
- Q142's build-log line, for `docs/records/buildlog.json`: "Seeded SPA and MCS values change for the same seed since the reality check no longer draws first (522feb3); stored reports keep their numbers (rule 9)."

## The fix round (F3, F9, F10, F14)

- **Q175.** F3: a 1m candle entry window is 60 s, the bar, where the answer's example read 15 s. Right?
- **Q176.** F9: risk/reward is computed in the UI from the payoff; the server's `risk_reward` field is left unread. Drop the field?
- **Q177.** F10: Total MTM covers the whole book, not only the included legs. Right?
- **Q178.** F14: the variance premium is unknown for most positions, since the IV at the entry second is rarely in the view. Should Rust write each position's ATM IV at entry? Is the smile's ATM IV acceptable meanwhile?

## Bars and settlement (BAR-8, SPEC-26, SIM-25, SIM-26)

- **Q179.** SIM-26: the view's slippage percentage stops at the floor on candle runs only. Should a per-second run's view stop at it too?
- **Q180.** SIM-25: a coarser run holds only its bars' closes, so a 5m run counts 6 of the 30 one-minute closes. Should it read the 1m file for settlement?
- **Q181.** BAR-8: a timeframe's own file that is thinner than the 1m candles is used as it is. Should a thin own file give way to built bars?
- **Q182.** SPEC-26: `bar()` on candles never warms up from the per-second archive, and a bar's `.volume` is refused (an ohlc run opens no volume). Right?
- **Q183.** A plain `spot > 0` entry never enters on candles, since SIM-19 waits for a bar that crosses. Right?

## Stocks on candles (row 14, SID-5 to SID-7)

- **Q184.** SID-5: the previous release reads a key's symbol as capital letters and digits, so a stock whose tradingsymbol is not (M&M, BAJAJ-AUTO) gets no option key, and its chain stays left out as `no_key`. How should those be keyed?
- **Q185.** BSE stock futures are read by a replay but not registered, so a run refuses them. Register them?
- **Q186.** Production has no `stock_option` lot sizes or charge rows and no OPTSTK import, so a stock option run is refused there with those reasons. Should the lot import and the charges seed take stock options?
- **Q187.** A stock strategy on candles runs at 1m only and refuses a VWAP and India VIX. Which timeframes and series should a stock take?
- **Q188.** A stock option leg is intraday only on candles. Hold it overnight like a future?
- **Q189.** A stock run's `candle_fills` file is empty; its fills are in `fills`. Write it?
- **Q190.** A per-second replay of a stock option strategy is not refused but has no data to show. Refuse it?
- **Q191.** SID-6: `registry_check` runs after each candle-root change, not once a day. Right?
- **Q192.** The golden fixtures for stock options need Python 3.14 and tickvault to be regenerated, which the cloud machine lacks. Regenerate them locally?

## The simulator page (row 34, PRJ-18, UI-18, UI-19)

- **Q193.** UI-19 unticked: the per-unit total adds each leg's per-unit figure, so legs of unequal quantity weigh alike in it. Right, or weight each leg by its quantity?
- **Q194.** UI-20 on the dark theme: the scale runs the other way, so the 89-bar line is the lightest, the strongest against the dark surface. Right?
- **Q195.** PRJ-18: an alert set with the value already past its level waits for the value to come back, so it fires only on a crossing. Right?
- **Q196.** Q143: a headline figure the view's `metrics.json` holds as null reads unknown, with no fallback to the worker's own sum. Right?

## The data choice (row 29, PRJ-17, UI-17)

- **Q197.** The hold-out form offers Minutes without asking the catalogue whether the hold-out's dates hold them, so a hold-out on minutes can be refused when it runs. Should the form ask the catalogue?
- **Q198.** Sweep setup and the hold-out form offer Seconds or Minutes, not Both. Should they offer Both?

## Hybrid (row 16, ENG-12)

- **Q199.** "The data choice sets the preference": the archive always wins on a day both hold, and no page offers hybrid. Should run setup offer hybrid as a choice, and should Minutes then win a day both hold?
- **Q200.** Expressions that remember earlier samples (indicators, crosses, VWAP, spike, bars, lookbacks, `candles()`) are refused in a hybrid run, since a per-second day and a candle day sample differently. How should they carry across a change of source?
- **Q201.** A stock strategy, a hybrid sweep, walk-forward and hold-out are refused. Build them?
- **Q202.** An archive day a per-second run would leave out (untrusted or unreadable) runs on candles where they hold it. Right?
- **Q203.** A hybrid run's fill model and delay apply to its per-second days; its candle days fill at the next bar's open with the candles' slippage. Right?
- **Q204.** No fixture puts a candle day next to an archive day, so the carry across a change of source is tested only over a gap of weeks. A new candle fixture next to 2026-10-19 needs Python 3.14 and tickvault. Make it locally?

## Event days (row 35, ANA-40)

- **Q205.** A day counts as covered when an event lists it, or when an admin span says the calendar lists that stretch in full; any other day is unknown. A position takes its entry day's events, and a day with two kinds counts in each. Right?
- **Q206.** The test stack's copy scripts do not copy `market_event_spans`, since older dumps lack it. Copy it?

## Journeys not run

The cloud machine cannot download Playwright's browser, so no journey ran here. Round 5 touches these: `look-setups`, `runSetup`, `sweepSetup`, `arriving`, `steady`, `steadyMade`, `traces`, `look-results`, `support`, `removal`, `roles`, `crawl`, `menu`, `readable`, `home`, `shell`, `readsOnce`, `simulator`, `admin`, `look-adminlook`, `listFill`, `charts`, `homeCalendar` and `replay` (`.spec.ts`).

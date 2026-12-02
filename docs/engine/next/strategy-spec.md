# The strategy builder's document: a plan

**Status: planned 2026-10-29 from the operator's decisions ENG-1, ENG-2, SPEC-1 to SPEC-4, SIM-3 and ANA-6 ([decisions.md](../decisions.md)); revised the same day for the second round (the builder is the only way to write a strategy; entry at a time or within a range; an intraday strategy's filters and its slippage percentage applied after the run) and after two readiness reviews (the data mode moved to the run, ENG-3; the expression grammar and the indicators written out). The field names, the evaluation order and the expression language are the planning agent's build choices. Corrected 2026-10-30 for the platform's PRJ-9: the underlying is any index or stock the catalogue lists, never one of a fixed list, and a strategy never names an exchange (§2, §9). Its parsing and its interpreter are built: A5 (2026-10-31, `ssp-core::spec`) for example A's features and a leg's simple momentum; B4 for BTST and positional holds, future and equity legs and `candle_close`; B5 (2026-11-04, [the engine's build log](../../records/buildlog.json) B5) for everything else, the "As built" paragraphs of §1, §4 to §9; D42 (2026-11-30) for the condition entry with sides (§3) and `straddle_vwap` (§8); D60 (2026-12-03) for a sides entry's `books`, each side its own book (§3). Not built: a run that reads `candles()` or a broker candle, since `ohlc` and `hybrid` runs wait for C1 (BAR-4). This plan stays in `next/` for C1.** The document is what the dashboard's builder edits, what the `spec` module of `ssp-core` validates and interprets, and what a run names by id and version. Its prior art is algo_engine's `risk_engine` (`~/PROJECTS/algo_engine/backend_engine/src/risk_engine/`: `config.rs`, `strike.rs`, `evaluator/`) and AlgoTest's builder; a coding agent checks a semantic this plan leaves terse against algo_engine's evaluator before inventing one. The worked examples are in [strategy-spec-examples.md](strategy-spec-examples.md) (§10).

## 1. What it is, and the order of evaluation

A strategy document is JSON: `snake_case` keys, enums tagged serde-style (`"type": "…"`), unknown fields refused. **Money is integer paise. A percentage is a number of percent** (`25` is 25%) with at most 7 decimal places, parsed from its decimal text (never through a binary float) and held in parts per billion of one (25% is 250,000,000; the simulator's §5), so every comparison is exact; more decimals are refused (`E_TYPE`). Times are `"HH:MM:SS"` IST; a duration is `"90s"`, `"5m"`, `"2h"`. The only rupee numbers anywhere are literals inside an expression string (§8), which a person writes and the parser turns into paise.

**Each second *t*** (each bar close in OHLC mode), for a strategy with an open day, the interpreter runs these steps in this order. Order matters: it makes a run deterministic and puts exits before entries.

1. **Fill** the orders decided at *t − 1* at the touch of *t* (the simulator's §4; SIM-1). Fills are applied in the order the orders were decided.
2. **Mark** every open position to *t* (its MTM).
3. **Leg risk** (§5), legs in document order: stop-loss, target, trailing updates, lock-and-trail, trail-to-breakeven. A breach queues an exit.
4. **Overall risk** (§6): MTM stop-loss, target, trailing, lock, daily limits. A breach queues an exit of every open leg. **Then `exit_conditions`** (§8): one true at any second with a leg open exits every open leg, with the fills' reason `signal` and the event `exit_condition`. It has no edge, unlike a condition entry.

   **A leg has at most one pending order** (the simulator's §4): once its exit is queued it is no longer open, so a later step in the same second (step 4, `square_off: complete`, step 7) skips it and no leg is exited twice.
5. **Re-entries and lazy legs** (§7) whose trigger happened at step 3 or 4 of an earlier second, and whose waiting condition holds at *t*.
6. **Entries** (§3, §7, §8): at `timing.entry`'s second or inside its range, momentum or breakout or condition satisfied; for a BTST or positional strategy, the day's filters passed (an intraday strategy's filters apply after the run, §3). **An entry fires only when its legs are flat:** a condition, momentum or breakout entry is not evaluated while any leg it opens is open or pending, so a strategy never pyramids; a condition entry with sides waits until every leg of the strategy is flat (§3).
7. **Time exits** (§3): `exit_time`, the session's end, the positional exit day.

Every order queued at steps 3 to 7 is decided at *t* and fills at *t + 1*. Nothing at *t* reads data after *t* (RULES.md rule 6; the simulator's §3). A leg that cannot be resolved (no strike satisfies its rule, its price is unknown at *t*) is not entered; an event records why (the simulator's §10).

**As built (the interpreter, `ssp-core::spec::strategy`, `entries` and `risk`).** `backtest::run` steps it at each captured second of the strategy's session, clamped to the exchange's session in force, after the fills (step 1) and the marks (step 2). A second at which a source the legs trade has no frame decides nothing. The expressions are read once at each such second, before step 3, so the steps of one second read one value of each. An `at_time`, momentum or overall-momentum entry resolves its legs once, at its first decision second: the `at` second, or the first captured second of the range. A condition resolves them at each rising edge, a breakout when it counts, and a re-entry or a lazy leg when it decides. The strike comes from the frame's own axis (`strike`). The leg needs its `selection_price` known (the LTP, or the mid of a known bid and ask), its id in the registry, its contract's lot size and, with momentum, its `check_on` price, which it notes there. Otherwise the event `unresolved_leg` names why, and `skip_day` enters no leg that day. An `at` second not captured is taken at the first captured second within 60 s (`entry_delayed`), else the day records `entry_missed`. A momentum leg enters at the first second of the range its price has moved by its amount from the noted one. Stops and targets compare the leg's `check_on` price (its LTP, or the touch its exit would trade at) with its entry fill exactly in parts per billion, a price at the level breaching it. Under `square_off: complete`, a leg's stop or target exits every leg and ends the day's re-entries and entries, as the overall stop does. A re-entry at cost waits until the leg is flat for the contract's price to come back to its first fill of the day, at most `max_count` times and never after `no_reentry_after`. The overall MTM is gross P&L on the `check_on` prices of every position, unknown when any is. The time exit is decided at the first captured second at or after `exit_time`, clamped to the session's last second; with none, at that second after the day's last frame, unfilled. No entry or re-entry is decided at or after it.

## 2. The top level

```json
{
  "schema_version": 1,
  "name": "NIFTY 09:20 short straddle",
  "description": "free text",
  "kind": "builder",
  "underlying": { "type": "index", "name": "NIFTY" },
  "session": { "start": "09:15:00", "end": "15:30:00" },
  "strategy_type": { "type": "intraday" },
  "capital": { "source": "run" },
  "selection_price": "ltp",
  "on_unresolved_leg": "skip_day",
  "parameters": {},
  "timing": {}, "filters": {}, "legs": [], "lazy_legs": [],
  "leg_settings": {}, "overall_risk": {}, "overall_reentry": null,
  "entry": {}, "exit_conditions": [],
  "slippage": { "pct_of_premium": null }
}
```

| Field | Values | Meaning |
| --- | --- | --- |
| `schema_version` | `1` | The document format. A later release still reads 1 (RULES.md rule 9). |
| (no server fields) | | The document holds only what the user writes. The strategy's id (a UUID), its version and its owner live in the `strategies` and `strategy_versions` rows ([data-model](../../plans/next/data-model.md)) and travel beside the document in the API, never inside it; every save makes a new version and a run names the id and the version (SPEC-3). A copy to another user (the platform's ACC-5) is a new strategy whose first version holds the same document, so nothing in it names the old owner. A document that carries `id`, `version` or `owner` is refused (`E_UNKNOWN_FIELD`). |
| `underlying` | `{"type":"index","name":"NIFTY"}` or `{"type":"stock","symbol":"M&M"}` | One underlying per strategy in v1. **What can be named comes from the data** (the platform's PRJ-9): an index is any name the catalogue lists as an index (`GET /api/v1/market/underlyings`, [http-api](../../plans/next/http-api.md) §8), its folder's name under tickvault's `INDICES/`, verbatim: today `NIFTY`, `BANKNIFTY`, `FINNIFTY`, `MIDCPNIFTY`, `SENSEX` and `BANKEX`. A stock's symbol is tickvault's `tradingsymbol` verbatim, as the catalogue lists it from B3. **A strategy never names an exchange:** there is no such field, and the underlying's exchange, and with it its keys, charges, sessions and holidays, comes from the exchange classifier ([architecture](../../plans/next/architecture.md) §2). **A new index tickvault starts saving** appears in the catalogue the day its folder does, as `unclassified` until a release adds its classifier row; its days are then registered, and it can be backtested once the admin has entered its lot sizes (charges and sessions are already per exchange). Validation checks the name against the catalogue (§9). |
| (no data mode) | | **The data mode is the run's** (ENG-3): `data_mode` (`per_second`, `ohlc`, `hybrid`) and `bar_timeframe` (`null`, or `1m`, `3m`, `5m`, `10m`, `15m`, `30m`, `60m`, `1d`) are run fields ([simulator](simulator.md) §2). The `spec` module derives the series a document uses (its expressions' `bar()` and `candles()`, a `check_on` on candle close, a breakout's source) and shows them in the builder; a run whose mode does not fit them is refused when it is created (`E_SERIES_FOR_MODE`, `E_BAR_TIMEFRAME`). |
| `session` | two times | The strategy's own window inside the day's grid (REP-2). Nothing is decided outside it. |
| `strategy_type` | `{"type":"intraday"}`, `{"type":"btst","exit_next_day_at":"09:20:00"}`, `{"type":"positional","entry_dte":4,"exit_dte":0,"exit_at":"15:15:00"}` | Intraday squares off by `timing.exit_time`; BTST holds to the next trading day's `exit_next_day_at`; positional enters on the day whose DTE is `entry_dte` and exits on the day whose DTE is `exit_dte`. DTE counts calendar days (ENG-9), so a DTE that falls on a weekend or a holiday matches no session: the strategy does not enter in that cycle (or, for `exit_dte`, exits on the last session before it), and the editor warns `W_DTE_NO_SESSION` when the usual expiry weekday makes it so. See the simulator's §2 for the one-expiry limit. |
| `capital` | `{"source":"run"}` | The capital is a figure entered for each run, stated beside every ratio (ANA-7). v1 accepts only `"run"`; return on margin is a later feature. |
| `selection_price` | `"ltp"`, `"mid"` | Which price the premium rules of §4 read, and the price every leg needs known to resolve. A delta rule reads the delta, priced from mids whatever this says (the simulator's §8). No default: the editor pre-selects LTP visibly. |
| `on_unresolved_leg` | `"skip_day"`, `"skip_leg"` | When a leg cannot be resolved at entry: skip the whole strategy for the day, or enter the others. |
| `ruin_level` | absent, `null`, or a fraction of the capital above 0 and at most 1 (`0.5` is half the capital; a number or `{"param"}`) | ANA-8: the level the risk of ruin is measured against. It is the strategy's own, since a stop-loss changes what a level means, and it changes no decision in a run. There is no fixed 50%: with none set the level is equity reaching zero. Outside the range is `E_TYPE` at `/ruin_level`. A document saved before it still reads. It sits at the top level of the document, so `strategy_versions.spec` carries it as `ruin_level`, and every result names the level it used. |
| `slippage.pct_of_premium` | `null` or a percentage ≥ 0 (at most 7 decimal places, §1) | SIM-3: the strategy's own slippage, a percentage of the premium of the leg traded (a sale books that much less, a purchase that much more). It is not part of the simulation: it is the base view's `slippage_pct_ppb`, applied after the run to the stored fills and changeable there without a rerun (ANA-6; the simulator's §5). `null` shows it as unset in the result; it is never read as 0 silently. |

**Parameters and sweeps.** Any number in the document may instead be `{"param": "name"}`, resolved from `parameters`:

```json
"parameters": {
  "sl_pct":     { "value": 25, "sweep": { "from": 15, "to": 40, "step": 5 } },
  "entry_time": { "value": "09:20:00", "sweep": { "values": ["09:20:00", "09:30:00", "09:45:00"] } }
}
```

used as `"timing": { "entry": { "at": { "param": "entry_time" } }, … }`.

A plain run uses `value`. A parameter's sweep values are either `values` (a list) or `from`, `to` and `step`: `from`, `from + step`, … up to the last value ≤ `to`, computed exactly from the decimal text. **A sweep names only declared parameters** (the analytics plan §4): `kind: "grid"` takes the Cartesian product of the named parameters' sweep values (the others at their `value`); `kind: "random"` draws `samples` distinct combinations from that product with `seed`, each parameter uniform over its declared values, and is refused when `samples` exceeds the product's size. Each combination is a trial: a `runs` row of `kind = 'trial'`, run inside the sweep job and recorded under VAL-1. A parameter may hold a number, a percentage, a time, a duration or one of a field's enum values, written where the field's own value would be (`"action": { "param": "side" }`, `"selection": { "param": "strike" }`); its type is checked against every place it is used (§9). Two things stay literal, for reasons of their own: a `type` tag, which picks a shape and the keys that go with it rather than a value, and the `filters`, which for an intraday strategy are adjustments and are not swept (ANA-6).

## 3. Timing and filters

```json
"timing": {
  "entry": { "at": "09:20:00" },
  "exit_time": "15:15:00",
  "no_reentry_after": "14:45:00"
},
"filters": {
  "dte":            [0, 1, 2],
  "weekdays":       ["mon", "tue", "wed", "thu", "fri"],
  "vix":            { "op": "above", "value_x100": 1500, "at": "entry" },
  "regimes":        { "vix_bucket": ["low", "mid"] },
  "excluded_dates": ["2026-08-15"]
}
```

**Timing** (SPEC-4: set per strategy in the builder):

| Field | Values | Meaning |
| --- | --- | --- |
| `entry` | `{"at":"09:20:00"}` or `{"between":["09:20:00","10:30:00"]}` | **At an exact time:** the entry is decided at that second; if that second was not captured for the sources the legs need, at the first captured second after it **within 60 seconds** (a build constant, `ENTRY_AT_MAX_DELAY`), with the delay recorded on the day; with none in that minute the day records `entry_missed` and does not enter (rule 5: nothing is decided on an old frame). **Within a range:** the entry is decided at the first captured second in the range at which the strategy's entry conditions hold (§7, §8; for a condition, its rising edge, below); if they never hold in the range, the strategy does not enter that day. The range's end is the last second a first entry may be decided. |
| `exit_time` | a time, or `null` | For an intraday strategy, required: every open leg's exit is decided at this second (step 7), the square-off. For a BTST or positional strategy, `null`: its legs are held overnight and exit at `strategy_type`'s `exit_next_day_at` or `exit_at` on the exit day (`E_TIME_ORDER` otherwise). |
| `no_reentry_after` | a time or `null` | Stops re-entries and lazy legs (§7); `null` lets them run to `exit_time`. |

An entry that waits for something (a leg's `momentum`, overall momentum, a range breakout, a condition) needs a range: with `at` it would have one second to happen in, so it is refused (`E_ENTRY_WINDOW`, §9). `{"type":"at_time"}` works with either form.

**Filters** have the same shape as an adjustment's settings (ANA-6; the simulator's §10), and **for an intraday strategy they are applied after the run**: the run trades every day its other rules allow, stores each day's values at its entry, and the strategy's `filters` become the run's base view, which the user can change on the result without running the test again. A BTST or positional strategy evaluates them inside the run, at the day's start or its entry second, because its open position changes what a later day does; changing them there means a new run.

| Filter | Values | Keeps a day when |
| --- | --- | --- |
| `dte` | a list of DTEs (0–40), or `null` | its DTE is in the list. DTE is the day's chain's expiry date minus the date in calendar days, 0 on expiry day (ENG-9, the simulator's §2); a strategy with no chain takes the nearest expiry in that day's matrix file, whichever legs it holds (ENG-10). **On an equity-only strategy** the filter cannot apply: it saves with `W_DTE_NO_EXPIRY`, a run is refused with that warning until its caller accepts it, and a run that continues goes without the filter and says so (SPEC-6). DTE 0 to 6 is the operator's day-wise filter (ANA-1); the editor offers "0–6" and "expiry day only" as shortcuts that write the list. |
| `weekdays` | `mon` … `fri`, or `null` | its weekday is listed. |
| `vix` | `op`: `"above"` or `"below"`; `value_x100` (India VIX × 100, as the archive stores it); `at`: `"entry"` or `"day_open"`; `origin`: `null` (NIFTY's chain file, VIX's canonical source) or another index's name (the market data library's name for choosing a source); or `null` | India VIX at the day's first entry second (`entry`), or at the first captured second at or after the session's open in force (`day_open`, never a pre-open frame), is greater than the value (`above`) or lower than it (`below`). A day exactly at the value, or with VIX unknown at that point, is not kept (rule 5). VIX comes from NIFTY's chain file of the day; on a day without one it is unknown, unless `origin` names another chain file to read it from (the simulator's §2). |
| `regimes` | a map from a rule regime (`"vix_bucket"`, `"realised_vol_tercile"`, `"trend"`) to the labels kept, or `null` | its label at the day's first entry second is listed. Each regime's inputs, windows, minimum history and label boundaries are defined in the analytics plan §6; every label uses only data before that second, read from the underlying's market table. A day with no label (too few earlier sessions, or no market rows) is not kept (rule 5). Smoothed regime probabilities never feed a filter. |
| `excluded_dates` | dates, or `null` | it is not listed: the operator's own event days (a Budget day, an RBI policy day). |

A day a filter removes is counted under that filter's name, so the result shows how many days each filter removed. The filters known at the day's start (`dte`, `weekdays`, `excluded_dates`, `vix` at `day_open`) remove the day before it trades; the filters known at the entry (`vix` at `entry`, `regimes`) are evaluated once, at the day's first entry decision, and a day whose first entry fails stands aside for the rest of the day; a day with no entry stays `no_trade`. A removed day is `filtered` and counts as a flat day, after the run and inside it alike (the simulator's §10).

**The entry** is exactly one of: `{"type":"at_time"}` (every leg at `timing.entry`, or as its own `momentum` allows), `{"type":"overall_momentum",…}` and `{"type":"range_breakout",…}` (§7), `{"type":"condition","expr":"…","max_entries":3}` (§8), or a condition entry with sides, `{"type":"condition_sides",…}` (below). A condition entry fires on its **rising edge**: when the expression becomes *true* after a second at which it was not (unknown counts as not true), so a level that stays true does not re-enter after every exit. The expression is read from the day's first second, and the range says only when an edge may enter: a level already true before the range enters after it has fallen and risen again, and at the day's first second, with no second before it, a level true there has risen. A level beside a bar series moves only when its bars close (§8). It enters only while its legs are flat (§1, step 6), and `max_entries`, a whole number from 1 or a parameter, caps a day's entries.

**A condition entry with sides** (D42: one strategy that sells a put credit or a call credit, chosen by the spot's direction) is `{"type":"condition_sides","max_entries":2,"sides":[{"expr":"…","open":["pe_short","pe_hedge"]},{"expr":"…","open":["ce_short","ce_hedge"]}]}`. Each side's expression enters on its own rising edge, exactly as a condition's does (unknown counts as not true, only inside `timing.entry`'s range, an edge met while a leg is open is spent), and opens only that side's legs, resolved at the edge. It enters only while every leg of the strategy, lazy legs included, is flat. When two sides rise in the same second, the first listed that may enter does (every leg flat, no leg outside it waiting to re-enter or open), and the others' edges are spent. `max_entries` counts the entries of every side together. Every leg of `legs` is opened by exactly one side, and a side names only legs of `legs` (a lazy leg still opens on another leg's stop or target). Leg risk, re-entry, overall risk and `exit_conditions` act on whichever legs are open, as for the legs a condition opens; an `overall_reentry` re-enters the side that entered last (§6).

**As built (D42, `spec::conditions`).** Each side's expression is one entry condition of `spec::expressions`, stepped every second; the second's rising sides are tried in the listed order and the first that may enter does (review-52). An entry, with sides or a plain condition, clears a re-entry still waiting on each leg it opens, so a stale `re_cost` never opens that contract a second time; a run that never meets the case writes the same bytes as before (5 runs, 55 files). A leg named by no side is `E_LEG_NO_SIDE` at `/legs/<n>`; a leg a second time, by another side or the same one, is `E_LEG_TWO_SIDES` at that name; an id that is no leg of `legs`, a lazy leg's included, is `E_LEG_ID`; an empty `sides` or `open` is `E_TYPE`. A side does not enter while a leg outside it (another side's leg or a lazy leg) is armed to re-enter or to open: its rising edge is spent, as Q-77's meanwhile reads; a side whose own leg waits still enters on its own rise. The side that entered last is kept across a held day, so a BTST or positional overall re-entry re-enters it. **The previous release** (rule 9) reads such a document's row as JSON and refuses to validate or run it, `E_TYPE` at `/entry/type` ("condition_sides is not one of at_time, overall_momentum, range_breakout, condition"); its builder opens it as an entry at a time, so a version saved there from it is another strategy. Every other document, version, run and result reads as before, and nothing stored changed shape.

**Each side its own book** (D60, SPEC-17: the spike put and, after it, its call, saved as one strategy) is `"books": "per_side"` on the sides entry; `"shared"`, the default, is everything above, so a document without `books` runs as it always did. With `per_side`:
1. **Each side's entry starts a new overall cycle.** The overall stop, target, trailing, lock and hybrid stop judge the MTM of that side's book from its entry, and `premium_pct` reads that book's first fills; `daily_limits` keep reading the day's whole MTM.
2. **An overall stop or target ends only that side's book.** Its legs are squared off and that side enters no more that day (Q-85 asks whether it may), but another side may still enter while `max_entries` allows. A daily limit, a `complete` square-off and a `skip_day` still end the day.
3. **The hand-over loses no second.** A side may enter in the second another side's legs are queued to close (an exit condition, a leg's stop or target, an overall exit), and both fill at the next touch as usual. A side's own legs must be flat: an edge met while they close is spent.
4. **A side may carry its own `max_entries` and `exit_conditions`.** A side's `max_entries` caps that side alone, beside the strategy's, which still counts every side. A side's `exit_conditions` act only while that side's legs are open and close only them; the strategy's `exit_conditions` close every open leg. Either key on a side under a shared book is `E_PER_SIDE_ONLY` at its path.

```json
"entry": { "type": "condition_sides", "max_entries": 2, "books": "per_side", "sides": [
  { "expr": "<put entry>", "open": ["pe_short", "pe_hedge"], "max_entries": 1,
    "exit_conditions": [{ "expr": "<straddle ladder crossing>", "exit": "all" }] },
  { "expr": "<call entry>", "open": ["ce_short", "ce_hedge"], "max_entries": 1 } ] }
```

**As built (D60, `spec::books`).** A book is the positions opened after its side's entry: its first fill id is kept at the entry, so a book's MTM is the realised P&L of the trades whose entry fill came after that id plus those positions' open P&L, and the legs of the side it took over from, closing at the next touch, never enter it. That is how the decision's "the MTM from the realised P&L at that entry" reads at a hand-over, where the other side's exit fills a second after the entry: as its accept lines say, the call's stop reads only the call. A lazy leg opened by a book's leg is in that book. The daily limits are judged on the day's MTM at every second, whatever a book's stop, target or trail did that second and whether or not a book is open, and once one is reached no side enters and no armed re-entry reopens the day. An `overall_reentry` re-enters the book it stopped, from that book's realised P&L, and reopens its side; while it is armed no other side enters (Q-77's meanwhile). A side whose legs all fail to resolve under `skip_leg` counts its entry, as a shared book does, but starts no book and leaves the side that entered last as it was. A leg counts as closing for the hand-over only while its close can still fill before the session's close. The replay draws the book's base, stop and target on the day's MTM, worked out at each second from that second's judgement or else from the book's realised P&L and the other legs' open P&L, so each side's cycle sits where its own MTM is zero; a side's exit lines are live only while its legs are open; and an edge spent because the side's book was ended reads `book_ended`. A side's exit conditions are numbered after the strategy's, side by side, in the `exit_condition` event's `index` and the replay's `exit:<n>` lines. The previous release reads a `per_side` document as JSON and refuses it, `E_UNKNOWN_FIELD` at `/entry/books`; every other document reads as before, and nothing stored changed shape.

## 4. Legs and strike selection

```json
"legs": [
  {
    "id": "ce_short",
    "instrument": { "type": "option", "side": "CE" },
    "action": "sell",
    "lots": 1,
    "strike": { "type": "strike_type", "selection": "ATM" },
    "risk": {},
    "reentry": null,
    "momentum": null,
    "on_stop_loss": { "open_lazy": [] },
    "on_target": { "open_lazy": [] }
  }
]
```

**Instruments.** `{"type":"option","side":"CE"|"PE"}` for the underlying index's chain; `{"type":"future","slot":"current"|"mid"|"far"}` for an index future (from `INDICES_FnO`, which starts 2026-08-10) or a stock future (from `STOCKS`); `{"type":"equity"}` for a stock's cash leg. **Stock options do not exist in the archive** (the `STOCKS` file holds spot and futures only), so a stock strategy has no option legs (§11), and an index has no equity leg (`E_TYPE`). `lots` is an integer ≥ 1; the quantity is `lots × lot size`, the lot size from the admin table by the contract's expiry, an equity's by the day (SIM-4, SIM-8; the simulator's §6).

**Strike rules.** Every one of algo_engine's `StrikeCriteria` variants is kept, with its fields; the side comes from the leg's `instrument.side` (algo_engine repeated it as `option_type` in each variant). Two are added (SPEC-1).

| `type` | algo_engine variant | Fields | Resolves to |
| --- | --- | --- | --- |
| `strike_type` | `StrikeType { selection, option_type }` | `selection`: `"ATM"`, `"ITM1"`…`"ITM20"`, `"OTM1"`…`"OTM20"` | ATM is the listed strike nearest the spot at *t* (a tie takes the lower strike); ITM*n*/OTM*n* are *n* **listed strikes** away on the frame's own axis, ITM below ATM for a CE and above it for a PE. algo_engine's hard-coded strike steps per underlying (`risk_engine/strike/relative.rs`) are **not** adopted: the axis says which strikes exist (rule 7). |
| `premium_range` | `PremiumRange { lower, upper, option_type }` | `lower_paise`, `upper_paise` | Among strikes whose price lies in the range, the one nearest ATM. |
| `closest_premium` | `ClosestPremium { target, option_type }` | `target_paise` | The strike whose price is nearest the target; a tie takes the one nearer ATM. |
| `premium_gte` | `PremiumGte { threshold, option_type }` | `threshold_paise` | The farthest-OTM strike whose price is ≥ the threshold. |
| `premium_lte` | `PremiumLte { threshold, option_type }` | `threshold_paise` | The nearest-ATM strike whose price is ≤ the threshold. |
| `straddle_width` | `StraddleWidth { multiplier, direction, option_type }` | `multiplier` (number), `direction`: `"up"`, `"down"` | ATM ± multiplier × (ATM CE + ATM PE price), rounded to the nearest listed strike. |
| `closest_delta` | `ClosestDelta { target, option_type }` | `target` (e.g. `0.25`; a PE's delta is compared as its absolute value) | The strike whose delta (the simulator's §8) is nearest the target. |
| `delta_range` | `DeltaRange { lower, upper, option_type }` | `lower`, `upper` | Among strikes whose absolute delta lies in the range, the one nearest the range's middle. |
| `exact_strike` | added | `strike_paise` | That strike, if the day's chain lists it at *t*. |
| `chain_pick` | added | `mode`: `"offset"` with `steps` (signed, from ATM), or `"exact"` with `strike_paise`; `picked_on`: the date and second the user clicked | A call or put clicked on the chain panel of a replay. The user chooses whether the click means "this many strikes from ATM" (portable to every day) or "this exact strike". `picked_on` is provenance only. |

**Every rule reads the frame's own strike axis at *t*** (RULES.md rule 5): never a position in another frame. A rule that finds no strike in the day's ATM ± 50 window, or needs a price or a delta that is unknown at *t* (bid 0, IV undefined), leaves the leg unresolved (§1). Prices are read at `selection_price`.

**As built (B5, `spec::strike`).** "Nearest ATM" is the strike's distance in paise, a tie taking the lower strike. The premium rules that need ATM refuse a frame with no spot (`no_spot`); `premium_gte` needs none. A strike with no known price or delta is left out of the rule. `straddle_width` compares exactly, and a target beyond the axis is `no_strike`, not the axis's edge. `chain_pick`'s `steps` count up the axis, whatever the side, and `picked_on` is `YYYY-MM-DDTHH:MM:SS`. Where algo_engine picks otherwise (`premium_range` nearest its middle, `premium_gte` and `premium_lte` nearest the threshold), this plan's rule is built. The `unresolved_leg` event names one of `no_spot`, `no_strike`, `strike_not_listed`, `price_unknown`, `no_security_id`, `lot_size_unknown`, `too_many_lots`, `no_risk_free_rate`, `delta_unknown` or `level_unknown`.

## 5. Leg risk

```json
"risk": {
  "stop_loss":  { "type": "pct", "value": { "param": "sl_pct" } },
  "target":     { "type": "points", "value_paise": 4000 },
  "trailing":   { "x": { "type": "pct", "value": 10 }, "y": { "type": "pct", "value": 5 } },
  "timed_trailing": { "start_after": "30m" },
  "lock_and_trail": { "lock_at_paise": 2000, "lock_profit_paise": 500, "trail_every_paise": 1000, "trail_by_paise": 500 },
  "check_on": { "type": "ltp" }
},
"leg_settings": {
  "square_off": "partial",
  "trail_to_breakeven": { "mode": "all_legs" }
}
```

| Field | Types | Meaning |
| --- | --- | --- |
| `stop_loss`, `target` | `{"type":"pct","value"}` (of the entry price); `{"type":"points","value_paise"}`; `{"type":"premium","level_paise"}` (an absolute price level); `{"type":"expr_at_entry","expr","as":"points"}` (a distance computed once, at the entry decision, from an expression: an ATR stop) | For a sold leg the stop is above the entry and the target below; for a bought leg the reverse. The entry price is the leg's fill price (SIM-1). |
| `trailing` | `x`, `y`, each `pct` (of the leg's entry fill price) or `points` (paise) | **In whole steps:** with *m* the leg's best favourable move from its entry fill so far (on its `check_on` price), the stop is the initial stop moved by ⌊*m* / X⌋ × Y in the leg's favour, re-evaluated each second at step 3. Never loosens: the step count is the highest reached. |
| `timed_trailing` | `start_after` | Trailing starts only this long after entry (algo_engine's `TimedTrailing`). |
| `lock_and_trail` | four amounts in paise | When the leg's profit reaches `lock_at`, the stop moves to lock `lock_profit`; then for every further `trail_every`, it moves `trail_by`. |
| `check_on` | `{"type":"ltp"}`, `{"type":"touch"}` (the price the exit would trade at: the ask for a sold leg, the bid for a bought one) or `{"type":"candle_close","timeframe":"1m"}` | When a breach counts (§7, last paragraph). |
| `leg_settings.square_off` | `"partial"`, `"complete"` | A leg's stop exits that leg only, or every leg (algo_engine's `square_off_mode`). |
| `leg_settings.trail_to_breakeven` | `null`, `{"mode":"all_legs"}`, `{"mode":"sl_legs_only"}` | When one leg's stop is hit, the other open legs' stops move to their entry fill prices; `sl_legs_only` moves only legs that have a stop. The move takes effect at once: legs later in document order are checked against it in the same second, legs earlier in order from the next second. |

A breach is judged on the leg's own price at `check_on`; the exit fills at the next second's touch like any order (SIM-1), so a stop can fill worse than its level. The slippage of §5 of the simulator reports how much.

**As built (B5, `spec::guard` and `spec::levels`).** A leg's stop is state, reset by each new entry fill. Each price at step 3 is judged in this order: the stop, the target, then the updates, so a stop moved this second counts from the next, and a stop only ever tightens. Every level is compared exactly in parts per billion of a paisa. A lock's four amounts are per-unit price paise, as points are. `timed_trailing` delays the step count and the lock, while the best move is kept from the entry; a lock needs no `stop_loss`, and trailing does. An exit on a moved stop has the reason `trail` and counts as the leg's stop for its re-entry and for breakeven. `sl_legs_only` means any stop in force, a lock's included, and breakeven never loosens a tighter stop. **`expr_at_entry`** steps its expression every second with the conditions, so its indicators are warm, and fixes its value once, at the leg's entry decision: the expression's number is paise, rounded to the nearest paisa, and a re-entry fixes it again at its own decision. Unknown or not above 0 at that decision, the leg is unresolved (`level_unknown`), and `on_unresolved_leg` decides; on a re-entry or a lazy leg it is left out alone.

## 6. Overall (MTM) risk

```json
"overall_risk": {
  "stop_loss":  { "type": "mtm", "value_paise": -500000 },
  "target":     { "type": "premium_pct", "value": 60 },
  "trailing":   { "x_paise": 100000, "y_paise": 50000 },
  "lock_and_trail": { "lock_at_paise": 300000, "lock_profit_paise": 100000, "trail_every_paise": 50000, "trail_by_paise": 25000 },
  "daily_limits": { "max_loss_paise": 800000, "max_profit_paise": null },
  "hybrid_stop_loss": null,
  "check_on": { "type": "ltp" }
},
"overall_reentry": { "on": "stop_loss", "type": "re_asap", "max_count": 1 }
```

The strategy's MTM is the sum of every leg's realised and unrealised P&L for the day (since entry, for BTST and positional). `stop_loss` and `target` take `{"type":"mtm","value_paise"}` or `{"type":"premium_pct","value"}` (a percentage of the combined premium at entry). `trailing` and `lock_and_trail` work as in §5 on the MTM. `daily_limits` stop all new entries and exit everything when reached (algo_engine's `DailyLimitsConfig`). `hybrid_stop_loss` is a stop on the combined premium, and how it behaves is the strategy's choice (SPEC-7): `{"mode","activation_decay_percent","base_sl","hard_sl","scaling_factor","trail_down_with_profit","trail_distance_paise"}`, levels in paise of the open legs' combined premium (|sold − bought| × quantity), judged at step 4 against that premium at *t*. **`mode: "protect_profit"`** holds `base_sl` until the premium has fallen by `activation_decay_percent` from its entry value, then `hard_sl`, latched. **`mode: "cut_loss"`** is algo_engine's: `hard_sl` holds from the start, and while the premium stands at least `activation_decay_percent` above its entry value, a second stop of `base_sl` − (rise − activation) × `scaling_factor` applies, the rise and the activation in percentage points and `scaling_factor` in paise of premium per point, compared exactly. **Trailing is optional in either mode:** with `trail_down_with_profit: true` a further stop stands `trail_distance_paise` above the lowest premium seen, moving from the next second. Nothing has a built-in value: `cut_loss` without `scaling_factor`, or trailing without `trail_distance_paise`, is `E_TYPE` at the missing key. `overall_reentry` re-enters the whole strategy after an overall exit, with §7's types. **After an overall exit, no leg re-entry and no lazy leg fires** for the rest of the day; only `overall_reentry` can re-enter.

**As built (B5, `spec::overall`).** Each second at step 4 is judged in this order: the stops, the target, then the updates, so a stop moved this second counts from the next. Nothing fires until a leg has filled. `premium_pct`'s combined premium is |sold − bought| × quantity of each leg's first fill. `trailing` is §5's whole steps and needs a `stop_loss`; a lock does not. `daily_limits` read the day's whole MTM, and exit as well as block. There is no fill reason of its own: stops, moved stops, the hybrid stop and `max_loss` fill as `overall_sl`, the target and `max_profit` as `target`, and the event names the rule (`overall_stop`, `overall_trail`, `overall_target`, `hybrid_stop`, `daily_limit`). `overall_reentry` needs an `overall_risk` (`E_TYPE`). It arms every leg of `legs` with its type (a condition entry with sides only the legs of the side that entered last, D42, and with `per_side` books the MTM restarts from that book's realised P&L, D60; Q-78 asks whether a range breakout should arm only the legs its breakout opened), so `re_cost` brings each back on its own contract, and the stop, target, trail and lock restart at the re-entry. A daily limit and a `complete` square-off are not re-entered.

## 7. Re-entry, momentum, lazy legs and range breakouts

**Re-entry** of a leg after its stop-loss or target: `"reentry": {"on":"stop_loss"|"target"|"both","type":…,"max_count":2}`, never after `no_reentry_after`.

| `type` | Waits for | Then |
| --- | --- | --- |
| `re_asap` | nothing | Re-resolves the strike by the leg's rule and enters at the next second. |
| `re_asap_reverse` | nothing | The same, with the opposite action. |
| `re_cost` | the same contract's price, on the leg's `check_on` price, to come back to the fill price of the leg's **first** entry of the day: at or below it for a sold leg, at or above it for a bought one (an unknown price never counts) | Re-enters that same contract. |
| `re_cost_reverse` | the same | Enters that contract with the opposite action. |
| `re_momentum` | the leg's `momentum` condition, measured afresh | Re-resolves the strike, waits for momentum, enters. Without a `momentum` on the leg it behaves as `re_asap` (AlgoTest's rule). |
| `re_momentum_reverse` | the same | With the opposite action. |

**Simple momentum** on a leg: `"momentum": {"type":"pct_up"|"pct_down"|"points_up"|"points_down","value":…}`. At the start of `timing.entry`'s range the strike is resolved and its price noted; the leg enters when its price has moved that much from the noted price, before the range ends. **Overall momentum**: `"entry": {"type":"overall_momentum","on":"combined_premium","move":"points_down","value_paise":2000}` enters every leg when the combined premium of all legs moves that much.

**Lazy legs** are defined in `lazy_legs` (same shape as `legs`) and are not entered at the start. A leg's `on_stop_loss.open_lazy` or `on_target.open_lazy` names the lazy legs its event opens, each resolved at the next captured second (§1, step 5); one with a `momentum` then waits for it, and one already open or pending is left as it is. Lazy legs count toward the ten legs, and an id is unique across both lists.

**As built (B5, `spec::reentry`).** A reversed re-entry takes the opposite of the leg's own action every time, and a position is judged by its own side, so a reversed stop turns with it. `re_momentum` notes its price at the first flat second and waits under `no_reentry_after`, not the entry range. A re-entry that cannot resolve is given up with one `unresolved_leg`, never `skip_day`.

**Range breakout**: `"entry": {"type":"range_breakout", …}`

```json
{ "type": "range_breakout", "kind": "intraday", "source": "spot",
  "range_start": "09:15:00", "range_end": "09:30:00",
  "breakout": "either", "buffer": { "type": "points", "value_paise": 500 },
  "on_high": { "open": ["ce_long"] }, "on_low": { "open": ["pe_long"] },
  "stop_loss_at_range": "opposite_end", "check_on": { "type": "ltp" } }
```

The range is the high and low of `source` over the captured seconds in **[`range_start`, `range_end`)**, the start inclusive and the end exclusive; it becomes known at the first captured second at or after `range_end` (rule 6). `source` is `"spot"`, `{"future":"current"|"mid"|"far"}`, or `{"leg":"<id>"}` (that leg's contract, resolved by its strike rule at `range_start`'s second and followed by its LTP). `buffer` is `{"type":"points","value_paise"}` or `{"type":"pct","value"}` of the range's end it extends. A breakout counts when the source's price on `check_on` is above the high plus the buffer (`on_high`) or below the low minus it (`on_low`); `breakout` `"high"`, `"low"` or `"either"` says which count. It counts only inside `timing.entry`'s range, which starts at or after `range_end` (`E_TIME_ORDER`). `kind` `"btst"` draws the range on the previous day and trades the next; `"positional"` takes `range_days`. `stop_loss_at_range: "opposite_end"` gives each opened leg a stop **on the range's source**, not on its own premium: the leg exits when the source crosses the other end of the range (AlgoTest's range-based stop-loss), checked at step 3 on the source's `check_on` price.

**As built (B5, `spec::breakout`).** A day has one breakout, whatever the other side does later. It is strictly past the buffered end, while a range stop counts at the other end, as a leg's stop does, ignores the buffer and stays on re-entered legs. `on_high` and `on_low` name legs, and a leg named by neither stays shut. A breakout's `check_on` is `ltp` or `candle_close`: `touch` is `E_TYPE`. A `btst` or `positional` range is drawn on the run's own earlier days, each day's kept as it passes, so on a run's first day, after a day with no range, or across a gap it is `range_unknown` and does not trade: the archive before the run is not read. A `{"leg"}` source cannot span days (`E_TYPE`).

**LTP or candle close.** With `check_on` `{"type":"ltp"}`, a stop, target, momentum or breakout counts on the second the price crosses. With `{"type":"candle_close","timeframe":"1m"}`, it counts only when the bar containing the crossing closes beyond the level, and is decided at the second the bar ends, when it becomes visible (RULES.md rule 6; the simulator's §3: the 09:15 `1m` bar at 09:16:00, on the frame stamped then), so it fills one second later than AlgoTest's candle-close rule would. Only bars ending after the position's fill count, and a crossing whose bar closes back inside the level is no breach. The overall MTM reads each open leg's last closed bar, unknown unless every leg's bar ends together, and is judged once per bar end. A held position keeps the bars that closed after its last step, so a `1d` bar is judged at the next session's first second. Bars are BAR-3's derived bars in per-second mode. The broker's candles in OHLC mode wait for C1, and until then a `candle_close` in an `ohlc` run is `E_SERIES_FOR_MODE`.

## 8. The expression language

Conditions a menu cannot express are expressions: `"entry": {"type":"condition","expr":"…"}` and `"exit_conditions": [{"expr":"…","exit":"all"}]`. The `expr` module parses them once, type-checks them against the run's data mode, and evaluates them each second.

**Tokens** (whitespace separates tokens and is otherwise ignored; there are no comments):

```
time      := d d ":" d d ":" d d                    09:20:00, IST
duration  := digits ("s" | "m" | "h")               90s 5m 2h, with no space before the unit
number    := digits ("." digits)?                   25 0.5 24987.35
string    := '"' (any character but '"' or '\', or '\"' or '\\')* '"'
bool      := "true" | "false"
ident     := [a-z_][a-z0-9_]*                       not a keyword
keyword   := "and" "or" "not" "true" "false" "crosses_above" "crosses_below"
symbol    := "(" ")" "[" "]" "." "," "+" "-" "*" "/" "<" "<=" ">" ">=" "==" "!="
```

A `time` is matched before a `number`, and a `duration` when digits are followed directly by `s`, `m` or `h`; a timeframe inside `bar()` or `candles()` is a string (`"5m"`).

**Grammar:**

```
expr   := or
or     := and ("or" and)*
and    := not ("and" not)*
not    := "not" not | cmp
cmp    := sum (op sum)?        op := "<" "<=" ">" ">=" "==" "!=" "crosses_above" "crosses_below"
sum    := term (("+" | "-") term)*
term   := unary (("*" | "/") unary)*
unary  := "-" unary | post
post   := atom ("[" int "]" | "." ident)*        a[n] is the value n samples ago on a's own clock; .field selects
atom   := number | time | duration | string | bool | ident | ident "(" args? ")" | "(" expr ")"
args   := expr ("," expr)*
```

**Types.** `price` (integer paise, exact), `number` (`f64`), `bool`, `time`, `duration`, `string`, and a **series** of `price` or `number`, which carries its own sampling clock: the second, a derived bar of a timeframe (BAR-3, `per_second` mode only), or a broker candle (`ohlc` and `hybrid` mode). **Prices are written in rupees and held in paise:** a number literal that meets a `price` (compared, added or subtracted) is read as rupees and converted to paise exactly from its decimal text, at most 2 decimal places (`E_EXPR_TYPE` otherwise), so `spot > 24987.35` compares against 2,498,735 paise. **An expression of literals alone is one literal** (SPEC-10): arithmetic between number literals and number `param()`s only (`24900 + 50`, `param("level") - 25`, `2 * 12450`, `-(2500 + 2500)`) is worked out exactly from their decimal text, never through `f64`, and meets a `price` as one literal does, so it too is rupees of at most 2 decimal places. A quotient that does not end within 18 places, or a division by 0, is `E_EXPR_TYPE` there. Beside a `number` it stays a number, and a length or a factor still takes one literal or `param()` on its own. A `price` multiplied or divided, or passed to an indicator, becomes a `number` in paise (`ema` of a price series is a number of paise); a `number` compared with a `price` converts the price to `f64`, which is exact below 2⁵³ paise. **Scalars broadcast:** a scalar (a literal, `time`, `dte`, `weekday`, `param()`) combines with a series at each of its samples, so a `time` term beside a bar series does not rise at that time: `bar(spot, "5m").close > 25000 and time > 10:00:00` moves only when its bars close. **Mixed clocks:** the expression is evaluated every second; each series contributes its latest sample at or before *t* (a bar series its last closed bar), and `x[n]` counts samples on `x`'s own clock. A value's clock is its inputs' clocks joined: one bar feed stays on that feed, and two feeds, or a feed beside a second read, go to the second. **A value worked only from bars takes a new sample only when one of its bars closes** (D56): on the second's clock it is sampled at a second only when one of its inputs has a new sample then, a read of the market itself is sampled every second, and a scalar gives no new sample; a crossing is judged every second as below. So `lowest`, `ago`, `x[n]`, the indicators, `realised_vol`, `opening_range` and crossings over a value of two bar feeds count bar closes, and as second-clock state such a value starts afresh each day, unknown until one of its bars closes; at that close a slower feed still gives its last closed bar, which may be the previous day's. A value on one bar feed keeps that feed's clock and at the open reads the previous day's last bar.

**Series and scalars:**

| Name | Type | Meaning |
| --- | --- | --- |
| `spot` | price series | the chain file's spot for an index (SRC-6); the equity's LTP for a stock |
| `future("current"\|"mid"\|"far")` | price series, with `.ltp .bid .ask .oi .volume` | the future in that slot |
| `vix`, `vix("BANKNIFTY")` | number series (India VIX, a plain number such as 15.25) | from NIFTY's chain file, VIX's canonical source; unknown on a day without one, unless an index is named to read it from instead (the simulator's §2) |
| `option(ref, side)` | price series, with `.ltp .bid .ask .mid .oi .volume .iv .delta` | `ref` is `"atm"`, `"atm+N"` or `"atm-N"` (N listed strikes from the ATM at each second, counted as `strike_type` counts) or `"strike:25000"` (an exact strike in rupees); `side` is `"CE"` or `"PE"`. A strike reference is re-resolved every second, so `option("atm","CE")` follows the ATM |
| `straddle(ref)` | price series | a CE's plus a PE's LTP at one strike, re-resolved every second on the frame's own axis (SPEC-9): `ref` is `"atm"`, `"atm+N"`, `"atm-N"` or `"strike:25000"`, as `option()` counts them, or `"min"`, CalSpread Spike's minimum-premium straddle, the strike whose CE + PE is cheapest among the strikes with both legs priced, a tie taking the lower strike; unknown when either leg is. `straddle("atm")` is the replay's `atm_straddle` line |
| `straddle_vwap(ref)` | number series (paise) | SPEC-8's formula on a straddle, CalSpread Spike's VWAP (D42): the session's one-minute bars [*m*, *m* + 60 s) from 09:15, each minute's last straddle price (CE + PE LTP at the minute's strike) weighted by that minute's traded volume, the smaller of the CE's and the PE's rise in cumulative volume at that strike since the previous minute's end (0 where a reading is missing or fell, the lower reading the next baseline, so the first minute weighs nothing); Σ price × weight / Σ weight from the session's start, a minute of zero weight leaving it as it was and a minute with no price being no minute. `ref` is `"atm"`, the ATM-by-spot strike at each second, the total carried across its changes (the replay's `atm_straddle_vwap` line), or `"strike:25000"`, one strike (the replay's `straddle_vwap` line). At *t* it reads the minutes ended by *t*, so `straddle("atm") > straddle_vwap("atm")` compares the straddle now with the VWAP of the completed minutes; unknown until the weight is positive |
| `atm_iv` | number series | the mean of the ATM CE's and PE's IV, `iv(option("atm", "CE"))` and `iv(option("atm", "PE"))`, a fraction as `iv()` gives it; it is the replay's `atm_iv` line at every second (SPEC-9) |
| `leg("<id>").premium`, `leg("<id>").pnl` | price series | an open leg's price and P&L; unknown while the leg is not open |
| `combined_premium`, `mtm` | price series | the open legs' LTPs per unit, sold less bought, unknown with no leg open; the strategy's MTM (§6) |
| `bar(s, "5m")`, `candles(s, "5m")` | bar series, with `.open .high .low .close .volume` | derived bars (`per_second` mode) and broker candles (`ohlc`, `hybrid`; C1). `s` is `spot`, a `future(…)` or an `option("strike:…", …)`: a relative strike has no one contract, so it is `E_EXPR_TYPE`, in `pivot` too. `bar()` also takes `straddle(ref)` for every `ref` `straddle()` takes (SPEC-14): its bars are BAR-3's of the one series `straddle(ref)` reads each second, even while its strike moves, so each bar's close is `straddle(ref)` at the bar's end second; where that is unknown, the bar closes at its window's last known value and is flagged gapped, as every derived bar is. A straddle has no volume: `.volume` is unknown, `vwap()` of it is `E_INDICATOR_INPUT` (use `straddle_vwap`), and `candles()`, `pivot()`, `oi_change()`, `iv()` and `delta()` refuse it as `E_EXPR_TYPE` |
| `time`, `dte`, `weekday`, `param("name")` | scalars | the second's time; the day's DTE (ENG-9); `"mon"`…`"fri"`; a parameter of §2, so a sweep reaches inside an expression |

**Indicators.** Every parameter is written out; the editor pre-fills the conventional value visibly (rule 7). Bars (`b`) carry open, high, low, close and volume; *n* is a sample count on the input's own clock; an indicator is **unknown until it is known** (the last column), and warm-up runs across days (the simulator's §3).

| Indicator | Definition | Known from |
| --- | --- | --- |
| `sma(s, n)` | the mean of the last *n* samples | the *n*-th sample |
| `ema(s, n)` | α = 2 / (n + 1); **seeded with the SMA of the first n samples**, then eₜ = α·xₜ + (1 − α)·eₜ₋₁ | the *n*-th sample |
| `wma(s, n)` | Σ wᵢ·xᵢ / Σ wᵢ over the last *n* samples, weights 1 (oldest) to *n* (newest) | the *n*-th sample |
| `vwap(b)` | **CalSpread Spike's chart VWAP** on b's contract (SPEC-8, `ssp-core::view::vwap`): the session's one-minute bars [*m*, *m* + 60 s) from 09:15, whatever b's width, a second at exactly *m* being minute *m*'s; each minute's last price weighted by the minute's traded volume, the rise in cumulative volume from the previous minute's end to its own (0 where either reading is missing or the reading fell, the lower reading being the next baseline), so the session's first minute weighs nothing; Σ price × weight / Σ weight from the session's start, a minute of zero weight leaving it as it was and a minute with no price being no minute (its volume weighs the next). At each bar of b it reads the stamp of the last minute completed by the bar's close, so `vwap(bar(s, "1m"))` and `vwap(bar(s, "5m"))` agree at a common close, and it is the replay's VWAP line for that contract at that second (UI-9) | the first minute that weighs |
| `lowest(s, w)`, `highest(s, w)` | the least or greatest of `s`'s known samples strictly before *t* and no older than *t* − *w*, *w* a duration, on `s`'s own clock (SPEC-9, CalSpread Spike's reference low); a price series gives a price, so a rise in points or percent is plain arithmetic: `(x / lowest(x, 30m) - 1) * 100 >= 5` | a known sample in the window |
| `ago(s, w)` | `s`'s latest sample at or before *t* − *w*; unknown when that sample is, never an earlier one | a sample at or before *t* − *w* |
| `rsi(s, n)` | **Wilder's**: gains and losses of consecutive samples; the first average gain and loss are the SMA of the first *n* changes, then avg = (avg·(n − 1) + x) / n; RSI = 100 − 100 / (1 + avg gain / avg loss), 100 when the average loss is 0 and the gain is not, 50 when both are 0 | the (*n* + 1)-th sample |
| `macd(s, fast, slow, signal)` | `.line` = ema(s, fast) − ema(s, slow); `.signal` = the EMA of `.line` over *signal*, seeded with the SMA of its first *signal* values; `.hist` = line − signal | `.line` from the *slow*-th sample; the rest *signal* − 1 samples later |
| `atr(b, n)` | true range TR = max(H − L, \|H − C₋₁\|, \|L − C₋₁\|), the first bar's TR = H − L; **Wilder's** smoothing seeded with the SMA of the first *n* TRs | the *n*-th bar |
| `bollinger(s, n, k)` | `.mid` = sma(s, n); σ = the **population** standard deviation of the last *n* samples (divided by *n*); `.upper`, `.lower` = mid ± k·σ | the *n*-th sample |
| `supertrend(b, n, m)` | hl2 = (H + L) / 2; basic bands hl2 ± m·atr(b, n); the final upper band takes the basic one when it is lower than the previous final upper or the previous close was above it, else keeps the previous (the lower band mirrors it: it ratchets up only); `.direction` (+1 up, −1 down) turns up when the close rises above the previous final upper band and down when it falls below the previous final lower band, else keeps its value; the first known bar starts *up* if its close is above hl2, else *down*; `.line` is the final lower band when up, the final upper when down | the bar after atr is known |
| `adx(b, n)` | +DM = H − H₋₁ when it exceeds L₋₁ − L and is positive, else 0; −DM mirrors it; TR, +DM and −DM smoothed by **Wilder's** method (the first value the sum of the first *n*, then S − S/n + x); `.plus_di` = 100·S(+DM)/S(TR), `.minus_di` likewise; DX = 100·\|+DI − −DI\| / (+DI + −DI); `.adx` = Wilder's average of DX seeded with the mean of the first *n* DX | `.plus_di`, `.minus_di` at the (*n* + 1)-th bar; `.adx` at the 2*n*-th |
| `stoch(b, k_n, k_smooth, d_n)` | raw %K = 100·(C − lowest L) / (highest H − lowest L) over the last *k_n* bars, unknown when the range is 0; `.k` = sma(raw, k_smooth); `.d` = sma(.k, d_n) | *k_n* + *k_smooth* + *d_n* − 2 bars |
| `donchian(b, n)` | `.upper` = the highest H of the last *n* bars, `.lower` the lowest L, `.mid` their mean | the *n*-th bar |
| `pivot(s, "classic"\|"camarilla"\|"fibonacci")` | from the previous trading day's H, L, C of `s` over its session: P = (H + L + C) / 3 for all three; **classic** R1 = 2P − L, S1 = 2P − H, R2 = P + (H − L), S2 = P − (H − L), R3 = H + 2(P − L), S3 = L − 2(H − P); **camarilla** Rₖ = C + (H − L)·1.1·k/12 and Sₖ = C − (H − L)·1.1·k/12 for k = 1, 2, 3 (the divisors 12, 6, 4); **fibonacci** R1, R2, R3 = P + 0.382, 0.618, 1.000 × (H − L) and S likewise below. Read as `.p .r1 .r2 .r3 .s1 .s2 .s3` | the day's start, when the previous trading day is in the archive and was not left out of the run |
| `opening_range(s, start, end)` | `.high`, `.low` of `s` over [start, end) | the first second at or after `end` |
| `realised_vol(s, n, every)` | the sample standard deviation of the last *n* log returns of `s` sampled every `every`, × √(A × S / every), with S the seconds of the session in force and A the sessions per year (the analytics plan §1): annualised on session time | the (*n* + 1)-th sample |
| `iv(option(…))`, `delta(option(…))` | the simulator's §8 | when IV is defined |
| `iv_rank(n_days)` | 100 × (now − min) / (max − min) of the ATM IV, the min and max over the market table's `atm_iv_close` of the previous *n_days* days present; unknown when max = min | *n_days* previous days with a known ATM IV |
| `spike(series, w, days, settle)` | SPEC-9's spike score, with `.up` and `.down`, for `series` `"spot"`, `"atm_straddle"` (`straddle("atm")`), `"min_straddle"` (`straddle("min")`) or `"atm_iv"`. A series' minute value is its last known value in each session minute [*m*, *m* + 60 s) from 09:15, and a minute's move is \|ln(*x*ₘ / *x*ₘ₋₁)\|, known when both minutes are. **The profile** *s*(*m*): at each minute the mean move of the `days` most recent earlier sessions in the per-minute market table ([data-model](../../plans/next/data-model.md) §3) that hold a known move at every minute they share with today's session in force, whatever their own length (SPEC-15), so an untrusted day (null in the table) or a day with one unknown shared minute is passed over and the table is read further back, and a shorter session counts over its own minutes; the mean at a minute is known only when every one of those sessions has a move there. ln of it is fitted by least squares on a constant and cos, sin(2π*km*/*T*), *k* = 1, 2, 3, *T* today's session's minutes (Andersen and Bollerslev's flexible Fourier form), a minute with an unknown or zero mean left out (so every minute past the shortest session's close), and *s*(*m*) is exp of the fit at every minute of today's session. **Today's level** *L* = Σ today's moves / Σ *s*(*m*) over today's completed minutes whose move is known. **The score**: `.up` = ln(*x*ₜ / `lowest(x, w)`) / (*L* · √Σ *s*(*m*)²) over the minutes whose start lies in [*t* − *w*, *t*), and `.down` = ln(`highest(x, w)` / *x*ₜ) over the same; *x*ₜ and the window are the series' seconds. Unknown with fewer than `days` such sessions in the table, with fewer than 7 minutes to fit, before 09:15 + `settle`, or without *L*; an index only | 09:15 + `settle`, with `days` earlier sessions and a completed minute's move |
| `last_when(cond, x, w)` | *x* at the latest sample in [*t* − *w*, *t*) at which `cond` was true (SPEC-14); unknown when `cond` was not true in that window or *x* was unknown at that sample. `cond` a condition, *x* a price or a number, the result *x*'s type; *w* a duration or a duration `param()`; on its arguments' clocks joined, a sample being a second of that clock | a true `cond` in the window |
| `at_lowest(s, x, w)`, `at_highest(s, x, w)` | *x* at the sample in [*t* − *w*, *t*) where *s* was lowest (highest), the latest on a tie (SPEC-14); unknown when *s* has no known sample in the window or *x* was unknown there. *s* and *x* prices or numbers, the result *x*'s type, *w* and the clock as `last_when`'s | a known *s* in the window |
| `oi_change(option(…)\|future(…), since)` | OI now minus OI at `since` (`"day_open"`, the first captured second at or after the session's open, or a duration ago) | when both are known |
| `pcr("oi"\|"volume", "all"\|"atm_n", n)` | Σ over puts / Σ over calls of OI or volume on the frame's own axis at *t*: `"all"` every listed strike; `"atm_n"` the ATM strike and *n* strikes each side (2*n* + 1); a strike with an unknown value is left out; unknown when the calls' sum is 0 | at once |
| `first_known(a, b, …)` | 2 to 8 arguments, all of type `price` or all `number`, `E_EXPR_TYPE` otherwise, a number literal beside a `price` argument read as rupees as in a sum (SPEC-10), so a `price` beside its own `ema` (a `number`) is refused and a constant argument makes it always known; at *t* the first argument whose value is known, unknown when none is; its clock is its arguments' clocks joined, as arithmetic joins them, so on one bar feed it moves only when a bar closes and beside seconds it is read every second with a bar argument at its last closed bar (D48: the Fibonacci ladder of [the expressions manual](../../manual/expressions.md) trails the longest known EMA of the ATM straddle) | when any argument is known |

**The test oracle** for `sma`, `ema`, `wma`, `rsi`, `macd`, `atr`, `bollinger`, `adx` and `stoch` is TA-Lib (its C library through its Python wrapper, the version pinned in the fixture script), whose definitions these are; the expected values are written once into `tests/fixtures/indicators/` with the script that made them. TA-Lib's output stands as it is for `sma`, `ema`, `wma`, `rsi`, `bollinger` and `stoch`. Where its alignment differs from a definition here (it gives `atr`'s first bar no true range, its MACD starts the slow EMA at the fast one's offset, and its ADX sums the first *n* − 1 values and takes one Wilder step), the definition here wins and the fixture is composed from TA-Lib's own pieces, which moves a 14-bar ADX by up to 0.49 early on; `supertrend`, `donchian`, the pivots and `pcr` are worked by hand, and `vwap`'s minutes in `tests/fixtures/vwap/minute_vwap.json`, which the dashboard's tests read too.

**As built (B5, `ssp-core::expr`).** Every read goes through the trait `Market`, whose one implementor reads the view, so rule 6 lives there. Seconds are one clock, and a source's gap is an unknown sample. A second-clock state resets at each day's start, and a bar-clock state carries across days; `vwap` reads the day's minute stamps the view keeps for b's contract (D35), so it starts afresh each day and reads nothing in warm-up. `ema`, `rsi` and `macd` seed afresh after an unknown sample. `lowest`, `highest` and `ago` (D38) keep their window on the input's clock: on seconds it starts afresh each day, on bars it carries across days and warm-up asks for *w* over the bar's width more bars; an unknown sample is no sample of `lowest`'s or `highest`'s window. `spike` (D38) fits its profile once a day from the per-minute market table's rows strictly before the day, as `iv_rank` reads the daily one, and reads today's completed minutes through `ssp-core::registry::minutes::minute_value`, the function that writes the table, so a run, a replay and the table agree; a minute is read only after it has ended. The fixture is worked in numpy (`tests/fixtures/spike/`). Which minutes enter the level and the window, that the closing-auction minutes count and which earlier sessions count are SPEC-15's answers to Q-76; an earlier session counts over the minutes it shares with today's session, so the 385-minute sessions before 2026-12-07 count for the 390-minute sessions after it (`ssp-core::registry::minutes::earlier_days`). `straddle_vwap` (D42) reads the stamps `ssp-core::view::straddle_vwap::straddle_stamps` works out once a day from the day's own frames, the one function the replay's `straddle_vwap` and `atm_straddle_vwap` lines call, keeping the volume baselines of every strike the reference prices that day; at *t* it reads the last stamp of a minute ended by *t*, so the fixture day of `tests/fixtures/examples/sides` gives the replay's line at every second, and each value equals the one worked on the day cut after its frame. It reads the chain's volume column and is refused in an `ohlc` run, as `straddle` is. Its stamps are worked out for the day being run, keyed by its date, so on a warm-up day a `straddle_vwap` inside a bar-fed expression reads unknown. `straddle` reads both legs from one frame through the `Market` trait, as `option()` names its contracts, and `atm_iv` reads the two ATM IVs as `iv()` does, so an `ohlc` run refuses it. `realised_vol` reads unknown at an unknown input, and a sample two or more `every` after the last books an unknown return. `param()` folds at compile, so a program is compiled once per trial. `oi_change` reads one strike at both seconds. A contract read with no field reads its LTP. `first_known` (D48) keeps no state of its own: each time its slot runs it reads its arguments as they stand after their own updates that second, so an argument reset by an unknown sample hands over to the next argument known at once, and it looks no further ahead than its arguments do; a feed's warm-up is the largest its arguments need. **D56 (SPEC-14).** A straddle's bars come from `ssp-core::view::straddle::straddle_by`, the one function the run's `straddle(ref)` and the replay's `straddle` and `atm_straddle` lines read, through `PriceSeries::Straddle`; the source counts as a chain read, so its warm-up reads the chain's LTPs and refuses another index's chain. `last_when` keeps only its latest true sample; `at_lowest` and `at_highest` share `lowest`'s monotonic window, carrying *x* beside *s*. Their lines are drawn on *x*'s chart. The evaluator paces each second-clock slot by its inputs (above), so a value worked only from bars never takes yesterday's held bars as a sample of today. The straddle-jump rule of [the expressions manual](../../manual/expressions.md) (example F) enters on its hand-worked second and side over `tests/fixtures/examples/jump`. `lowest` keeps SPEC-9's window and never counts the current sample (SPEC-16), so `lowest(bar(straddle("atm"), "1m").close, 30m)` is known from 09:17:00.

**Evaluation never looks ahead** (rule 6): a bar series has a value only for bars that have closed; an expression mixing seconds and bars uses each bar series' last closed bar. **A contract read by name** (`future("current").ltp`, `option("atm", "CE").oi`) opens its source on the days the archive holds it, and on a day without that source the run goes on and the read is unknown (corrected in B7: such a read used to be unknown on every day, so results from before then are stale, [the engine's build log](../../records/buildlog.json) B7a). `Program::named_sources` holds these reads apart from a read through bars, which still needs its source, and `backtest`'s `RunSource` opens such a source only where the day has it. **Unknown propagates:** warm-up, a gap, an unknown price (0 in the file, the simulator's §2) or an undefined IV give *unknown*, never 0; `and`, `or` and `not` follow three-valued logic, and an entry or exit needs *true*. **`a crosses_above b` is an event:** true at second *t* when at least one operand has a new sample at *t*, and, with (aₜ, bₜ) their values at *t* and (aₚ, bₚ) their values at the previous second at which either had a new sample, aₚ ≤ bₚ and aₜ > bₜ, all four known (`crosses_below` mirrors it). This holds across clocks: a second-series crossing a bar-series is judged at every second, against the bar's last closed value. A comparison such as `a > b` is a **level**, holding until the next sample.

## 9. Validation

The `spec` module validates on every save and before every run, and returns every error at once, each `{"code","path","message"}` (`path` is a JSON pointer, e.g. `/legs/0/strike`). Warnings (`W_…`) save; errors (`E_…`) do not. The caller passes in the catalogue (`ssp-core::catalogue`, [architecture](../../plans/next/architecture.md) §2), which `E_UNDERLYING` and `W_NOT_BACKTESTABLE` read, so validation, the dashboard's underlying picker and the run's refusal read one answer; `spec` never lists the archive itself.

| Code | When |
| --- | --- |
| `E_SCHEMA_VERSION`, `E_UNKNOWN_FIELD`, `E_TYPE` | an unsupported version, a field not in this plan, a value of the wrong type |
| `E_SESSION`, `E_TIME_ORDER` | session start ≥ end; an entry time, or a range's end, at or after `exit_time`; a range whose start is not before its end; a time outside the session; a breakout's entry range starting before its `range_end`; `exit_time` missing on an intraday strategy, or set on a BTST or positional one |
| `E_ENTRY_WINDOW` | a momentum, overall momentum, range breakout, condition or condition-with-sides entry with `timing.entry` `at` instead of `between` (§3) |
| `E_NO_LEGS`, `E_TOO_MANY_LEGS`, `E_LEG_ID` | no legs and no lazy legs; more than 10 legs, lazy legs counted (AlgoTest's limit, kept); a duplicate or unknown leg id, or a side's `open` naming a lazy leg |
| `E_LEG_NO_SIDE`, `E_LEG_TWO_SIDES` | a condition entry with sides: a leg of `legs` no side opens (at `/legs/<n>`); a leg named a second time (at that name, `/entry/sides/<n>/open/<k>`) |
| `E_PER_SIDE_ONLY` | a side's own `max_entries` or `exit_conditions` (at `/entry/sides/<n>/max_entries` or `…/exit_conditions`) under a shared book: they need `"books": "per_side"` |
| `E_STRIKE_FOR_NON_OPTION`, `E_STOCK_OPTION` | a strike rule on a future or equity leg; an option leg on a stock underlying |
| `E_UNDERLYING` | the catalogue ([http-api](../../plans/next/http-api.md) §8) does not list `underlying` under its `type`: no index folder of that name, or no stock of that symbol, is in the archive; the message names it |
| `W_NOT_BACKTESTABLE` | the catalogue lists the underlying, but an instrument the legs trade cannot be backtested over any of its archived days; the warning carries the catalogue's reasons (`unclassified`, `no_lot_size`, `no_charge_rate`, …). The document saves; a run over it is refused with `422 not_backtestable` and the reasons for its range. A reason of kind `equity_delivery` is set aside for an intraday document, which never pays delivery (the simulator's §6) |
| `E_BAR_TIMEFRAME` | **at run creation:** the run's `bar_timeframe` missing in `ohlc` or `hybrid` mode, or set in `per_second` |
| `E_PARAM_UNKNOWN`, `E_PARAM_TYPE`, `E_SWEEP` | a `{"param"}` naming nothing; a parameter used as two types; `from > to`, `step ≤ 0`, a sweep naming an undeclared parameter, a random sweep's `samples` above the grid's size, or more trials than `SSP_MAX_TRIALS_PER_SWEEP` |
| `E_EXPR_PARSE`, `E_EXPR_TYPE` | with the character offset and what was expected |
| `E_SERIES_FOR_MODE` | **at run creation:** `bar()` or a `candle_close` `check_on` in an `ohlc` run, `candles()` in a `per_second` run (a `candle_close` reads derived bars there, §7) |
| `E_INDICATOR_INPUT` | `vwap` on an index's spot, `atr` on a non-bar series, a non-positive length |
| `E_ENTRY_KIND` | more than one of momentum, overall momentum, range breakout and condition (with sides or without) as the entry |
| `E_DTE` | a DTE outside 0–40 (a monthly-only index's cycle reaches about 35 calendar days), or `entry_dte < exit_dte` |
| `E_FILTER` | a VIX filter with a negative value, an unknown `op` or `at`, or an `origin` that is not an index; an unknown regime or label; a weekday or date that is not one |
| `E_SLIPPAGE` | a negative `pct_of_premium` |
| `W_SLIPPAGE_UNSET` | `pct_of_premium` is `null` (SIM-3); it can still be set on the result after the run |
| `W_DTE_NO_EXPIRY` | a `dte` filter on a strategy whose every leg is equity (SPEC-6, §3). It saves; `backtest::run` answers `RunError::Invalid` with this one warning, and `run_with` with `Accepted { dte_filter_not_applied: true }` in its `Extras` continues without the filter. `POST /runs`' `accepted_warnings` carries the caller's acceptance |
| `W_FUTURES_FROM` | an index future leg: `INDICES_FnO` starts 2026-08-10, so earlier days have none |
| `W_ONE_EXPIRY` | an option strategy whose hold could reach its expiry: a BTST one whose `dte` filter does not leave out DTE 0, a positional one with `exit_dte` 0 (the simulator's §2) |
| `W_DTE_NO_SESSION` | a positional `entry_dte` or `exit_dte` that falls on a weekend for the underlying's usual expiry weekday, so it matches no session in most cycles (§2) |

**As built (the parsing, `ssp-core::spec`, before its interpreter).** The document is read from its text by a reader that keeps each number's decimal text (so a percentage is exact, §1) and reports every structural error at once (`E_SCHEMA_VERSION`, `E_UNKNOWN_FIELD`, `E_TYPE`, `E_DTE`, `E_FILTER`, the parameter codes); the semantic codes then run on the document resolved at each parameter's `value`. Every key is required, `null` where the plan allows it, except those a document saved before them may omit (rule 9): `lazy_legs`, `overall_reentry`, `exit_conditions`, `ruin_level`, `regimes`, `vix.origin`, a leg's `on_stop_loss`, `on_target`, `trailing`, `timed_trailing` and `lock_and_trail`, `trail_to_breakeven`, the overall `target`, `trailing`, `lock_and_trail`, `daily_limits` and `hybrid_stop_loss`, and `scaling_factor`, `trail_distance_paise` and `range_days`, each of which only its mode needs. **Every field and type of this plan is read and run:** nothing is refused for a later milestone, and the JSON Schema of `GET /strategies/schema` describes every key, `exit_conditions` required there though a reader takes it absent. **`E_TYPE` also covers a shape the rule cannot use:** a trailing with no stop, a `timed_trailing` with neither trailing nor a lock, a lock's profit above its trigger, a trailing step or a `premium_pct` not above 0, an overall `mtm` target not above 0, a range's lower end above its upper, a delta above 1, an equity leg on an index, a breakout's `check_on` of `touch`, a breakout side that counts and opens no leg, and `overall_reentry` with no `overall_risk`. A parameter stands for a number, a time, a duration or a field's enum value (§2), never a `type` tag or a filter; a momentum `points_*` value is paise; the session is `[start, end)`, so a time at its end is outside it. **`E_UNDERLYING` and `W_NOT_BACKTESTABLE`** are `spec::underlying::check_underlying(document, catalogue)`, apart from `validate(text)`, which reads no catalogue: `E_UNDERLYING` at `/underlying/name` (or `/symbol`) when the catalogue lists no underlying of that kind and name, and otherwise `W_NOT_BACKTESTABLE` at `/underlying` with the catalogue's reasons for the instruments the legs trade (an option leg's are `options`'), each as `code: message`. A run calls it with the catalogue built for its range, so its reasons there refuse the run as `not_backtestable`; the save and validate routes call it with the catalogue of every day (A6's). **An enum parameter** is read by re-reading the document with the trial's values, so every enum field takes one through `Reader::choice`, and a value the field does not list is `E_PARAM_TYPE`, at the field for the parameter's `value` and at the value for a swept one; a sweep's value an expression refuses is `E_PARAM_TYPE` at the parameter's `sweep`.

## 10. Worked examples

Two complete documents and how each evaluates, second by second, are in [strategy-spec-examples.md](strategy-spec-examples.md): **A**, a NIFTY short straddle with leg stop-losses and re-entry at cost; **B**, a NIFTY current-month futures EMA crossover on 5-minute derived bars with an ATR stop.

## 11. Not in v1

- **Stock options:** not in the archive.
- **More than one expiry per underlying, calendar and diagonal spreads:** the archive holds one expiry per index per day (the simulator's §2).
- **Adjustments that shift or roll legs as the market moves,** delta-neutral rebalancing, and Greeks-driven hedges: out of the builder's scope for now. No strategy is written in code (ENG-2), so they wait for a builder feature of their own.
- **Portfolios of strategies** run together with shared capital, and strategies on more than one underlying.
- **Snippets of custom script inside a builder document** (algo_engine's `CustomScriptBuilder`): out of scope; no user code runs (ENG-2).
- **Expressions on a bar that has not closed.**
- **Return on margin** (ANA-7: a later feature of its own) and anything that places an order (RULES.md rule 1).

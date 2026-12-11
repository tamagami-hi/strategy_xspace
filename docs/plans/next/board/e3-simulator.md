# E3: the option simulator page

**Milestone:** E3, group plans, in tally's ledger. **Who:** cloud for T2 to T5 and T7, plus T6's docs. Local for T6's records and the deploy.

**The plan is `docs/plans/next/option-simulator.md`.** Read §1 to §8 first; this file adds the per-task detail. The operator's example is AlgoTest's option simulator, screen by screen as §5 lists it. Build an original page in this app's own look (UI-2), not a copy.

**The decisions** (2026-12-11, Q-110 to Q-115):
- **PRJ-11:** a hand-placed order fills at once, at the last traded price of the second it is placed, with no delay and no slippage.
- **PRJ-12:** the simulator opens every day the data holds: tickvault's per-second days and FYERS's 1-minute candle days. On a candle day, the price at a second is the close of the minute that holds it.
- **PRJ-13:** the book lives with the replay session (one per user, closed after 30 idle minutes). Export and Import save and restore it as a file.
- **PRJ-14:** alerts like AlgoTest's, in this cut: an overall target, an overall stop-loss, delta alerts and underlying alerts. They are set and edited on the page and listed in Activity when they fire.
- **PRJ-15:** POP is the probability, under a risk-neutral lognormal spot at the nearest included leg's expiry with that expiry's ATM IV, that the book's expiry payoff is above zero. It is summed exactly over the payoff's profitable intervals between its breakevens, and the page names that basis.
- **PRJ-16:** every signed-in user sees the page, in the menu's Test group.

## T2: the manual book, on the server (Fri 12)

**Start from the branch `wip/e3-manual-book`** (one WIP commit, `0d513b3`, on top of `main`'s `e260bec`). A local agent wrote it from the brief below and was stopped before its checks, at the operator's order of 2026-12-11. It holds:
- the routes, in `http/replays/book.rs`;
- the book, in `replay/book.rs`, `book_trades.rs`, `book_view.rs`, `manual.rs`, `refusal.rs` and `session/book.rs`;
- changes to `open.rs`, `drive.rs` and `session.rs`;
- the tests, in `tests/integration/app/replays/book*.rs` and `tests/unit/app/replay/book.rs`;
- the routes in `http-api.md`.

`cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` were clean on it after the rebase. The tests were not run.

To finish it:
1. Check it against the list below, line by line.
2. Run clippy and the full `cargo test`.
3. Confirm each new test fails with the change reverted.
4. Fix what is wrong or missing.
5. Land it on `claude/strategy-space-work` as the task's one commit (squash the WIP), with the subject given at the end of this section.

The brief it was written from follows.

**What exists:**
- A replay (`crates/ssp-app/src/replay/`; routes in `crates/ssp-app/src/http/replays/`, under `/api/v1/replays`) opens a day, with or without a strategy attached.
- `/control` seeks, steps, plays and sets the speed.
- `/chain` gives the chain at a second (D52), and `/series` the lines.
- `/margin` gives the margin of the attached strategy's book at a second (D55: `replay/margin.rs`, `MarginBook`). With no strategy it answers unknown with the cause `NO_STRATEGY` (`replay/margin.rs:15`, `http/replays/margin.rs:48`).
- `/stream` is server-sent. Its state events carry an attached strategy's positions.

Read `session.rs`, `drive.rs`, `attached.rs`, `margin.rs` and the stream first, and find how a strategy's fills become positions and MTM in the state events. A candle-day replay opens in `http/replays/candle_open.rs`.

**What to build:**
1. **`POST /api/v1/replays/{id}/orders`** takes `{"instrument": {"kind": "CE"|"PE"|"FUT", "expiry": "YYYY-MM-DD", "strike_paise"?}, "side": "buy"|"sell", "lots": n}`.
   - It fills at once at the last traded price of the replay's current second (PRJ-11), or at that minute's close on a candle day. It answers the fill.
   - It refuses, with a code and words that name why:
     - an instrument the day lacks;
     - no price at the second;
     - `lots ≤ 0`;
     - a replay with a strategy attached (a manual book is only for a replay with none);
     - the market hold, if the replay routes refuse on it.
2. **`GET /api/v1/replays/{id}/book`** gives each leg, then the realised, unrealised and total MTM. A leg has an id, the instrument, side, lots, the quantity (from the day's lot size), entry price, entry second, the price now and the MTM in paise. `?format=json` gives the export form.
3. **An exit** is an order on the opposite side for the same instrument. It closes that many lots of the leg, realised at the fill.
4. **`POST /api/v1/replays/{id}/book`** imports an exported book. It refuses a book for another underlying, or one that names an instrument the day lacks.
5. **The stream's state events** carry the manual book's legs and MTM as they carry an attached strategy's positions. The client then needs no extra reads while playing, and `PositionList` and `PnlCard` read it unchanged.
6. **`GET /replays/{id}/margin`** answers for the manual book when no strategy is attached, through the same C2 margin code (`MarginBook`).
7. **Where the book lives:** the session's memory. It goes when the session closes.

**Tests first,** in `tests/integration/app/`. Use the existing replay tests and fixture days as examples (`grep -rl "replays" tests/integration`).
1. A sell of the ATM CE at a fixture second fills at that second's last price. After a step, its MTM follows that second's last price, with the sign right for a short.
2. An instrument with no price at the second is refused, and the refusal names why.
3. An exit realises the MTM, and realised plus unrealised equals the total.
4. An exported book imports to the same legs.
5. A replay with a strategy attached refuses an order.
6. `/margin` over a manual short straddle answers known figures, or an unknown with its reason, as D55's code gives.
7. On a candle day, an order fills at the minute's close (fixtures in `tests/fixtures/candles/`).

**Docs:** in `docs/plans/next/http-api.md`'s replays section, the new routes and the stream's manual book. Commit as `feat(replay): a manual book placed by hand at the replay's second (E3 T2)`.

## T3: payoff and Greeks, on the server (Sat 13; needs T2)

**What:** `GET /api/v1/replays/{id}/payoff?ts&include=<leg ids>`, as plan §4 describes:
- It prices the included legs with `ssp-core`'s Black-76 (`crates/ssp-core/src/greeks.rs`: `black76` at :249, `implied_volatility` at :231, `greeks` at :130), each at its own IV at that second.
- The rate is the repo rate in force (ENG-8, from the admin's rates table; find the helper the replay or chain already uses for its IV).
- Time runs to each leg's expiry session close.
- It gives:
  - the expiry payoff and the T+0 curve over a spot range of ±8% in 200 steps;
  - breakevens, max profit and max loss (marked unbounded when a wing is open);
  - POP (PRJ-15) and risk/reward;
  - each leg's delta, gamma, theta and vega, and their total;
  - a basis that says how each figure was worked out.
- An unknown IV makes its leg's T+0 and Greeks unknown, saying why (rule 5).

**Tests first,** each figure worked by hand in the test:
1. A short straddle and an iron condor: their breakevens, max profit and max loss equal the hand-worked figures.
2. The iron condor's POP equals the lognormal sum over its profitable interval, worked by hand.
3. A leg with an unknown IV leaves its Greeks unknown and names why.
4. A naked short call's max loss is marked unbounded.

## T4: the page, part one (Sun 14; needs T2)

The page is plan §5. Its parts:
- **The route `/simulator`,** as **Simulator** in the side menu's Test group. The menu's groups are in `ui/src/pages/shell/menu.tsx`. Add the route to the route table and to the tests that list every page (`ui/tests/router.test.tsx`, `ui/tests/routes/`, and the crawl journey).
- **The top bar:**
  - the day's slider from the session open to the close;
  - −1d, SOD, −1h, −30m, −15m, −5m, −1m, the date and time pickers, +1m, +5m, +15m, +30m, +1h, EOD and +1d;
  - Autoplay with the replay's speeds.

  Reuse `ui/src/replay/Transport.tsx` and the replay's `/control`.
- **The day picker** opens archive days and candle days alike (PRJ-12). E4 T2 adds the Seconds or Minutes choice. Until it lands, offer the source the day has.
- **Left, the Option Chain tab:**
  - the underlying with its spot and change, and the near future;
  - the expiry tabs, each with its days to expiry;
  - the chain from `ui/src/chain/OptionChainPanel.tsx` (D52), with a Buy and a Sell button and a lots field on each strike's call and put, and the synthetic future at the ATM.
- **Left, the Positions tab:**
  - the legs, each with its include switch (the client's, for the payoff and Greeks only), side, name, entry, price now, MTM and Exit;
  - Realised, Unrealised and Total at the foot;
  - Export and Import.

  Reuse `ui/src/replay/PositionList.tsx` and `PnlCard.tsx` where they fit.

**Vitest first,** in `ui/tests/`:
1. A Buy on a strike adds a leg filled at that second, shown in Positions.
2. Every time step moves the replay to the second it names.
3. Exit closes the leg and moves its MTM to Realised.
4. The page draws its body only once its reads settle (the project's stillness rule).

Both themes, at 1280. Everything is sized in `rem`; no `px`.

## T5: the page, part two (Mon 15; needs T3, T4)

The right side, plan §5:
- **Payoff:**
  - Total MTM, Max profit, Max loss, Margin (SPAN + ELM, D55's line), POP, Risk/reward and Breakevens;
  - Delta, Gamma, Theta and Vega, with a switch to multiply them by the lot size;
  - the payoff chart: the expiry payoff as gain and loss areas (UI-3's gain and loss colours), the T+0 line, the spot and the MTM marker.
- **Greeks:** a table per leg and a total.
- **Charts:** the underlying's candles (the replay's chart), the book's MTM line, or both.
- **Activity:** each order, fill and exit, with its second.

**Tests:**
1. Vitest: the Payoff tab's figures equal `/payoff`'s.
2. Journeys (`ui/tests/e2e/`): open a day, sell a straddle, play a minute, see the MTM move, and exit. They run at 1280 in both themes and at 375.

## T7: alerts (Mon 15; needs T2 and T4)

**What (PRJ-14):** the book can carry these alerts:
- an overall target and an overall stop-loss on its MTM;
- delta alerts (the book's total delta crosses a level);
- underlying alerts (the spot crosses a level).

They are set and edited on the page (Add/Edit) and checked at every second the replay plays. The check is on the server, in the replay's per-second drive (`replay/drive.rs`), so they fire the same way at any play speed. Each alert that fires is listed in Activity with its second, and fires once.

**Tests first:**
1. A target the MTM reaches fires once, at the first second it is reached, and shows in Activity.
2. A stop-loss on a short straddle fires at the first second the loss reaches it.
3. A delta alert and an underlying alert each fire at their first crossing.
4. Editing an alert that has not fired moves its level.

## T6: close (Mon 15)

**Cloud:** the docs, so that every line about the simulator describes the code:
- `docs/plans/next/http-api.md`: the routes.
- `docs/plans/next/dashboard.md`: the page.
- A manual page for users, `docs/manual/simulator.md`, linked from the Docs page as the other manuals are (D39, D50).

**Local:** the build log record and the checks record through tally. The page is deployed with E1 after full local CI.

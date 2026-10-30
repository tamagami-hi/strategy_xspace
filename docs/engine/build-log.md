# The backtest engine: build log

What was built in the engine, newest last. Each section: what was built, what was verified (numbers, with the machine and the command, RULES.md rule 19), what was decided, and what was corrected. The platform's log is [its own](../plans/build-log.md), and so is [the market data library's](../market_data/build-log.md).

## A2. The calendar's DTE and the engine's plan corrections, 2026-10-30

**Asked by the operator** (2026-10-30): A2, the registry and the calendar for index chains. The engine's modules start with A3. This milestone built the calendar the engine reads, and it corrected two engine plans. The whole milestone is in [the market data library's build log](../market_data/build-log.md) A2.

- **Built:**
  - **ENG-9's DTE** (`321ec32`): `ssp-core::calendar::days` gives each index day's DTE in calendar days, its chain's `expiry_date` from the file's header minus the date. Over the fixtures, NIFTY 2026-08-27, 08-31, 09-01 and 10-29 and BANKNIFTY 2026-09-01 have DTE 5, 1, 0, 5 and 28. A day whose header is refused, or whose segments disagree, has no DTE.
  - **ENG-8's rate** (`175569c`): the registry's day records keep each segment header's `risk_free_rate` as `tickvault_rate`, and nothing computes with it.
  - **The market-hours rule the engine obeys** (PRJ-6, `321ec32`): `calendar::market::market_at` holds work while either exchange's session is open, and holds a session it cannot know. The hold itself is A6's.
- **Corrected** (`cdedce5`, rule 20): [simulator](next/simulator.md) §7 and §11 and [analytics-worker](next/analytics-worker.md) §5 and §8 read the hold per exchange, held while either is open, a holiday releasing it only when both exchanges list it (the platform's row 30).
- **Verified:** the calendar's 25 tests, among them the DTE cases across a weekend and a month end, and the guards that DTE in whole weeks or in trading days fails (3 tests each). The numbers are in the market data library's log.
- **Not done:** the time to expiry for IV and Greeks (ENG-9's second half) is A3's; it needs the expiry instant from `market_sessions`. No engine question row was added; the next row is 31.

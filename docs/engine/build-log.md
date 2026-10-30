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

## A2b. The scope and a memory budget in the engine's plans, 2026-10-30

**Asked by the operator** (2026-10-30): apply the scope (the platform's PRJ-9) to the plans, and budget a run's memory before A3 opens whole days, documents only. The whole change is in [the platform's build log](../plans/build-log.md) A2b; this section holds the engine's choices. No engine code exists yet.

- **Decided** (build choices):
  - **A run's memory** ([simulator](next/simulator.md) §2): a builder job has 384 MiB of `ssp-app`'s 1,280 MiB, at most two open days of 160 MiB each and 64 MiB for the rest. A1's `ChainDay` holds a day's raw bytes (NIFTY 442 to 585 MB), so one run with its prefetched day would hold about 1.2 GB.
  - **`DayColumns`, the day form that fits:** built streaming; only the columns the document reads (10 to 14, both sides); each cell in 4 bytes, a value that does not fit kept whole in a table beside its column, so nothing is clipped and the size is known before the day is built; only kept frames, each with its own axis, nothing repaired or filled (rule 5); immutable, shared as `Arc`. For 23,100 frames of 101 strikes, 94 MB with example A's 10 columns and 131 MB with all 14; 137 MB for the longest archived day (24,101 frames). Sweeps run their trials in waves that share each open day, so a job holds two days whatever the number of trials. A3's tests check `heap_bytes()`, A7's evidence `VmHWM`.
  - **A run is refused before it starts** when the catalogue cannot back its range (the operator's words of 2026-10-30, rule 7), with the reasons named; the per-fill rule that leaves a missing component unknown stays as the guard ([simulator](next/simulator.md) §6).
  - **The run's one entry point** is `ssp-core::backtest::run(input, progress, stop)` ([simulator](next/simulator.md) §1), fixed now because the `product` track's runner and `check run` call it while the `engine` track builds it ([parallel-build](../plans/next/parallel-build.md)).
  - **BSE in the tests:** a SENSEX option fill charged from BSE's rows (A4); the same document over NIFTY, BANKNIFTY and SENSEX, each reading its own chain, keys, lot size, charges and session (A5).
- **Corrected** (rule 20, `fc65e2f`, `ccd9a44`, `609ef7e`, `a0c9bc4`): [strategy-spec](next/strategy-spec.md)'s status, §2 (the underlying from the catalogue, never an exchange) and §9 (`E_UNDERLYING`, `W_NOT_BACKTESTABLE`); [simulator](next/simulator.md)'s status, §1, §2, §6, §7, §8 and §11; [analytics-plan](next/analytics-plan.md)'s status and §1 (the S table's session is the underlying's exchange's).
- **Not done:** all of it is code: `costs`, `sim`, the interpreter and `backtest` in A4 and A5, the sweeps' waves in B7, built by the `engine` track once the platform's row 31 is answered. No engine row was added; the next is 32.

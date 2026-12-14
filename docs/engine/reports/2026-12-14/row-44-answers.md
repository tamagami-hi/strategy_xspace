# Answers to row 44's questions (rows 226 to 235), and the local review of round 7

The answers to `row-44-questions.md`, from the local session with the operator on 2026-12-14. Each names the rule it applies or changes.
- **The operator's own answer:** Q228.
- **The local session's answers:** every other row. They are settled from the records, the code on `round7` and beonedge's running stacks.
- **Rules:**
  - SIM-6 is restated again (Q228).
  - ENG-13's text now names the right release before.
  - The other rows change no rule. They apply rules 5 and 9, SIM-8, SIM-28, ENG-13, SPEC-6 and B4's rule that a replay equals its one-day run.
- **The work:** the fixes K1 to K6 at the end, the board's row 45. The next question row is 236.

## The release before

ENG-13 and the Q215 answer named `626e890cd` as the release before. On beonedge the live stack runs `0.1.1-dev.1281.gbf7394333` and the test stack `0.1.1-dev.1380.gb8ba1498a`.
- Both read instrument kinds through a `from_name` that knows six kinds and not `stock_option`, so ENG-13's reasoning stands.
- Its text now names `bf7394333`.

## The rows

### Stock-option rows (J1 to J3, ENG-13)
- **Q226: (b), and nothing to do (rule 9).** No kept database applied round 6's 0018.
  - The live stack runs `bf7394333` (2026-12-04) and the test stack `b8ba1498a` (2026-12-08). Both are older than `3834cf53` (2026-12-13), the commit that wrote the old 0018.
  - CI and the journeys make fresh databases.
  - So the edit to 0018 reached no database that keeps it. From now on 0018 is fixed: any further change is a new migration.
- **Q227: yes, once, as part of the seed step (SIM-8, ENG-13).**
  - Before Dhan's first file, a stock option's lot comes only from NSE's files (SIM-8). Without a re-read, those days stay without stock-option lots.
  - The seed step queues one re-read of every stored NSE file. Each day's read only adds what is missing and never changes a row it already wrote.
- **Q228: yes, as a delivery (the operator; SIM-6 restated).**
  - A stock future held to expiry settles by delivery, as a stock option in the money does.
  - Each side pays STT at 0.1% of settlement price × quantity, and the buyer of the shares pays stamp duty at 0.015%.
  - The rows are unverified and name their sources, and are checked against NSE's circular before the live deploy.
  - Re-runs change; stored results keep the charges they were run with.
- **Q229: take them as entered (ENG-13, rule 9).**
  - ENG-13 guards the automatic rollback, which happens before any admin can use the new release.
  - A row the admin enters afterwards is covered by the rollback note, which deletes every `stock_option` row first.
- **Checked (the review's low finding):**
  - A kind with no charge row at all for a component is not levied. One with rows but none in force on the day is unknown. This is the convention on `main` too.
  - Before the seed, a stock-option run has no lot, so the catalogue refuses it as not backtestable (PRJ-9) and no settlement reaches a charge.

### Candles (J4, J5)
- **Q230: keep it (no rule changes).**
  - The chain file's VIX column is the same FYERS series, one candle a frame (BAR-6).
  - Reading the `INDIAVIX` file instead would change nothing but the source's name, and stored results stay as they are.
- **Q231: no, a missing minute is unknown (rule 5).**
  - Rule 5 forbids a forward fill: a minute the `INDIAVIX` file lacks reads unknown, as the chain's VIX column does.
  - The day's VIX filter then follows its own rule: a day with VIX unknown at its point is not kept.
- **Q232: keep `volume_unknown` (rule 5, rule 9).**
  - An unknown names its cause.
  - An event's kind is free text the previous release reads and shows as it is, so a new kind breaks no stored run.

### Attribution (J8)
- **Q233: fix both; M&M waits for Q184's key form (rule 17).**
  - An option's kind follows the exchange classifier everywhere, as J8 now decides a leg's: `Holding::instrument()`, and margin's `kind_of`, which otherwise looks the position up as an index's SPAN contract.
  - A stock whose name is not capitals and digits (BAJAJ-AUTO, GVT&D, M&M, NAM-INDIA) reads its candles once Q184's key form lands (E4 T10, local). Until then `no_minute_file` stays, naming why.

### The replay (J9, J10)
- **Q234: yes, add it (SIM-28, B4).**
  - `POST /replays` takes an optional `run_id`. Optional, so the previous release's requests still work (rule 9).
  - The server checks the picked date against the run's daily rows:
    - A date the run holds opens from that day's source, with the run's settings.
    - A date it doesn't hold opens as the picker would open it without a run, and says so.
  - No new browser read.
- **Q235: keep each replayed day's own midnight (SPEC-6).**
  - A replay is one day, so the day's own start is where its event belongs.

## Fixes (row 45)

Tests first, each with its failing control (rule 12).

- **K1 (Q227).** The seed step queues one re-read of every stored NSE file.
  - **Test:** after the seed, an NSE day read before it holds its OPTSTK lots, and no earlier row changed.
- **K2 (Q228).** A stock future held to expiry is charged as a delivery, as J2 charges a stock option. The seed adds its delivery rows, unverified.
  - **Tests:** a long and a short stock future held to expiry, and one closed before it (unchanged).
- **K3 (Q231).** A minute the `INDIAVIX` file lacks reads unknown, not the previous minute.
- **K4 (Q233).** `Holding::instrument()` and margin's `kind_of` take an option's kind from the exchange classifier.
  - **Test:** a stock option's margin reads its own SPAN contract.
- **K5 (Q234).** `POST /replays` takes an optional `run_id`, and the server checks the date against the run's daily rows.
  - **Test:** a hybrid run's other date opens from its own source; a date outside the run opens without it.
  - `readsOnce` stays at 32.
- **K6 (review).** `crates/ssp-core/src/sim/settle.rs` is 402 lines after `796b8d66`. Split it under 400 (rule 14).

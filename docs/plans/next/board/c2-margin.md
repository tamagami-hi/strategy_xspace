# C2: SPAN margin, the evidence and the close (local)

**Milestone:** C2, stage C, in tally's ledger. 12 of 13 tasks have landed, and the code is all on `main` (live since 2026-11-24, `0.1.1-dev.986`).

**T10, evidence and close (after 15:45 IST on a trading day, when tickvault is idle; local only):**
- `docs/engine/next/span-margin-plan.md` §11, tasks 10 and 11, short of the operator's own calculator reading and the gate.
- A measured run on the test stack: example A over every day that has SPAN files.
- The run reports the days with a known margin, the unknown days and their causes, the peak margin, the time taken and `VmHWM`.
- It is written up in `docs/engine/reports/2026-12-12/`.
- The broker-calculator comparison waits for the operator's reading.

The cloud agent has nothing to build here; it needs the server's SPAN files and the test stack.

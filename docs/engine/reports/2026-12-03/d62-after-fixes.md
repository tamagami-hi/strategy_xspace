# D62 task 2: the engine's fixes, measured with the audit's commands

**2026-12-03, the `replayspeed` track.** "Before" is `main` at `c782f5c8`, "after" the same with task 2's commit; both release builds with line tables, on `falcon` (22 cores, another track's Rust build possibly beside it), over the temporary copy of NIFTY 2026-09-01 to 2026-12-02 described in [d62-replay-speed.md](d62-replay-speed.md). Every number is in [d62-after-results.json](d62-after-results.json).

## What changed

1. **Identical sub-expressions share one slot.** After `check` has listed the comparisons from each occurrence's own text, `expr::check::shared` merges every slot whose clock and operation, with its inputs already merged, print the same, and points the comparisons at the merged slots. The call's entry now steps the put's condition and the ladder once.
2. **A frame's pricing is worked out once.** `RunMarket::greek` keeps the latest frame's `FramePricing` on the strategy, by the frame's timestamp, so both sides of an ATM IV read, and every condition in that second, use one forward.

## Speed

| on `falcon` | before | after | |
| --- | --- | --- | --- |
| replay, seek 09:15 to the end, ONEBOOK | 1.571 s | 0.144 s | 10.9× |
| replay, the same, put alone | 0.293 s | 0.090 s | 3.3× |
| replay, `step` 3,600 s, ONEBOOK | 0.276 to 0.290 s | 0.027 to 0.034 s | |
| replay, seek back from the end to 15:00, ONEBOOK | 1.788 s | 0.130 s | |
| `check run` 2026-11-27, ONEBOOK / put (decoding included) | 1,982 / 810 ms | 720 / 622 ms | |
| `check run` 63 days, ONEBOOK / put, `run_ms` | 80,705 / 28,154 ms | 27,265 / 27,500 ms | 3.0× / 1.0× |

The replay rows are `d62-local-replay.py bench <onebook|put> 10` against a local `ssp-app` of each build; the runs are [d62-run63.sh](d62-run63.sh) `ssp-app-head head` and `ssp-app-fix fix`, back to back. ONEBOOK now costs the engine 1.6 times the put alone in a replay, where it cost 5.4 times. The 63-day run is now mostly decoding the archive, the same for both. Task 1's 125,750 ms for ONEBOOK's 63 days was measured while another build shared the machine; the 80,705 ms here is the same code at a quieter time, so only the pairs in this table are compared. The test stack still runs `0.1.1-dev.1196`, so its 2.35 s seek was not measured again; the same ratio would put it near 0.2 s.

## Results unchanged

- **Every file of both 63-day runs is byte-identical** before and after: `fills.parquet`, `trades.parquet`, `daily.parquet`, `equity.parquet`, `events.parquet`, `path.parquet`, `metrics.json`, `run.json` and the base view's three files (sha256 of each in the results file). They also equal the runs of `7d5ab7b5`, the code the test stack runs.
- **The test stack's run is matched:** the baseline's 280 fills equal those of the test stack's "ONEBOOK 2026-09-01 to 2026-12-02" (task 1), so the fixed build's do too.
- **A replay equals its run:** the fixed build's replays of 2026-11-11, 11-23, 11-27, 12-01 and 12-02 (the call traded on all but 11-27) gave exactly the run's fills for each day (`d62-local-replay.py fills <fills.parquet> <day>…`).
- **The levels stream is byte-identical:** the whole record after a seek to the end of 2026-11-27 (3,323,233 bytes) and of 2026-12-02 (3,060,939 bytes) is the same before and after (`d62-local-replay.py levels <prefix> <day>…`).

## Not changed here

The window functions were already incremental. The duplicated level lines and the replay page's per-event copy of every line are the `linesonce` track's files (task 1's "Open").

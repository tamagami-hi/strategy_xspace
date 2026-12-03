# D62: where a replay of the one-document spike pair spends its time

**2026-12-03, the `replayspeed` track, at `main`'s `7d5ab7b5` (the code of `0.1.1-dev.1196`, which the test stack runs).** The operator found the replay of NIFTY 2026-11-27 at 60x "a bit lagging or freezing" with their one-document strategy "Spike NIFTY put credit, then its call credit after a losing exit" (SPEC-17, `books: "per_side"`). This report measures it against the put alone and names the causes. Numbers are measured once, with the command beside each; every result is in [d62-results.json](d62-results.json).

## What was measured

- **The documents.** "ONEBOOK": the test user's saved "ONEBOOK Spike NIFTY put credit, then its call credit …", version 1, the operator's document. "Put alone": its side 1 as a plain `condition` entry, with the put's two legs, the put's ladder exit, the 50% overall premium stop and the exit at 15:10 (`put_spec` in [d62-replay-study.py](d62-replay-study.py), saved on the test stack as "REPLAYSPEED put alone …").
- **What the expressions hold.** The call's entry (1,126 characters) holds the put's whole entry condition 4 times (5 in the document with side 1's own) and the Fibonacci ladder twice (3 in the document with the put's exit). Each copy of the put's condition reads `atm_iv` three times (`spike("atm_iv", …)`'s input and two `atm_iv`), so a second of the document reads ATM IV 15 times where the put alone reads it 3 times, and steps 18 EMAs where the put alone steps 6.
- **Machines and data.** The test stack on `beonedge` (8 cores, `ssp-app:0.1.1-dev.1196.g626e890cd`, the archive's NIFTY day 2026-11-27, 23,100 seconds). `falcon` (22 cores) with a temporary copy of the 63 NIFTY chain days from 2026-09-01 to 2026-12-02, the test stack's registry log, market tables and admin rows, deleted after the study.

## Engine (server) causes

**1. Every repeated sub-expression is evaluated again each second.** `expr::check` gives each occurrence its own slot and `Evaluator::step` runs every slot; nothing in `expr/program.rs`, `check/mod.rs` or `evaluator.rs` shares identical slots. The 4 copies of the put's condition in the call's entry and the second ladder are each stepped every second.

**2. Each ATM IV read prices the whole chain twice.** `atm_iv` asks `Market::greek` for the ATM call's and the ATM put's IV; `RunMarket::greek` calls `greeks::frame_pricing` on each, and `frame_pricing`'s `forward_paise` walks every strike's call and put mid to find the forward. So a second of ONEBOOK computes the same frame's forward 30 times (15 reads × 2 sides) and the put alone 6 times; nothing keeps it for the frame.

The CPU profile shows cause 2 multiplied by cause 1 as nearly all of a run's busy time:

| where the run's busy stacks were (ONEBOOK, `falcon`) | share |
| --- | --- |
| `Strategy::evaluate` (the expressions) | 79% |
| `atm_iv` → `RunMarket::greek` | 76% |
| `frame_pricing` → `forward_paise` (the forward over every strike) | 57% |
| decoding the archive (zstd, `scan_day_axes`) | about 20% |
| `Lookback`, `Memory` (`ago`, `highest`, `last_when`) | not among the frames |

96 busy stacks from 80 `gdb` samples of `ssp-app check run` over 2026-09-01 to 2026-10-15 (`perf` is not allowed on either machine; [d62-pmp.sh](d62-pmp.sh) `<pid> 80 <out>`, folded by [d62-pmp-fold.py](d62-pmp-fold.py) into [d62-profile-onebook.txt](d62-profile-onebook.txt)). The window functions are already incremental: `Extreme` keeps a monotone deque, `Ago` drops what is older than its span and `LastWhen` holds one value, so they need no fix.

**What that costs, on the test stack** (the replay API from inside `ssp-test-worker`: `ssp_test.sh drive --file d62-replay-study.py -- study d62-replay-study.py bench <onebook|put> 2026-11-27 30`):

| replay of 2026-11-27 | ONEBOOK | put alone | ratio |
| --- | --- | --- | --- |
| open (warm-up included) | 0.76 s | 0.76 s | 1.0 |
| `step` 3,600 seconds, three calls | 0.39, 0.43, 0.38 s | 0.10, 0.10, 0.10 s | 4.0 |
| seek from 12:15 to the end | 1.20 s | 0.25 s | 4.7 |
| seek back from the end to 15:00 (a restart from 09:15) | 2.14 s | 0.47 s | 4.6 |
| seek from 09:15 to the end: **the engine's time for a whole day** | **2.35 s** | **0.51 s** | **4.6** |
| the same, per replayed second | 0.102 ms | 0.022 ms | 4.6 |
| play at 60x for 30 s: replayed seconds | 1,800 | 1,800 | |
| the app container's CPU while playing at 60x | 2.0% of a core | 1.2% of a core | |

The CPU is the container's cgroup `cpu.stat` sampled every 0.25 s over SSH ([d62-cpu-sampler.sh](d62-cpu-sampler.sh) `170`, cut by [d62-cpu-phases.py](d62-cpu-phases.py) at the study's marks). **At 60x the engine keeps pace with either document and uses 2% of a core:** play needs 60 replayed seconds a wall second, about 6 ms of engine time. **What the operator feels is every seek, rewind and long step:** the replay's one thread works through each second between, so a seek across the day holds the page's clock, the stream and the control's answer for 2.35 s with ONEBOOK against 0.51 s with the put alone, and a seek back restarts the day from 09:15.

**Per run day** (`falcon`, [d62-run63.sh](d62-run63.sh) `ssp-app-base base`: `ssp-app check run --archive … --registry … --admin … --data … --from 2026-09-01 --to 2026-12-02`): ONEBOOK's `run_ms` 125,750 ms against 44,356 ms for the put alone over 63 days (2.0 s and 0.70 s a day, decoding included), both with 50 days traded. On 2026-11-27 alone, 2,065 ms against 817 ms.
**The local copy is the test stack's run.** The baseline run of ONEBOOK on `falcon` gave the same 280 fills as the test stack's run "ONEBOOK 2026-09-01 to 2026-12-02" (`01a23866-c538-72a0-bf03-50ed587de9e2`), equal in every fill's id, second, leg, security, side, quantity, price, decision second and reason ([d62-compare-fills.py](d62-compare-fills.py), the test stack's fills read by `study d62-replay-study.py fills`). Task 2's before-and-after comparison on `falcon` is therefore a comparison with the test stack's run.

## The levels stream (D43)

From the same study's stream reader, ONEBOOK against the put alone on 2026-11-27:

| | ONEBOOK | put alone |
| --- | --- | --- |
| definitions | 55 | 27 |
| lines (a value each second) | 12 | 6 |
| `changes` lines (rungs, sparse) | 14 | 6 |
| first `levels` event (definitions) | 15,410 bytes | 5,881 bytes |
| each send at 60x (about 20 seconds, 3 sends a second) | 2,678 bytes mean, 3,815 most | 1,460 bytes mean, 2,341 most |
| the send after a seek from 12:15 to the end (11,699 seconds) | 1,747,202 bytes, 50,704 rung points | 958,806 bytes, 25,352 rung points |

The 14 rungs are `exit:0:0:right` (the put's ladder, 6 and its chosen), `entry:1:1:right` (the call's copy of the same ladder, 6 more with the same values) and `entry:1:2:left` (the `first_known(ago(…), 0)` default, 2). The call's crossing `entry:1:1` sends the same left and right lines as the put's exit `exit:0:0`. So 6 rung lines and 2 operand lines are sent twice. Sending them once needs the stream to name a line as another's copy and the page to read that, which touches `level_parts.rs` and the replay page's level files, both the `linesonce` track's (D61); this track does not change the stream.

## Browser causes

Playwright with Chromium (headless, 1280 × 800) against a local `ssp-app` (`main`'s code) on `falcon`'s copy of the data, signed in as the end-to-end admin ([d62-browser.spec.mjs](d62-browser.spec.mjs) with [d62-browser.config.mjs](d62-browser.config.mjs); `SPEED_STRATEGY=<onebook|put> SPEED_LINES=on SPEED_THROTTLE=6 playwright test -c d62-browser.config.mjs`). Each pass plays 30 s at 60x from 09:15, then 30 s from 14:30, then seeks to the end; frames are `requestAnimationFrame` gaps and long tasks the `longtask` observer.

| replay page, 60x | ONEBOOK | put alone |
| --- | --- | --- |
| default layout, lines off: frames a second, early and late; long tasks | 60, 60; none | 60, 59.7; one of 64 ms |
| every strategy line the layout's one chart offers turned on (2 for ONEBOOK, 1 for the put): the same | 60, 60; none | 60, 60; none |
| lines on, CPU slowed 6 times, early: long tasks | 1 (61 ms) | 1 (77 ms) |
| lines on, CPU slowed 6 times, late (arrays near 20,000 seconds): long tasks, total, longest | 9, 482 ms, 56 ms | 8, 500 ms, 83 ms |
| lines on, CPU slowed 6 times, the seek to the end: longest task | 169 ms | 111 ms |

**The browser keeps 57 to 60 frames a second with either document, even with the CPU slowed six times, and the two documents differ by little.** The page's cost grows with the day: `levelBook.ts`'s `appended` copies every line's whole array on each `levels` event, three times a second, so late in the day each send copies every line's 20,000 values. That is the same for both documents in kind, about twice the lines for ONEBOOK. It is not this track's to change (the `linesonce` track holds the level files and the Strategy MTM chart's data); it is listed under "Open" below.

## What task 2 fixes

1. **Identical sub-expressions share one slot** (cause 1): after `check` has listed the comparisons with each occurrence's own text, a pass merges slots whose operation, inputs and clock are the same, and points the comparisons at the merged slots. Each copy then costs nothing more, and the levels keep their labels.
2. **A frame's pricing is worked out once** (cause 2): `RunMarket::greek` keeps the latest frame's `FramePricing` on the strategy, by the frame's timestamp, so the ATM call and put, and every condition that second, use one forward.

Both leave every value as it was: the fills, trades and metrics of the 63-day runs must come out byte-identical, and a replay equal to its run.

## Open

- The duplicated level lines (6 rungs and 2 operand lines) and the page's whole-array copy on each `levels` event are the replay page's and the `linesonce` track's (D61).
- The browser figures are headless Chromium on `falcon`, with the CPU slowed by Chromium's own throttle to stand in for a slower machine; the operator's browser was not measured.

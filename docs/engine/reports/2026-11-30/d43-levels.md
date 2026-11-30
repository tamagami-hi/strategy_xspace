# The replay's levels, measured, 2026-11-30 (D43)

What [chart-levels](../../../completed/chart-levels/chart-levels.md) §6, §7 and §9 left to measure (rule 19): the size of the replay's `levels` event, a seek back with the record and without it, the memory the record holds, and the first draw's vertical stretch the operator reported.

**Where:** on `falcon` (22 cores), a debug build of `ssp-app` and the Python worker started as the journeys start them (`ui/tests/e2e/serve.sh`) on a throwaway database, over a local copy of the archive holding NIFTY 2026-11-05, 19,916 seconds on the replay's grid. Each figure was measured once, at the commit named.

## 1. The `levels` event

**The script:** `d43-levels-measure.sh` starts the app and worker, then `d43-levels-measure.mjs` signs in as the journeys' admin, saves the strategy named, and opens a replay of the day with it (`next_touch`, ₹5,00,000 capital). It seeks to the day's end once, then three times seeks back to the first second and forward to the end, timing each `seek` control; opens a stream for 1.5 s and keeps its first `levels` event, the whole record at the day's end; then seeks to an hour after the first second, plays at 60x for 10 s, and measures each `levels` event that follows. The command:

```sh
SSP_TEST_DATABASE_URL=… SSP_ARCHIVE_DIR=<an archive with NIFTY 2026-11-05> \
  sh docs/engine/reports/2026-11-30/d43-levels-measure.sh
SPEC_FILE=d43-levels-ladder.json … sh docs/engine/reports/2026-11-30/d43-levels-measure.sh
```

**The strategies:** `d43-levels-trailed.json`, the 09:20 short straddle with a 25% stop trailed 5% at each 10% and the 55-minute trailing exit `straddle("atm") crosses_above 1.02 * ema(straddle("atm"), 3300)`; and `d43-levels-ladder.json`, the same with the operator's ladder exit, `1.02 * first_known(…)` over the 89-, 55-, 34-, 21-, 13- and 8-minute EMAs.

| Strategy, commit | Lines | First event at the day's end | Its seconds, steps, marks | Events at 60x | Their bytes, mean and most |
| --- | --- | --- | --- | --- | --- |
| trailed, `2376b30` (task 5) | 2 (`book:mtm`, the trailing line) | 406,571 bytes | 19,316, 144, 1 | 24, 19.8 seconds each | 545, 577 |
| ladder, before the sparse rungs | 8 (6 rungs sent every second) | 1,607,418 bytes | 19,316, 164, 1 | 24 | 1,865, 1,987 |
| ladder, `0e6bf9e` (task 11) | 2 every second, 6 rungs only where they moved | 1,021,664 bytes | 19,316, 164, 1 | 24 | 885, 1,215 |

The plan's estimate was about 600 bytes an event and 0.7 MB for a full day's first event with three lines. The trailed strategy is within it; the ladder is above it on both counts, since its eight lines all move, even sent only where they do (open, §3).

## 2. A seek back, with the record and without it

The record off was a build of the same commit with the `record_levels` call taken out of `replay/attached.rs`, measured with the same script and the trailed strategy, then put back.

| Machine | Seek back to the day's end, record on | Record off |
| --- | --- | --- |
| quiet | 286 to 289 ms | 204 to 231 ms |
| under another track's build | 349 to 535 ms | 645 to 741 ms |

On the quiet machine the record adds about 70 ms to a whole day's re-run; under load the noise is larger than that difference.

**Memory:** after the seeks, the replay's `ssp-app` held 183.4 MB resident (`VmRSS`, equal to `VmHWM`) with the record and 177.0 MB without it, a debug build with one replay open. The plan's estimate was about 0.65 MB of record per session with three lines; a process's resident memory cannot separate that from the allocator's own growth, so it is read only as no more than 6.4 MB.

## 3. The first draw (task 10)

The operator saw a replay chart stretch vertically when first drawn. A Playwright probe read each pane's height and its price axis's labels at every animation frame from opening, and at first paint and two seconds later, on opening a day, a strategy's day and a seek, in both themes at 1280 by 800 and by 1200:
- **No pane changed height.** Only lightweight-charts' own first frame shows its 300 by 150 canvases before it sizes them, blank.
- **No price range moved** between first paint and two seconds later on the fixture.
- **The stretch is the first draw itself:** with a few flat bars the autoscale fits their tiny range. After a seek to 09:24:14 on the fixture day the spot chart's axis spanned 36 points (24,956 to 24,992), three bars filling the pane, and the range then grew as the day played.

The fix keeps a least price span on the main series (`ui/src/replay/charts/priceFloor.ts`): half a percent of the price on the spot, a future or a stock, five points on India VIX, ten on a straddle, an option or an IV, none on Strategy MTM or a condition's chart. `ui/tests/e2e/firstDraw.spec.ts` holds it: before the fix its axis labels spanned 36 points where it asks for at least 80% of the floor, about 100.

## 4. Open

- **The ladder's stream is above the plan's estimate:** 885 bytes an event at 60x, three a second, and about 1 MB for a full day's first event, against about 600 bytes and 0.7 MB. Each rung is sent only where it moved by a paisa, so what is left is the six EMAs moving most seconds. Rounding a rung to a coarser step would lose what the chart draws; nothing more is done until a page's load shows it matters.

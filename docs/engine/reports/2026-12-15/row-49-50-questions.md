# Rows 49 and 50's questions (rows 276 to 304)

The questions the cloud's build of board rows 49 (tally E8 T4, [round 10's review](round-10-review.md) findings) and 50 (tally E8 T5, [row 48's answers](row-48-answers.md)) met, for the operator and the local session. Each row says what the build does meanwhile; none is decided in code (rule 18). The next row is 305.

## Row 49

- **Q276: how a year's holidays are marked entered.** `exchange_holidays` stores dated rows only, so a year with no weekday holiday cannot be told from one never entered (N6). Should the admin record entered years (a table or a column beside SPEC-31's weekend sessions)? Meanwhile: a year counts as entered when it holds at least one holiday row; otherwise its session DTE reads unknown, naming the year.
- **Q277: SIGABRT as a memory end.** The worker names a child ended by signal 11 or 6 under its address-space limit "most likely exceeded its memory limit" (D4), since a dead child's peak cannot be read. Should signal 6 stay in that list? Meanwhile: both.
- **Q278: crossings on daily bars.** Every crossing's memory is reset at each session's start (N5), so a crossing on `1d` bars can never fire. Should a daily-bar crossing compare across sessions? Meanwhile: as on `main`, it never fires.
- **Q279: a repeated key after a seek back that hides its fill.** N3 keeps only booked answers; a key whose fill lies after the replay's second answers `ahead_of_replay`, naming both seconds, until the replay reaches it, then repeats the fill. Is that wanted, and should that refusal join the book's `refused` list? Meanwhile: as described, not listed.

## SPEC-29: ATM off the axis

- **Q280: a chain with one listed strike.** It has no gap to measure. Meanwhile: ATM is unknown unless the spot equals that strike.
- **Q281: an entry frame whose spot is off the axis.** Should it be retried at the next frame, as RA-E6 retries `no_spot`? Meanwhile: it settles at once under `on_unresolved_leg`, named `atm_off_axis`.
- **Q282: stored per-minute tables.** The market table's ATM straddle and the daily ATM IV close on `beonedge` were written under the old rule. Rewrite them? Meanwhile: kept; new rows follow SPEC-29.

## SPEC-30: untraded contracts and cancelled entries

- **Q283: rule 9 and `entry_cancelled`.** The previous release's fills and trades readers refuse an exit reason they don't know, so they cannot read a run that holds `entry_cancelled`. Should writing it wait a release? Meanwhile: written, as row 259 says.
- **Q284: futures at day volume 0.** Should a future's LTP also read unknown to breakouts and conditions? Meanwhile: options only, as the decision names.
- **Q285: straddles.** `straddle()`, straddle bars and spike's minute rows still read an untraded leg's LTP. Should SPEC-30 cover them? Meanwhile: unchanged.

## SPEC-31: session DTE

- **Q286: where else a full weekend session counts.** Candidates: the market-hours hold, `is_trading_day`, margin's session counts, SPEC-23's annualisation, lot coverage, the test stack's copy. Meanwhile: session DTE only.
- **Q287: the worker's DTE charts.** Should DTE × weekday and the conditional `mean_dte` follow the session basis? Meanwhile: calendar days. (Stored `dte_nearest` and trades' `dte` stay calendar, since the worker reads them to find the expiry; run.json adds `trade_session_dte`, and a session run made before reads its trades' session DTE unknown until rerun.)

## SIM-30: freeze quantities

The freeze quantity is `MaxTradQty` − 1, from NSE circulars 53/2021 (NSE/FAOP/49118, orders above the limit freeze) and 168/2026 (NSE/FAOP/77683, NIFTY 1,800 from 2026-12-01), named in simulator.md §6.
- **Q288: a hand row against later imports.** A hand row stands on its own date; a later imported day with another figure takes over from that day. Should a hand row win over imports from its date on? Meanwhile: the later row wins.
- **Q289: contracts that disagree.** When contracts of one underlying and kind give different `MaxTradQty` on a day, nothing is entered and the pair is listed as unknown, so the earlier row stays in force. Mark the freeze unknown (a schema change) or take the smallest? Meanwhile: the earlier row stands.
- **Q290: imported rows verified.** They are entered verified, as the same file's lot rows are. Should they start unverified? Meanwhile: verified.
- **Q291: every underlying in the file.** The import enters about 450 underlyings, not only those the archive holds. Acceptable? Meanwhile: all.

## SIM-31 and SIM-32

- **Q292: SIM-32 was already true.** A position whose exit waits was already valued in the overall MTM, at its mark; the round pins it with two tests and no code change. Did Q261's "not valued meanwhile" mean something else, such as the stretch after the strategy's end where no overall rule is judged? Meanwhile: pinned as described.
- **Q293: VIX as a stale source.** SIM-31 holds a decision on a stale chain or index file, not on a stale India VIX frame. Should VIX count? Meanwhile: no.
- **Q294: `held_decisions` on candle runs.** Candle runs write `held_decisions: []`. Leave the field out instead? Meanwhile: written empty.

## SIM-33: the candle path and the tick

- **Q295: the worker's `cost_sensitivity`.** It reads no ticks, so with a percentage set it now disagrees with the view wherever a moved option price was off its tick, and reports its levels unknown with a reason. Should the view carry each fill's tick, or the worker read `sale_floors.json`? Meanwhile: unknown, said in analytics-plan.
- **Q296: series no leg holds under `adverse`.** Which order do the spot, India VIX and contracts no leg holds take at the extreme frames? Meanwhile: low first.
- **Q297: `low_first` and `high_first`.** Keep them as fixed spot-led orders beside `adverse`? Meanwhile: kept.
- **Q298: a stored `colour`.** A queued job's or a run-day replay's stored `colour` runs as `adverse`, a finished run keeps the name "colour", and a new request naming it is refused (`PATH_WITHDRAWN`). Right? Meanwhile: as described.
- **Q299: minute VWAP on candle frames.** It takes the s+45 frame as the minute's price, which now depends on the path order. Wanted? Meanwhile: as built.
- **Q300: futures and equity ticks.** No tick is known for them, so their percentage moves stay unrounded. Wanted? Meanwhile: unrounded.
- **Q301: per-second runs and `sale_floors.json`.** Per-second runs write none, so a later adjustment of a per-second stock option rounds on the 1-paisa fallback, now for purchases too. Write the file for per-second runs? Meanwhile: the fallback.
- **Q302: what "both roundings recorded" holds.** Each option fill's tick and source are recorded for both sides. Should the rounded amount per fill be recorded too? Meanwhile: tick and source only.

## Not run here

- **Q303: journeys.** Playwright cannot run in the cloud. The journeys these rows touch were read, not run, and none was edited: `tableFill` ("Holidays, empty": the page now has a second empty panel below, so its fill measurement needs a run), `admin`, `look-adminlook`, `readable`, `upkeep`, `menu` and `marketOpen` (SPEC-31's weekend sessions); `resultColumns`, `steady`, `pages`, `unknowns` and `readsOnce` (Session DTE and the gap note); `simulator` (N2, N3, PRJ-20); `arriving`, `straddleVwap`, `levels`, `firstDraw`, `books`, `replayCharts`, `legendRoom`, `candleDay` and `builder` (SPEC-29); `support.ts` and `arriving` (SIM-31's event kinds, selected by value). Please run them before landing.
- **Q304: beonedge's first import.** SIM-30's import reads every stored day once for its freeze quantities at the first start (`nse_freezes_read`). The real NSE file could not be read here (the fixture carries the operator's figures of 2026-12-14). Please check its first read on the test stack.

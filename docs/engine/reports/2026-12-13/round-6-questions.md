# Round 6's questions (rows 215 to 225)

The questions round 6's build met, for the operator and the local session. Rows 207 to 214 are answered in [round-6-answers](round-6-answers.md). Each row says what the build does meanwhile; none is decided in code (rule 18). Rows 215 to 220 were sent on 2026-12-13 as they came up; rows 221 to 225 come from H1 and H3. The next row is 226.

## Stock options (Q186)
- **Q215: a rollback after migration 0018 (rule 9).** Migration 0018 lets `lot_sizes`, `charge_rates` and `lot_days` hold `stock_option` rows, and the lot refresh writes them from Dhan's OPTSTK rows. The previous release's `InstrumentKind` does not know the name, so after a rollback it fails to read those tables while such a row exists. Accept the hazard, or hold the rows (the import and the seed) until this release is out? Meanwhile: built, and named as a rollback hazard in containers-and-deployment.md.
- **Q216: STT on a stock option's exercise.** A stock option is settled by delivery, and its STT on exercise is seeded as an index option's. Is that right? Meanwhile: the seed rows are unverified and name their source.
- **Q217: NSE's lot import and stock options.** The admin's NSE import (`fo_mktlots`, `lot_nse.rs`) reads no OPTSTK rows; only Dhan's daily refresh writes stock-option lots. Should NSE's import read them too? Meanwhile: Dhan's rows only.

## Stocks on candles (Q187)
- **Q218: `vwap(bar(spot))` for a stock strategy with an option leg.** It reads the chain's spot, which carries no volume, so it reads unknown. Should it read the equity's own minute volume, as a stock strategy without an option leg now does? Meanwhile: unknown, with its cause.
- **Q219: a VIX `origin` on a stock strategy.** One that names another underlying's VIX (`"origin": "NIFTY"`) is still refused ("reads India VIX from its own chain file's candles"). Now that India VIX comes from its own minute file, should it be taken? Meanwhile: refused.

## Hold-outs (Q201)
- **Q220: a hold-out's spend and a held trade.** A spend applies no embargo or purge, in any data mode, while http-api.md says a spend purges. Should a spend purge a trade held past the hold-out's end, or should the doc say it does not? Meanwhile: no purge, the doc as it was.

## Attribution (H1)
- **Q221: an adjustment's slippage in the attribution.** Q208 puts an adjustment's slippage deduction "in the part the Greeks don't explain". The adjustment reads the base view's Greek parts and residual, kept to its days, and its slippage percentage and charges stay below the gross, as `adjust` moves only the net. Should the slippage instead be added to the residual? Meanwhile: the residual is the base view's.
- **Q222: a stock or future leg on a candle day.** Only the index chain's 1MIN file is read, so a stock or future leg there reads unknown, `not_in_chain_file`. Should it read its own minute file (FUTURES, EQUITY)? Meanwhile: unknown, with that cause.

## The candle-day replay (H3, SIM-28)
- **Q223: a stock strategy on a candle day.** The replay refuses it with 422 ("a stock strategy does not follow a candle day in the replay yet"); the stock walker is now shared, so it can be built. Should it follow one? Meanwhile: refused.
- **Q224: a day opened from a hybrid run.** It opens from the archive with the run's per-second fill model, so a day only the candles hold cannot be opened from such a run. Should the day's source follow the run's daily `data_source` (one more read on the run → replay path, which readsOnce.spec.ts holds to 32) or the run's `candles.prefer`? Meanwhile: the archive's days.
- **Q225: the DTE event.** A run inserts a DTE event when the strategy names no expiry DTE; a replay, per second or on candles, does not show it. Should a replay show it? Meanwhile: not shown, as per second.

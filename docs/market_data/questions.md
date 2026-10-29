# The market data library: open questions

**Questions are collected, not asked** (RULES.md rule 18). Work continues past an unknown by taking the conservative reading, recording it here, and adding a row. Nothing in this list may silently become a default. **Row numbers are one sequence across every group's file and are never reused** (the last used is 27, 2026-10-29; the next is 28). When the operator answers, the decision goes into [decisions.md](decisions.md) citing the row's number, and the row leaves this list.

Answered on 2026-10-29: rows 9 (CACHE-2), 10 (CACHE-3), 11 (REP-2), 12 (BAR-2, BAR-3), 13 (SID-2), 14 (SRC-5), 15 (the engine's SIM-4), 16 (BAR-2), 17 (SRC-6); later the same day rows 18 (BAR-4), 19 (FEED-3) and 25 (the engine's ENG-8: the risk-free rate is the repo rate, entered by the admin).

| # | question | conservative behaviour meanwhile |
| --- | --- | --- |
| 27 | **Today's OHLC in the market data API.** The API serves OHLC by default (FEED-1), and today's session is served while it is captured (FEED-3), but tickvault's candles for a day exist only once it has downloaded them, and whether it does so during the session is not known. Should the API build today's bars from the live seconds (labelled *derived*, as BAR-3 labels a strategy's bars), or serve only per-second data for today? | Per-second data only for today. An OHLC request reaching into today returns the candles up to the last day that has them and says that today has none yet. |

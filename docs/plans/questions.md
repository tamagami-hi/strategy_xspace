# The platform: open questions

**Questions are collected, not asked** (RULES.md rule 18). Work continues past an unknown by taking the conservative reading, recording it here, and adding a row. Nothing in this list may silently become a default, and nothing here can place an order (RULES.md rule 1). **Row numbers are one sequence across every group's file and are never reused** (the last used is 30, 2026-10-30; the next is 31). When the operator answers, the decision goes into the group's decisions file citing the row's number, and the row leaves this list.

Answered on 2026-10-29: rows 2 (STK-4), 3 (STK-5), 4 (DEP-6), 6 (the market data library's FEED-1), 7 (the engine's SIM-1 to SIM-3); later the same day rows 8 (PRJ-7), 21 (ACC-5), 22 (the engine's ENG-2 and PY-1: no user runs code, so no sandbox for outsiders is needed) and 1 (REL-4: private for now).

| # | question | conservative behaviour meanwhile |
| --- | --- | --- |
| 30 | **Which exchange's session holds work** (PRJ-6). `market_sessions` has F&O rows for NSE and for BSE, today with the same hours, and `exchange_holidays` takes a row per exchange. Should the hold follow NSE's session alone, BSE's alone, or either? And should a holiday listed for one exchange alone release it? | Work is held while either exchange's F&O session in force is open on that exchange's trading day, so a holiday listed for one exchange alone still holds work through the other's session, and a weekday with no `fo` row in force for an exchange is held all day ([architecture](next/architecture.md) §3). `ssp-core::calendar` answers it from A2; the job runners hold from A6. |

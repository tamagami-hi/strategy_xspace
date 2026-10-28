# The strategies

Each strategy's documents live in its own folder here, the way blackbox_trage keeps one folder per algorithm. What every strategy shares (the platform's decisions, the manual, the reports) is in `docs/plans/`, `docs/manual/`, `docs/completed/` and `docs/reports/`; the market data they all read is [docs/market_data/](../market_data/README.md).

| strategy | status | front page |
| --- | --- | --- |
| none yet | the first is row 8 ([the platform's questions](../plans/questions.md)) | |

## How a strategy's folder is kept

- **`README.md`,** its front page: what it trades, its status, what to read for which work.
- **`decisions.md`, `questions.md` and `build-log.md`,** its own. **Its rules and its risk model are its own:** no strategy's rules govern another's (RULES.md, "Whose rules these are"). Its decisions carry a prefix of its own, recorded in [the platform's decisions](../plans/decisions.md) map; its question rows continue the one sequence across every group.
- **`next/`,** its plans decided or open and not built; **`completed/<topic>/`,** its plans once built, moved with `git mv`.
- **`reference/`,** facts from outside that only it needs (a paper, a broker's rule, a contract specification).
- **`reports/<date>/`,** what a backtest or a live session showed; never rewritten.
- The source mirrors it: `src/strategies/<strategy>/`.

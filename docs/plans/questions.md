# The platform: open questions

**Questions are collected, not asked** (RULES.md rule 18). Work continues past an unknown by taking the conservative reading, recording it here, and adding a row. Nothing in this list may silently become a default, and nothing here can place an order (RULES.md rule 1). **Row numbers are one sequence across every group's file and are never reused** (the last used is 27, in [the market data library's](../market_data/questions.md); the next is 28). When the operator answers, the decision goes into the group's decisions file citing the row's number, and the row leaves this list.

Answered on 2026-10-29: rows 2 (STK-4), 3 (STK-5), 4 (DEP-6), 6 (the market data library's FEED-1), 7 (the engine's SIM-1 to SIM-3); later the same day rows 8 (PRJ-7), 21 (ACC-5) and 22 (the engine's ENG-2 and PY-1: no user runs code, so no sandbox for outsiders is needed).

| # | question | conservative behaviour meanwhile |
| --- | --- | --- |
| 1 | **Is the GitHub repository private or public, and may the hostname be in it?** env_home's repository is public, so its subdomain is a random name kept out of git (its A10). This one's name, `strategyspace.beonedge.in`, was chosen by the operator and is in the docs and the edge templates. | The repository was created **private** (REL-4). The hostname is written as chosen, and no secret is ever committed. Before it goes public, decide whether to move to a random subdomain the way env_home did. |

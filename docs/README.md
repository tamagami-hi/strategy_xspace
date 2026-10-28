# docs

Only documents that describe this project as it is, or that it was verified against, live here. [RULES.md](../RULES.md) governs how they are kept (rule 21: update them after every change lands). For the project itself, [plans/decisions.md](plans/decisions.md) comes first, then the build logs, the `git log` bodies, the questions, the plan, `completed/` and `manual/`.

**The documents are grouped the way blackbox_trage's are** (DOC-1): what the platform shares, the market data library every strategy reads, and one folder per strategy.

| folder | group | status | holds |
| --- | --- | --- | --- |
| [plans/](#plans-active) | the platform | **active** | the platform's living authorities: decisions (with the map of every group's file), questions, the build log, the plan, and `next/` for the platform's work decided but not built |
| [manual/](#manual-operating) | the platform | **current** | how the platform is deployed and operated; grows with the code |
| `completed/` | the platform | **built** | the platform's plans once built, moved from `next/`; empty |
| `reports/` | the platform | findings | platform-wide checks of the VPS or a release, one folder per day; empty |
| [market_data/](market_data/README.md) | **the market data library** | proposed | its decisions, questions and build log, tickvault's format, the 2026-10-28 archive survey, the replay store and security-id plans |
| [strategies/](strategies/README.md) | **the strategies** | none yet | one folder per strategy, each with its own `decisions.md`, `questions.md`, `build-log.md`, `next/`, `completed/`, `reference/` and `reports/` |

**Moving a document.** When a plan in a `next/` folder is built, `git mv` it to the same group's `completed/<topic>/`, update its status line and the index that lists it (this file, or the group's front page), and name the commits in the group's build log. A report is never rewritten.

## plans/: active

| document | what it is for |
| --- | --- |
| [decisions.md](plans/decisions.md) | **What is decided for the platform,** and **the map of every group's decisions file.** PRJ the platform, SAF safety, STK the stack, DEP deployment and the edge, REL releases and CI, DOC the documents. Read whole at the start of every session, then the group's file. |
| [questions.md](plans/questions.md) | **What is open for the platform,** rows 1 to 4 and 6 to 8: the repository's visibility, the dashboard's framework, a database, the resource budget, the stream's source, the fill and charge model, the first strategy. Each with what is done meanwhile. |
| [build-log.md](plans/build-log.md) | **What is built,** newest last: P0, the foundations; P0a, the VPS provisioned; P0b, the remote. |
| [strategy-space-plan.md](plans/strategy-space-plan.md) | **The plan:** phases 0 to 7, what each carries, the rows each waits on, and its gate. |

`plans/next/` holds the platform's plans decided or open and not built; it is empty. The market data library's plans are in its own `next/`.

## manual/: operating

| document | what it covers |
| --- | --- |
| [containers-and-deployment.md](manual/containers-and-deployment.md) | The box as verified on 2026-10-28, the three directories that need sudo, the tunnel rule, DNS, the nginx site, the Cloudflare Access application, and the first deploy. |
| [../release_manager/README.md](../release_manager/README.md) | The release pipeline and `status.sh`. |
| [../release_manager/stacks/strategy_space/APP_GUIDE.md](../release_manager/stacks/strategy_space/APP_GUIDE.md) | Operating the stack on the VPS by hand: what runs, its mounts, rebuilding the replay store. |

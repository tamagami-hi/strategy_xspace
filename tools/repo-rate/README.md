# repo-rate

RBI's policy repo rate, read once a week from RBI's own Weekly Statistical Supplement (WSS) Table 5, "Ratios and Rates", on the DBIE portal. StrategySpace's Black-76 IV and Greeks need the rate in force on every day (the admin table `risk_free_rates`). This tool only collects the evidence and works out each change's date; **it writes nothing into StrategySpace.** Getting `changes.json` into the admin table is a separate app change, the operator's to decide.

## The source, and what the tool does not do

`www.rbi.org.in` answers HTTP 418 to automated clients, so the tool never visits it. It makes one plain page visit to DBIE, `https://data.rbi.org.in/DBIE/#/dbie/wssreport5`: the page WSS's table list opens for Table 5 (Publications, Weekly Statistical Supplement, 5 Ratios and Rates). It waits for the table's weeks, presses the page's own **Export** button (page-wise export: the newest 50 weeks as an xlsx) and saves the file. It does nothing a user of the page would not do: no changed user agent, no stealth plugin, no virtual screen, no call to the portal's services behind the page. If the page answers an error status, shows a challenge or never shows the table, the run says so once, keeps what the page showed in `<out>/.last-failure/`, and exits 1. **It never retries.**

## Running it

From this folder, after `npm ci`:

```
node fetch.mjs [--out <folder>] [--file <xlsx>] [--headed]
```

- `--out` defaults to `/srv/data/STRATEGY_SPACE/rates/repo/`.
- `--file <xlsx>` reads a file you downloaded and makes no visit, as span-fetch's `--zip`. It takes DBIE's Table 5 export, or the WSS publication's own Table 5 (`5T_<date>….XLSX`, five weeks beside a year-ago column, which is left out).
- `--headed` opens a visible browser to watch a run. Headless is the default, and DBIE served it on 2026-12-08 (REPORT.md).

`npm test` runs the tests. They read the real files in `tests/fixtures/` and a local fake page, never RBI.

## What one run does

1. It reads one file: the visit's export, or `--file`.
2. It keeps the file as `files/<sha256>.xlsx` and appends one line to `observations.jsonl`: `observed_on` (the run's date in India), `week_ended` and `policy_repo_pct` (the newest week with a rate), `source_url` (the page, or the `file://` path), `fetched_at`, `sha256`.
3. It reads every file kept, in the order first observed, into one series of weeks, and writes `changes.json`: one row for each week whose rate differs from the week before it, `{"rate_pct","effective_from","basis","evidence"}`. A week the tables leave blank (`-`, `..`) is left out, never filled.
4. A change is dated from `mpc-dates.json`: when exactly one MPC decision date lies after the last week at the old rate and up to the first week at the new one, `effective_from` is that date and `basis` is `mpc_decision`. DBIE's tables from 2021 show a decision taking effect on the Friday of its own week (2022-08-05, 2022-09-30, 2025-02-07, 2025-06-06 and 2025-12-05 are Fridays, and those weeks already show the new rate). Otherwise `effective_from` is null and `basis` is `unknown_date`:
   - no date between: an off-cycle move, or a date missing from the list. Add RBI's decision date, with its press release, to `mpc-dates.json`, and the next run dates it;
   - more than one date between: weeks are missing from the files kept (a run missed for more than 50 weeks). Read the missing weeks with `--file`, or enter the row by hand.
5. Two kept files that disagree on a week's rate are a revision by RBI: the run names both and stops before writing `changes.json`.
6. When `mpc-dates.json` holds no date after today, it warns: add RBI's next decision dates.

| what happened | exit |
| --- | --- |
| no change, or every change dated | 0 |
| refused, a challenge, a timeout, no download, an unreadable file, a bad argument | 1 |
| a change with `unknown_date`, or two files that disagree: one line says to enter the row by hand | 2 |

`evidence` names the previous rate, the two weeks either side with the sha256 of the file each came from, the decision dates between them and the cited source of the one used.

## mpc-dates.json

RBI's announced MPC decision dates, the last day of each meeting, each with `source` (the RBI press release) and `check` (how the date was checked against RBI's own data, for the reader only). It holds 2022 to the decision of 2027-02-05, the last of RBI's schedule for 2026-27. Every rate change in DBIE's weekly table from 2021 to 2026 falls between two weeks that hold exactly one listed date, and a test checks that over the table as read on 2026-12-08. The dates without a rate change could not be checked from here, since `www.rbi.org.in` answers 418; their `check` says so. RBI publishes the next year's schedule in March: add its dates then, with the press release.

## Installing it on beonedge

The operator does this. It runs in the same image as span-fetch, `mcr.microsoft.com/playwright:v1.63.0-noble`, which matches the pinned `playwright` 1.63.0. It is headless, so unlike span-fetch it needs no desktop session or graphics card. The container is `ssp-repo-rate`, capped at 1 CPU and 1 GiB.

Once, from this folder on your machine:

```
rsync -a --exclude node_modules ./ beonedge:/srv/dev_stack/STRATEGY_SPACE/repo-rate/
```

Once, on `beonedge`:

```
docker run --rm --name ssp-repo-rate --user 1000:1000 -e HOME=/tmp -v /srv/dev_stack/STRATEGY_SPACE/repo-rate:/tool -w /tool mcr.microsoft.com/playwright:v1.63.0-noble npm ci --omit=dev
```

The output goes to `/srv/data/STRATEGY_SPACE/rates/repo/` (`REPO_RATE_OUT` names another), under the folder span-fetch's install gave uid 1000. One run by hand, which is also the first check that DBIE serves `beonedge` headless:

```
/srv/dev_stack/STRATEGY_SPACE/repo-rate/run-in-container.sh
```

A file you downloaded yourself: put it in the output folder and run `run-in-container.sh --file /out/<name>.xlsx`.

If DBIE refuses `beonedge` headless, the run exits 1 and says so. A visible browser on the desktop, as span-fetch's `run-on-screen.sh` gives it, would be the next thing to try; it is not built, and nothing gets round a refusal.

The WSS is published on Fridays with the week ended the Friday before, and DBIE's Table 5 then reaches that week (on Monday 2026-12-08 it reached 2026-11-27). The crontab line, 10:00 IST every Saturday, the day after publication, in `beonedge`'s crontab since 2026-12-25 (the operator's word); StrategySpace reads changed files by itself, within a minute while no session is open and otherwise after the close:

```
0 10 * * 6 /srv/dev_stack/STRATEGY_SPACE/repo-rate/run-in-container.sh >> /srv/dev_stack/STRATEGY_SPACE/repo-rate.log 2>&1
```

Look in the log for `enter this row by hand` (exit 2) and `warning: mpc-dates.json holds no MPC decision date`.

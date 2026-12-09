# repo-rate: report of 2026-12-08

## The DBIE path used, and why

**Path:** `https://data.rbi.org.in/DBIE/#/dbie/wssreport5`, then the page's own **Export** button.

- This is the page DBIE opens when a user picks Publications, Weekly Statistical Supplement, 5 Ratios and Rates.
- It opens directly in one visit. Its table lists the weeks newest first, with a "Policy Repo Rate" column, 50 weeks to a page.
- **Export** (titled "Page-wise export") downloads those 50 weeks as `WSS Table No. 05 _ Ratios and Rates.xlsx`. The week dates are real spreadsheet dates and the rates are numbers.

**Why this path:**

- It is one page visit and one press of a button a user would press. The file is RBI's own, kept with its sha256.
- 50 weeks a file overlap every earlier run, so a missed week or two costs nothing.

**What was looked at and not used:**

- **The WSS publication's own Table 5** (`5T_<date>….XLSX`, the operator's samples): it lives on `www.rbi.org.in`, which answered HTTP 418 here too. `--file` reads it.
- **The DBIE home page ticker** ("Policy Repo Rate : 6.00%"): it carries no week. Its date appears only in the portal's service response, not on the page.
- **The services behind the page** (`REPORTS_getWSSReport` and the rest): they are not what a user uses, so the tool never calls them.
- **SDMX Data Query:** not needed once Table 5's export worked.

**DBIE did not refuse automation.** A plain headless Chromium, with Playwright's defaults and no changes, got HTTP 200, the table and the download. Nothing was spoofed or worked around.

## One real run, from this machine, headless

`node fetch.mjs --out .temp/milestones/phase-d/reporate/live`, Playwright 1.63.0's headless shell, 2026-12-08 08:27 IST, 9.8 s:

```
repo-rate: page opened: https://data.rbi.org.in/DBIE/#/dbie/wssreport5
repo-rate: file saved: WSS Table No. 05 _ Ratios and Rates.xlsx
repo-rate: WSS Table No. 05 _ Ratios and Rates.xlsx: 50 weeks, 2025-12-12 to 2026-11-27, sha256 685452497aa7fe8202a2bd6a0f02672b57459e120baac608374b5511cd6face4
repo-rate: policy repo rate 5.50% in the week ended 2026-11-27
repo-rate: warning: mpc-dates.json holds no MPC decision date after 2026-12-08; add RBI's next dates with their press release
repo-rate: 5.50% from 2026-10-07, the MPC decision
exit 0
```

- **`observations.jsonl`:**
  - observed_on 2026-12-08
  - week_ended 2026-11-27
  - policy_repo_pct 5.5
  - source_url the page
  - sha256 `685452…face4`
- **`changes.json`:** one row: 5.50 from 2026-10-07, basis `mpc_decision`, between the weeks ended 2026-10-02 (5.25%) and 2026-10-09 (5.50%), citing prid 63742.

**What this means for the live rows:**

- **5.25% from 2025-12-05 and 5.50% from 2026-10-07 agree with RBI's own table.** Every week from 2025-12-12 to 2026-10-02 reads 5.25%, and every week from 2026-10-09 reads 5.50%.
- **The 6.00% of 2026-12-04 is not in Table 5 yet.** Table 5 reaches only the week ended 2026-11-27. The DBIE home page already shows 6.00%.
- **The first Saturday run after the 2026-12-04 week is published should add 6.00% from 2026-12-04, dated by prid 64116.**

**Byte-identical data still gives a new file each week.** An earlier export of the same day had sha256 `bc00960d…3f68` (now `tests/fixtures/dbie-wss5-export-2026-12-08.xlsx`). DBIE builds the xlsx on each press, so each run keeps one new file of about 73 KB.

**The run on `beonedge` is not tried.** DBIE served this desktop headless; whether it serves `beonedge`'s address the same way is the operator's first manual run (README).

## mpc-dates.json: what is cited and what is checked

**It lists 28 decision dates from 2022-02-10 to 2026-12-04.** The 2022 additional meeting of 2022-11-03 is left out: it took no rate decision.

**Checked against RBI's own data, ten rate changes:**

- I read DBIE's visible Table 5, pages 2 to 6, the weeks from 2021-02-26 to 2025-12-05, once by paging the same page. It is kept as `tests/fixtures/dbie-wss5-visible-2021-2025.json`.
- Every one of its ten rate changes lies between two weeks that hold exactly one listed date: 2022-05-04, 06-08, 08-05, 09-30, 12-07, 2023-02-08, 2025-02-07, 04-09, 06-06 and 12-05. A test proves it.
- On a Friday decision (2022-08-05, 2022-09-30, 2025-02-07, 2025-06-06, 2025-12-05), that week already shows the new rate. So the window is after the last old week and up to the first new one.
- **2026-10-07 is checked the same way.**
- **2026-12-04** is the date the DBIE home page gives its 6.00%.

**Not checked, and written down as such in each entry's `check`:**

- **The sources of the meetings with no rate change**, and Feb 2026, are RBI's press releases named by title and meeting dates from what I know. They were not read here: `www.rbi.org.in` answers 418 (my one plain fetch of prid 63742 got 418, and nothing more was tried), and web search was unavailable in this session.
- **Only 63742 and 64116 have press-release numbers (prids)**, and those came from the brief.

**Missing, for the operator to add:**

- The meetings of April, June and August 2026. No change happened at them (Table 5 is flat at 5.25% through those months), so nothing is mis-dated meanwhile.
- Every date after 2026-12-04. **So every run warns now**, as the brief asks, until the next decision dates are added.

## Choices made (the builder's)

**The WSS publication's year-ago column is left out of the series.**

- Its first column is the same week a year earlier.
- Comparing it with the next week would hide any round trip in between: for example, 5.50 in Nov 2025 and 5.50 in Oct 2026, with the 5.25 between unseen.
- It is checked to be at least 300 days before the next column, or the file is refused.

**`changes.json` is recomputed on every run from every kept file**, in the order the files were first observed. A week's evidence cites the first file that held it.

**When files disagree on a week, the run exits 2 and does not touch `changes.json`.** Two kept files giving one week different rates means RBI revised it.

**More than one decision date between two weeks gives `unknown_date`, as zero dates does.** That happens only when weeks are missing. One exit, 2, covers both, with different words.

**Exit 2 repeats on every run until it is resolved.** The fix is to add the off-cycle decision date to `mpc-dates.json`, or to supply the missing weeks with `--file`. Nothing else silences it.

**Headless in the container; `--headed` exists only for watching.** `run-in-container.sh` gives no display, so unlike span-fetch it needs no desktop session.

**XLSX is read by a small reader of its own (`xlsx.mjs`, on `yauzl` as span-fetch uses), with no new dependency.** It reads the one worksheet, shared and inline strings, and numbers.

## Tests

`npm test` in `tools/repo-rate`: **56 tests, 56 pass, 0 fail, 5.6 s.** Node 24.22.2. Browser tests use Playwright's headless shell v1243, installed into `~/.cache/ms-playwright` for this.

**What the tests read:**

- **Real files:**
  - the operator's two WSS samples (`wss-t5-2026-12-04.xlsx`, `wss-t5-2026-10-30.xlsx`, the second also from `~/Downloads`);
  - a real DBIE export;
  - the visible 2021–2025 table.
- **Built workbooks** for the edge cases.
- **A local fake DBIE page** for the browser:
  - a table with Export;
  - an HTTP 418;
  - a challenge;
  - a page that never shows the table;
  - no Export button;
  - an Export that downloads nothing.
- **No test touches RBI.**

**Each test has been seen failing on its assertion.**

- 64 hand mutations of the code and of `mpc-dates.json` were applied one at a time. The suite ran after each, and the file was restored.
- Every one of the 56 tests failed under at least one mutation. Three examples:
  - counting the year-ago column;
  - making the MPC window closed at its start;
  - retrying the page once.
- **Two controls needed a second pass:**
  - the first date-check mutation did nothing, because of operator precedence (`false && a || b`); it was redone;
  - "a challenge stops at once" had no mutation of its own, so one was added that removes the challenge patterns.
- The harness and its results are in `.temp/milestones/phase-d/reporate/controls/` (`mutations.all.json`, `results.all.json`, then `mutations.json`, `results.json` for the second pass).

Every source and test file is under 400 lines; the largest is `tests/run.test.mjs` at 160. There are no comments in source.

## Not done (by the brief or by the rules)

- Nothing is written into StrategySpace or its admin table.
- Nothing is committed.
- Nothing is installed on `beonedge`.
- The only files outside `tools/repo-rate/` are scratch under `.temp/milestones/phase-d/reporate/` and the Playwright browser cache.

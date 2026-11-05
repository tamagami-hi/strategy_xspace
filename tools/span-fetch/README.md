# span-fetch

The daily fetch of NSE's derivatives reports that SPAN margin reads (decision ANA-14, the engine's [span-margin plan](../../docs/engine/next/span-margin-plan.md)). It is a plain browser visit: one page visit a run, the page's own multi-file download, no credentials. If the page blocks it, shows a challenge or times out, it says so once and exits non-zero. It never retries.

## Running it

From this folder, after `npm ci`:

```
node fetch.mjs --out <folder> [--date YYYY-MM-DD]
```

`--date` defaults to today in India. `--zip <file>` stores from a zip you already have and makes no visit. Headless is the default and is what the server runs. `--headed` (the installed Chrome if there is one) and `--slow-mo <ms>` are for watching a run on a desktop only.

`npm test` runs the tests. `SPAN_SAMPLE_ZIP=<zip> npm test` also runs them over a real download. The browser tests use a local fake page, never NSE.

## What one run does

Not everything is out when it runs: `.s` and the late reports arrive after the close, so a day takes two runs. One run does both jobs from its one zip:

1. It works out what is wanted: today's reports, plus what each `<date>.partial` folder still lacks. If today is complete and no partial day waits, it stops without a visit.
2. It opens the page once, ticks those reports and uses the page's multi-file download.
3. For each date it extracts only that date's files. A day is never written from another day's files.
4. A day with everything is renamed to `<out>/<date>/`. One still lacking something stays `<out>/<date>.partial/`, until a later run finishes it. Files already held are not written again.
5. The zip and everything not kept are removed.

| what happened | exit |
| --- | --- |
| complete, or nothing to do | 0 |
| `.s` or late reports not out: `waiting for <labels>, the next run takes them` | 0 |
| nothing for today, a holiday: one plain line, partial days still finished | 0 |
| blocked, a challenge, a timeout, a failed download | 1 |
| today's files present, but any of `i1` to `i5` missing | 1 |

After a failed page visit, `<out>/.last-failure/` holds the page's HTML and a screenshot.

**A partial day whose files have left the page never finishes, and nothing tells you so except the log.** Each run keeps logging `<date>: waiting for <labels>, the next run takes them` and exits 0, with no failure and no alert. So look for that line: the same date in it for more than a day or two means those files are gone from the page.

## What is kept

| report | stored as |
| --- | --- |
| `nsccl.<YYYYMMDD>.i1` to `i5`, `.s` | `nsccl.<YYYYMMDD>.<kind>.spn.zst`, the `.spn` inside each zip at zstd level 19 |
| `Contract_Delta_<DDMMYYYY>.csv` | the same name with `.zst`, at level 19 |
| `F_AEL_OPT_CONTRACTS_*`, `ael_*`, `NSE_FO_contract_*`, `BhavCopy_NSE_FO_*`, `FOSett_prce_*`, `FOVOLT_*`, `fo_secban_*` of the date | as published |

`manifest.json` lists each file with `report`, `bytes`, `sha256`, `sourceZip` and `fetchedAt`, and the day's `missing` labels. Each SPAN file also has `zippedAt`, the time on the `.spn` entry inside its zip, as `YYYY-MM-DDTHH:MM`. Zip times hold no zone: read it as IST (ANA-15). It is the evidence of when a file was finished, and can be later than the file's own `created`.

`fo_secban_<date>` is the ban list for that trade date, published the evening before, so a day takes it on its own run.

## Installing it on beonedge

The operator does this. Nothing here is installed by an agent. It runs in a throwaway `ssp-span-fetch` container from Playwright's image, which matches the pinned `playwright` 1.63.0 and brings its browser and Node 24. The server's clock is IST, so the crontab line needs no time zone.

The output goes in the app's own data folder, so the app needs no new mount: `/srv/dev_stack/STRATEGY_SPACE/data` is the app's `/app/data`, and the days land under `market/span/nse/`. That folder is 10001:10001, mode 750, so the run uses uid 10001 and its own `mkdir` makes what is missing. The log sits one level up, because `beonedge`, whose crontab this is, owns that parent but cannot write inside `data`.

Add the line with `crontab -e`, never by loading a file, so that nothing else in the crontab changes (`cbl-login` stays as it is).

Once, from this folder on your machine:

```
rsync -a --exclude node_modules ./ beonedge:/srv/dev_stack/STRATEGY_SPACE/span-fetch/
```

Once, on `beonedge`. This one runs as `beonedge`, 1000:1000, because it writes `node_modules` into the tool's own folder:

```
docker run --rm --name ssp-span-fetch --user 1000:1000 -e HOME=/tmp -v /srv/dev_stack/STRATEGY_SPACE/span-fetch:/tool -w /tool mcr.microsoft.com/playwright:v1.63.0-noble npm ci --omit=dev
```

One run by hand:

```
docker run --rm --name ssp-span-fetch --init --cpus 1 --memory 1g --user 10001:10001 -e HOME=/tmp -v /srv/dev_stack/STRATEGY_SPACE/span-fetch:/tool:ro -v /srv/dev_stack/STRATEGY_SPACE/data:/data -w /tool mcr.microsoft.com/playwright:v1.63.0-noble node fetch.mjs --out /data/market/span/nse
```

The crontab line, 16:15 IST, Monday to Friday:

```
15 16 * * 1-5 docker run --rm --name ssp-span-fetch --init --cpus 1 --memory 1g --user 10001:10001 -e HOME=/tmp -v /srv/dev_stack/STRATEGY_SPACE/span-fetch:/tool:ro -v /srv/dev_stack/STRATEGY_SPACE/data:/data -w /tool mcr.microsoft.com/playwright:v1.63.0-noble node fetch.mjs --out /data/market/span/nse >> /srv/dev_stack/STRATEGY_SPACE/span-fetch.log 2>&1
```

A weekday holiday costs one page visit and writes one line to the log.

# span-fetch

The daily fetch of NSE's derivatives reports that SPAN margin reads (decision ANA-14, the engine's [span-margin plan](../../docs/engine/next/span-margin-plan.md)). It is a plain browser visit: one page visit a run, the page's own multi-file download, no credentials. If the page blocks it, shows a challenge or times out, it says so once and exits non-zero. It never retries.

## Running it

From this folder, after `npm ci`:

```
node fetch.mjs --out <folder> [--date YYYY-MM-DD]
```

`--date` defaults to today in India. `--zip <file>` stores from a zip you already have and makes no visit. `--headed` opens a visible browser, the installed Chrome if there is one, and is what the server runs. Headless is the default, but NSE refused it on 2026-11-05, from a desktop and from `beonedge` alike, with `ERR_HTTP2_PROTOCOL_ERROR`. `--slow-mo <ms>` is for watching a run.

`npm test` runs the tests. `SPAN_SAMPLE_ZIP=<zip> npm test` also runs them over a real download. The browser tests use a local fake page, never NSE.

## What one run does

It runs at 21:00, after NSE has published the day, so a day is normally complete in one run. A file still late keeps the day partial, and the next run takes it from its own zip:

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

The operator does this, or says to. `beonedge` is a desktop with a monitor, so the run is a real visible browser on that screen. `run-on-screen.sh` starts a throwaway `ssp-span-fetch` container from Playwright's image, which matches the pinned `playwright` 1.63.0 and brings its browser and Node 24, and hands it the desktop session's display and the graphics card. Without the graphics card the browser closed on NSE's page. The server's clock is IST, so the crontab line needs no time zone.

**It needs the desktop session.** `beonedge` must be logged in on its own screen at 21:00. With no session the launcher says `no desktop session` and exits 1, so a reboot needs a login or automatic login. A locked screen has not been tried. **The screen is never replaced by a virtual one:** ANA-14 rules out anything that gets around bot protection, and if NSE refuses the visible browser too, the run stops and says so.

The days land under `/srv/data/STRATEGY_SPACE/span/nse/` (ANA-20), on the data disk and outside the app's own folder, so the app will need a read-only mount of it when C2 is built. The run is uid 1000, because the display is `beonedge`'s, so the folder is `beonedge`'s once:

```
sudo chown 1000:1000 /srv/data/STRATEGY_SPACE
```

`SPAN_STORE` names another folder. The log sits in the tool's parent, which `beonedge` can write.

Add the line with `crontab -e`, never by loading a file, so that nothing else in the crontab changes.

Once, from this folder on your machine:

```
rsync -a --exclude node_modules ./ beonedge:/srv/dev_stack/STRATEGY_SPACE/span-fetch/
```

Once, on `beonedge`. It writes `node_modules` into the tool's own folder; the output folder is made by the first run:

```
docker run --rm --name ssp-span-fetch --user 1000:1000 -e HOME=/tmp -v /srv/dev_stack/STRATEGY_SPACE/span-fetch:/tool -w /tool mcr.microsoft.com/playwright:v1.63.0-noble npm ci --omit=dev
```

## Backfilling past days

`backfill.mjs` fetches past days one after another from the page's Archives section (ANA-19): for each date it picks the date in the calendar, ticks every report, uses the page's multi-file download and saves the zip. Then the days are unpacked and stored in parallel, as `fetch.mjs --zip` does, checked against their manifests, and their zips removed once they match. A day already complete is skipped, and a zip already in the incoming folder is not downloaded again. A day the calendar does not offer is skipped and named. A block, a challenge, a timeout or a zip for another date stops the run, without a retry, and the zips already there are still processed. The operator watches the visible browser. Up to `--downloads` zips (3 by default) come down at once from the one page, each date started after a `--pause` (10 seconds by default, at least 5) and after a wait of 3 seconds between the last tick and the press.

```
SPAN_BACKFILL_DATES=<file of dates, one YYYY-MM-DD a line> ./run-on-screen.sh backfill [--downloads 3] [--pause 10] [--workers 4] [--limit 1] [--keep-zips]
```

Zips wait in `incoming/` beside `nse/`. The run exits 1 when anything is partial, failed or stopped, and its last lines say which days.

One run by hand:

```
/srv/dev_stack/STRATEGY_SPACE/span-fetch/run-on-screen.sh
```

The crontab line, 21:00 IST, Monday to Friday. The day's last files come in the evening: the end-of-day `.s` file was created at 17:00 and 16:53 on 2026-11-04 and 2026-11-05, the F&O bhavcopy at 19:20 and 17:58, and the bhavcopy, `NSE_FO_contract` and `Contract_Delta` were still missing from the page at 18:11 on 2026-11-05 but listed by 19:02. Expiry days can run later, so 21:00 leaves room:

```
0 21 * * 1-5 /srv/dev_stack/STRATEGY_SPACE/span-fetch/run-on-screen.sh >> /srv/dev_stack/STRATEGY_SPACE/span-fetch.log 2>&1
```

A weekday holiday costs one page visit and writes one line to the log.

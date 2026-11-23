import { access, mkdir, readFile, rm } from 'node:fs/promises';
import path from 'node:path';
import { parseArgs } from 'node:util';
import { downloadArchives, zipNameOf } from './archives.mjs';
import { firstLine } from './download.mjs';
import { isCalendarDate } from './reports.mjs';
import { isDayComplete, storeDay } from './store.mjs';
import { verifyDay } from './verify.mjs';

const LEAST_PAUSE_SECONDS = 5;
const MOST_WORKERS = 8;
const MOST_DOWNLOADS = 5;

const OPTIONS = {
  'dates-file': { type: 'string' },
  raw: { type: 'string' },
  out: { type: 'string' },
  workers: { type: 'string', default: '4' },
  downloads: { type: 'string', default: '3' },
  pause: { type: 'string', default: '10' },
  limit: { type: 'string' },
  'keep-zips': { type: 'boolean', default: false },
  headed: { type: 'boolean', default: false },
  'slow-mo': { type: 'string', default: '0' },
};

const wholeNumber = (name, text, least, most) => {
  const value = /^\d+$/.test(text) ? Number(text) : NaN;
  if (!(value >= least && value <= most)) throw new Error(`--${name} must be a whole number from ${least} to ${most}, not ${text}`);
  return value;
};

export function parseBackfillOptions(argv) {
  const { values } = parseArgs({ args: argv, options: OPTIONS });
  for (const name of ['dates-file', 'raw', 'out']) {
    if (!values[name]) throw new Error(`--${name} is required`);
  }
  return {
    datesFile: values['dates-file'],
    raw: values.raw,
    out: values.out,
    workers: wholeNumber('workers', values.workers, 1, MOST_WORKERS),
    downloads: wholeNumber('downloads', values.downloads, 1, MOST_DOWNLOADS),
    pauseMs: wholeNumber('pause', values.pause, LEAST_PAUSE_SECONDS, 3_600) * 1_000,
    limit: values.limit === undefined ? null : wholeNumber('limit', values.limit, 1, 1_000),
    keepZips: values['keep-zips'],
    headed: values.headed,
    slowMo: wholeNumber('slow-mo', values['slow-mo'], 0, 60_000),
  };
}

export async function readDates(file) {
  const lines = (await readFile(file, 'utf8')).split('\n').map((line) => line.trim());
  const dates = lines.filter((line) => line && !line.startsWith('#'));
  const bad = dates.find((date) => !isCalendarDate(date));
  if (bad !== undefined) throw new Error(`the dates file holds ${bad}, which is not a real YYYY-MM-DD date`);
  return [...new Set(dates)].sort();
}

export function createPool(limit) {
  let active = 0;
  const waiting = [];
  const start = () => {
    while (active < limit && waiting.length > 0) {
      const { task, resolve, reject } = waiting.shift();
      active += 1;
      task()
        .then(resolve, reject)
        .finally(() => {
          active -= 1;
          start();
        });
    }
  };
  return {
    add: (task) =>
      new Promise((resolve, reject) => {
        waiting.push({ task, resolve, reject });
        start();
      }),
  };
}

const exists = (filePath) =>
  access(filePath).then(
    () => true,
    () => false,
  );

async function processDay({ date, zipPath, outDir, keepZips, store, verify, now, log }) {
  try {
    const stored = await store({
      zipPath,
      sourceZip: path.basename(zipPath),
      date,
      out: outDir,
      fetchedAt: now().toISOString(),
      log,
    });
    if (stored.status !== 'complete') return { date, status: stored.status, missing: stored.missing, problem: null };
    await verify(path.join(outDir, date));
    if (!keepZips) await rm(zipPath);
    return { date, status: 'complete', missing: [], problem: null };
  } catch (error) {
    log(`${date}: ${firstLine(error.message)}, its zip stays`);
    return { date, status: 'failed', missing: [], problem: firstLine(error.message) };
  }
}

export async function runBackfill({
  dates,
  rawDir,
  outDir,
  workers,
  downloads = 3,
  pauseMs,
  keepZips = false,
  limit = null,
  headed = false,
  slowMo = 0,
  download = downloadArchives,
  store = storeDay,
  verify = verifyDay,
  now = () => new Date(),
  log = () => {},
}) {
  await mkdir(rawDir, { recursive: true });
  const missing = [];
  for (const date of dates) if (!(await isDayComplete(outDir, date))) missing.push(date);
  const held = [];
  for (const date of missing) if (await exists(path.join(rawDir, zipNameOf(date)))) held.push(date);
  const toDownload = missing.filter((date) => !held.includes(date));
  const attempted = limit === null ? toDownload : toDownload.slice(0, limit);
  log(`${dates.length} days asked for: ${dates.length - missing.length} complete, ${held.length} zips here already, ${attempted.length} to download`);
  const pool = createPool(workers);
  const take = (date, zipPath) =>
    pool.add(() => processDay({ date, zipPath, outDir, keepZips, store, verify, now, log }));
  const processing = held.map((date) => take(date, path.join(rawDir, zipNameOf(date))));
  let unavailable = [];
  let unserved = [];
  let stopped = null;
  if (attempted.length > 0) {
    try {
      const result = await download({
        dates: attempted,
        dir: rawDir,
        failureDir: path.join(outDir, '.last-failure'),
        headed,
        slowMo,
        downloads,
        pauseMs,
        onZip: async (date, zipPath) => {
          processing.push(take(date, zipPath));
        },
        log,
      });
      unavailable = result.unavailable;
      unserved = result.unserved;
    } catch (error) {
      stopped = error;
      log(`stopped: ${firstLine(error.message)}`);
    }
  }
  const days = await Promise.all(processing);
  return { days, unavailable, unserved, notAttempted: toDownload.slice(attempted.length), stopped };
}

export function summaryLines({ days, unavailable, unserved, notAttempted, stopped }) {
  const count = (status) => days.filter((day) => day.status === status).length;
  const lines = [`complete ${count('complete')}, partial ${count('partial')}, failed ${count('failed')}, empty ${count('empty')}`];
  for (const day of days.filter((each) => each.status !== 'complete')) {
    lines.push(`${day.date}: ${day.status}${day.problem ? `, ${day.problem}` : ''}${day.missing.length > 0 ? `, missing ${day.missing.join(', ')}` : ''}`);
  }
  if (unavailable.length > 0) lines.push(`not offered by the calendar: ${unavailable.join(', ')}`);
  if (unserved.length > 0) lines.push(`NSE has not got: ${unserved.join(', ')}`);
  if (notAttempted.length > 0) lines.push(`not attempted: ${notAttempted.length} days, from ${notAttempted[0]}`);
  if (stopped) lines.push(`stopped: ${firstLine(stopped.message)}`);
  return lines;
}

async function main() {
  const options = parseBackfillOptions(process.argv.slice(2));
  const log = (line) => console.log(`span-backfill: ${line}`);
  const result = await runBackfill({
    dates: await readDates(options.datesFile),
    rawDir: options.raw,
    outDir: options.out,
    workers: options.workers,
    downloads: options.downloads,
    pauseMs: options.pauseMs,
    keepZips: options.keepZips,
    limit: options.limit,
    headed: options.headed,
    slowMo: options.slowMo,
    log,
  });
  summaryLines(result).forEach(log);
  const unfinished =
    result.stopped !== null || result.unserved.length > 0 || result.days.some((day) => day.status !== 'complete');
  if (unfinished) process.exitCode = 1;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  main().catch((error) => {
    console.error(`span-backfill: ${error.message}`);
    process.exitCode = 1;
  });
}

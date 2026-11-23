import assert from 'node:assert/strict';
import { access, mkdir, readdir, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { test } from 'node:test';
import { createPool, parseBackfillOptions, readDates, runBackfill } from '../backfill.mjs';
import { zipNameOf } from '../archives.mjs';
import { storeDay } from '../store.mjs';
import { dayEntries, withTempDir, without, writeZip } from './support.mjs';

const DAYS = ['2026-09-07', '2026-09-08', '2026-09-09'];
const compactOf = (date) => date.replaceAll('-', '');
const indianOf = (date) => date.split('-').reverse().join('');
const entriesFor = (date) => dayEntries(compactOf(date), indianOf(date));

const dirsIn = async (dir) => {
  const rawDir = path.join(dir, 'raw');
  const outDir = path.join(dir, 'out');
  await mkdir(rawDir, { recursive: true });
  await mkdir(outDir, { recursive: true });
  return { rawDir, outDir };
};

const downloaderOf = (entries, calls = [], stopAfter = null) => async ({ dates, dir, onZip }) => {
  calls.push(dates);
  const downloaded = [];
  for (const date of dates) {
    if (stopAfter !== null && downloaded.length >= stopAfter) throw new Error('blocked, and will not retry: a challenge');
    const zipPath = await writeZip(path.join(dir, zipNameOf(date)), await entries(date));
    downloaded.push(date);
    await onZip(date, zipPath);
  }
  return { downloaded, unavailable: [], unserved: [] };
};

const run = (dirs, dates, download, extra = {}) =>
  runBackfill({
    dates,
    ...dirs,
    workers: 2,
    pauseMs: 0,
    download,
    now: () => new Date('2026-11-23T12:00:00.000Z'),
    log: () => {},
    ...extra,
  });

const statusOf = (result) => Object.fromEntries(result.days.map((day) => [day.date, day.status]));

test('each missing date is downloaded, stored, verified and its zip removed', () =>
  withTempDir(async (dir) => {
    const dirs = await dirsIn(dir);
    const calls = [];

    const result = await run(dirs, DAYS, downloaderOf(entriesFor, calls));

    assert.deepEqual(calls, [DAYS]);
    assert.deepEqual(statusOf(result), { '2026-09-07': 'complete', '2026-09-08': 'complete', '2026-09-09': 'complete' });
    assert.deepEqual((await readdir(dirs.outDir)).sort(), DAYS);
    assert.deepEqual(await readdir(dirs.rawDir), []);
    assert.equal(result.stopped, null);
  }));

test('a date that is complete already is neither downloaded nor touched', () =>
  withTempDir(async (dir) => {
    const dirs = await dirsIn(dir);
    const calls = [];
    const seen = downloaderOf(entriesFor, calls);
    await run(dirs, DAYS.slice(0, 1), seen);
    calls.length = 0;

    const result = await run(dirs, DAYS, seen);

    assert.deepEqual(calls, [DAYS.slice(1)]);
    assert.deepEqual(Object.keys(statusOf(result)), DAYS.slice(1));
  }));

test('a zip that is in the raw folder already is processed without a download', () =>
  withTempDir(async (dir) => {
    const dirs = await dirsIn(dir);
    await writeZip(path.join(dirs.rawDir, zipNameOf(DAYS[0])), await entriesFor(DAYS[0]));
    const calls = [];

    const result = await run(dirs, DAYS.slice(0, 1), downloaderOf(entriesFor, calls));

    assert.deepEqual(calls, []);
    assert.deepEqual(statusOf(result), { '2026-09-07': 'complete' });
    assert.deepEqual(await readdir(dirs.rawDir), []);
  }));

test('a day missing a report stays partial, keeps its zip and names what is missing', () =>
  withTempDir(async (dir) => {
    const dirs = await dirsIn(dir);
    const lacking = async (date) => without(await entriesFor(date), 'F_AEL_OPT_CONTRACTS');

    const result = await run(dirs, DAYS.slice(0, 1), downloaderOf(lacking));

    assert.equal(result.days[0].status, 'partial');
    assert.deepEqual(result.days[0].missing, ['F_AEL_OPT_CONTRACTS']);
    assert.deepEqual(await readdir(dirs.rawDir), [zipNameOf(DAYS[0])]);
    assert.ok((await readdir(dirs.outDir)).includes('2026-09-07.partial'));
  }));

test('a day whose stored files do not match its manifest keeps its zip', () =>
  withTempDir(async (dir) => {
    const dirs = await dirsIn(dir);
    const verify = async () => {
      throw new Error('ael_x.csv does not match its manifest');
    };

    const result = await run(dirs, DAYS.slice(0, 1), downloaderOf(entriesFor), { verify });

    assert.equal(result.days[0].status, 'failed');
    assert.match(result.days[0].problem, /does not match its manifest/);
    await access(path.join(dirs.rawDir, zipNameOf(DAYS[0])));
  }));

test('zips can be kept after their day is complete', () =>
  withTempDir(async (dir) => {
    const dirs = await dirsIn(dir);

    await run(dirs, DAYS.slice(0, 1), downloaderOf(entriesFor), { keepZips: true });

    assert.deepEqual(await readdir(dirs.rawDir), [zipNameOf(DAYS[0])]);
  }));

test('several days are processed at once, never more than the workers given', () =>
  withTempDir(async (dir) => {
    const dirs = await dirsIn(dir);
    let active = 0;
    let most = 0;
    const store = async (request) => {
      active += 1;
      most = Math.max(most, active);
      await new Promise((resolve) => setTimeout(resolve, 60));
      const done = await storeDay(request);
      active -= 1;
      return done;
    };
    const dates = [...DAYS, '2026-09-10', '2026-09-11', '2026-09-14'];

    await run(dirs, dates, downloaderOf(entriesFor), { workers: 3, store });

    assert.equal(most, 3);
  }));

test('a stop part-way still processes what was downloaded, and says why it stopped', () =>
  withTempDir(async (dir) => {
    const dirs = await dirsIn(dir);

    const result = await run(dirs, DAYS, downloaderOf(entriesFor, [], 1));

    assert.deepEqual(statusOf(result), { '2026-09-07': 'complete' });
    assert.match(result.stopped.message, /blocked/);
  }));

test('dates the calendar refused are reported, and the limit caps the downloads', () =>
  withTempDir(async (dir) => {
    const dirs = await dirsIn(dir);
    const calls = [];
    const refused = async ({ dates, dir: folder, onZip }) => {
      calls.push(dates);
      const zipPath = await writeZip(path.join(folder, zipNameOf(dates[0])), await entriesFor(dates[0]));
      await onZip(dates[0], zipPath);
      return { downloaded: [dates[0]], unavailable: dates.slice(1), unserved: [] };
    };

    const result = await run(dirs, DAYS, refused, { limit: 2 });

    assert.deepEqual(calls, [DAYS.slice(0, 2)]);
    assert.deepEqual(result.unavailable, ['2026-09-08']);
    assert.deepEqual(result.notAttempted, ['2026-09-09']);
  }));

test('dates are read from a file, sorted, once each, and a bad line is refused', () =>
  withTempDir(async (dir) => {
    const file = path.join(dir, 'dates.txt');
    await writeFile(file, '# missing days\n2026-09-08\n\n2026-09-07\n2026-09-08\n');
    assert.deepEqual(await readDates(file), ['2026-09-07', '2026-09-08']);

    await writeFile(file, '2026-09-31\n');
    await assert.rejects(readDates(file), /2026-09-31/);
  }));

test('the pause is at least five seconds, the workers one to eight and the downloads one to five', () => {
  const base = ['--dates-file', 'd', '--raw', 'r', '--out', 'o'];
  assert.deepEqual(parseBackfillOptions(base), {
    datesFile: 'd',
    raw: 'r',
    out: 'o',
    workers: 4,
    downloads: 3,
    pauseMs: 10_000,
    limit: null,
    keepZips: false,
    headed: false,
    slowMo: 0,
  });
  assert.equal(parseBackfillOptions([...base, '--pause', '30', '--workers', '2', '--limit', '3', '--keep-zips', '--headed']).pauseMs, 30_000);
  assert.throws(() => parseBackfillOptions([...base, '--pause', '4']), /pause/);
  assert.throws(() => parseBackfillOptions([...base, '--downloads', '6']), /downloads/);
  assert.throws(() => parseBackfillOptions([...base, '--workers', '9']), /workers/);
  assert.throws(() => parseBackfillOptions(['--raw', 'r', '--out', 'o']), /dates-file/);
});

test('a pool runs tasks in turn when it is given one worker', async () => {
  const pool = createPool(1);
  const order = [];
  await Promise.all([1, 2, 3].map((at) => pool.add(async () => order.push(at))));
  assert.deepEqual(order, [1, 2, 3]);
});

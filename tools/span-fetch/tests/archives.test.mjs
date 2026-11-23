import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { readFile, readdir } from 'node:fs/promises';
import path from 'node:path';
import { test } from 'node:test';
import { chromium } from 'playwright';
import { dateShown, downloadArchives, zipNameOf } from '../archives.mjs';
import { startArchiveSite } from './fake-archives.mjs';
import { withTempDir } from './support.mjs';

const CHANNEL = existsSync(chromium.executablePath()) ? undefined : 'chrome';
const TIMEOUTS = { navigationMs: 5_000, rowsMs: 2_000, settleMs: 100, tickedMs: 50, controlMs: 1_000, downloadMs: 3_000 };
async function backfill(dates, options, use, extra = {}) {
  const site = await startArchiveSite(options);
  try {
    await withTempDir(async (dir) => {
      const lines = [];
      const run = (given = {}) =>
        downloadArchives({
          dates,
          dir: path.join(dir, 'raw'),
          failureDir: path.join(dir, 'failure'),
          url: site.url,
          channel: CHANNEL,
          timeouts: TIMEOUTS,
          pauseMs: 0,
          log: (line) => lines.push(line),
          ...extra,
          ...given,
        });
      await use({ run, site, dir, lines });
    });
  } finally {
    await site.close();
  }
}

test('a day is named as NSE names its archive zip', () => {
  assert.equal(zipNameOf('2026-09-05'), 'Reports-Archives-Multiple-05092026.zip');
});

test('the date box is read in the forms a calendar writes', () => {
  assert.deepEqual(dateShown('07-Sep-2026'), { year: 2026, month: 9, day: 7 });
  assert.deepEqual(dateShown('07/09/2026'), { year: 2026, month: 9, day: 7 });
  assert.equal(dateShown('Select Date'), null);
});

test('each date is picked in the calendar, ticked whole and saved under its name', () =>
  backfill(['2026-10-28', '2026-09-07'], {}, async ({ run, site, dir }) => {
    const result = await run();

    assert.deepEqual(result.unavailable, []);
    assert.deepEqual(site.requested.map((each) => each.date), ['2026-10-28', '2026-09-07']);
    assert.ok(site.requested.every((each) => each.picked === 15), JSON.stringify(site.requested));
    assert.deepEqual((await readdir(path.join(dir, 'raw'))).sort(), [
      'Reports-Archives-Multiple-07092026.zip',
      'Reports-Archives-Multiple-28102026.zip',
    ]);
  }));

test('each zip is handed on as it is saved, before the next date is asked for', () =>
  backfill(['2026-10-28', '2026-09-07'], {}, async ({ run, site }) => {
    const events = [];
    const onZip = async (date, zipPath) => {
      events.push(`${date} ${path.basename(zipPath)} after ${site.requested.length}`);
    };

    await run({ onZip });

    assert.deepEqual(events, [
      '2026-10-28 Reports-Archives-Multiple-28102026.zip after 1',
      '2026-09-07 Reports-Archives-Multiple-07092026.zip after 2',
    ]);
  }));

test('a calendar that the page sets up late is waited for', () =>
  backfill(['2026-10-28'], { lateCalendarMs: 700 }, async ({ run, site }) => {
    const result = await run();

    assert.deepEqual(result.downloaded, ['2026-10-28']);
    assert.equal(site.requested.length, 1);
  }));

test('the download is pressed only once the ticks have settled', () =>
  backfill(['2026-10-28'], { readyAfterMs: 400 }, async ({ run, site }) => {
    const result = await run({ timeouts: { ...TIMEOUTS, tickedMs: 700 } });

    assert.deepEqual(result.downloaded, ['2026-10-28']);
    assert.equal(site.requested.length, 1);
  }));

test('a pause comes between dates and never before the first or after the last', () =>
  backfill(['2026-10-28', '2026-10-27', '2026-10-26'], {}, async ({ run }) => {
    const waits = [];

    await run({ pauseMs: 5, sleep: async (ms) => waits.push(ms) });

    assert.deepEqual(waits, [5, 5]);
  }));

test('several dates download at once, each in its own tab, which never holds two', () =>
  backfill(['2026-10-28', '2026-10-27', '2026-10-26', '2026-10-23'], { slowMs: 900 }, async ({ run, site, dir }) => {
    const handed = [];

    const result = await run({ downloads: 2, onZip: async (date) => handed.push(date) });

    assert.equal(site.load.most, 2);
    assert.equal(site.load.tabs.size, 2);
    assert.equal(site.load.overlaps, 0);
    assert.deepEqual(result.downloaded.sort(), ['2026-10-23', '2026-10-26', '2026-10-27', '2026-10-28']);
    assert.deepEqual(handed.sort(), ['2026-10-23', '2026-10-26', '2026-10-27', '2026-10-28']);
    assert.equal((await readdir(path.join(dir, 'raw'))).length, 4);
  }));

test('a download that fails stops the run once the others have finished', () =>
  backfill(['2026-10-28', '2026-10-27', '2026-10-26'], { slowMs: 400, failFor: '2026-10-27' }, async ({ run, dir }) => {
    const handed = [];

    await assert.rejects(run({ downloads: 3, onZip: async (date) => handed.push(date) }), /2026-10-27: the download failed/);

    assert.deepEqual(handed.sort(), ['2026-10-26', '2026-10-28']);
    assert.deepEqual((await readdir(path.join(dir, 'raw'))).sort(), [
      'Reports-Archives-Multiple-26102026.zip',
      'Reports-Archives-Multiple-28102026.zip',
    ]);
  }));

test('a date the calendar refuses is skipped, and the rest go on', () =>
  backfill(['2026-10-28', '2026-10-27', '2026-10-26'], { unavailable: ['2026-10-27'] }, async ({ run, site, lines }) => {
    const result = await run();

    assert.deepEqual(result.unavailable, ['2026-10-27']);
    assert.deepEqual(site.requested.map((each) => each.date), ['2026-10-28', '2026-10-26']);
    assert.match(lines.join('\n'), /2026-10-27: not offered by the calendar/);
  }));

test('a date NSE says it has not got is named and skipped, and the next is asked for', () =>
  backfill(['2026-10-28', '2026-10-27', '2026-10-26'], { notFoundFor: ['2026-10-27'] }, async ({ run, site, lines }) => {
    const result = await run();

    assert.deepEqual(result.unserved, ['2026-10-27']);
    assert.deepEqual(result.downloaded, ['2026-10-28', '2026-10-26']);
    assert.deepEqual(site.requested.map((each) => each.date), ['2026-10-28', '2026-10-26']);
    assert.match(lines.join('\n'), /2026-10-27: NSE answered "Not Found, may be some files are unavailable"/);
  }));

test('a zip named for another date is refused and the run stops', () =>
  backfill(['2026-10-28', '2026-10-27'], { wrongDate: { '2026-10-28': '2026-10-21' } }, async ({ run, site, dir }) => {
    await assert.rejects(run(), /Reports-Archives-Multiple-21102026\.zip.*2026-10-28/);

    assert.equal(site.requested.length, 1);
    assert.deepEqual(await readdir(path.join(dir, 'raw')).catch(() => []), []);
    assert.match(await readFile(path.join(dir, 'failure', 'page.html'), 'utf8'), /Archives/);
  }));

test('a challenge that appears part-way stops the run before the next date, without a retry', () =>
  backfill(['2026-10-28', '2026-10-27'], { challengeAfter: 1 }, async ({ run, site }) => {
    await assert.rejects(run(), /blocked.*will not retry/);

    assert.deepEqual(site.requested.map((each) => each.date), ['2026-10-28']);
  }));

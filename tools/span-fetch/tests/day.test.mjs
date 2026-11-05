import assert from 'node:assert/strict';
import { readFile, readdir, stat } from 'node:fs/promises';
import path from 'node:path';
import { test } from 'node:test';
import { fetchDay } from '../day.mjs';
import { LATE_REPORTS, dayEntries, withTempDir, without, writeZip } from './support.mjs';

const YESTERDAY = '2026-11-04';
const TODAY = '2026-11-05';
const NOW = () => new Date('2026-11-05T10:45:00.000Z');
const yesterday = () => dayEntries('20261104', '04112026');
const today = () => dayEntries('20261105', '05112026');

const downloaderOf = (entries, calls = []) => async (request) => {
  calls.push(request);
  const zipPath = await writeZip(path.join(request.dir, 'Reports-Daily-Multiple.zip'), entries);
  return { zipPath, sourceZip: 'Reports-Daily-Multiple.zip' };
};

const run = (out, entries, extra = {}) =>
  fetchDay({ date: TODAY, out, download: downloaderOf(entries, extra.calls), now: NOW, ...extra });

const dayOf = (result, date) => result.days.find((day) => day.date === date);

test('a day is downloaded once, stored, and the download removed', () =>
  withTempDir(async (out) => {
    const calls = [];

    const result = await run(out, await today(), { calls });

    assert.equal(dayOf(result, TODAY).status, 'complete');
    assert.equal(result.failure, null);
    assert.equal(calls.length, 1);
    assert.deepEqual(await readdir(out), [TODAY]);
  }));

test('a complete date with no partial day makes no visit', () =>
  withTempDir(async (out) => {
    const calls = [];
    await run(out, await today());

    const result = await run(out, await today(), { calls });

    assert.equal(result.status, 'skipped');
    assert.equal(calls.length, 0);
  }));

test('a complete date still visits when a partial day is waiting', () =>
  withTempDir(async (out) => {
    const calls = [];
    const earlier = await yesterday();
    await run(out, without(earlier, ...LATE_REPORTS), { date: YESTERDAY });
    await run(out, await today());
    const held = await stat(path.join(out, TODAY, 'manifest.json'));

    const result = await run(out, earlier, { calls });

    assert.equal(calls.length, 1);
    assert.equal(dayOf(result, YESTERDAY).status, 'complete');
    assert.deepEqual((await readdir(out)).sort(), [YESTERDAY, TODAY]);
    assert.equal((await stat(path.join(out, TODAY, 'manifest.json'))).mtimeMs, held.mtimeMs);
  }));

test('one zip stores today and finishes the partial day, from one visit', () =>
  withTempDir(async (out) => {
    const calls = [];
    const earlier = await yesterday();
    await run(out, without(earlier, ...LATE_REPORTS, 'nsccl.20261104.s'), { date: YESTERDAY });

    const entries = { ...earlier, ...without(await today(), ...LATE_REPORTS, 'nsccl.20261105.s') };
    const result = await run(out, entries, { calls });

    assert.equal(calls.length, 1);
    assert.equal(dayOf(result, YESTERDAY).status, 'complete');
    assert.equal(dayOf(result, TODAY).status, 'partial');
    assert.equal(result.failure, null);
    assert.deepEqual((await readdir(out)).sort(), [YESTERDAY, `${TODAY}.partial`]);
  }));

test('the page is asked only for what each day still lacks', () =>
  withTempDir(async (out) => {
    const calls = [];
    const earlier = await yesterday();
    await run(out, without(earlier, ...LATE_REPORTS), { date: YESTERDAY });

    await run(out, { ...earlier, ...(await today()) }, { calls });

    const asked = calls[0].reports.filter((report) => report.date === YESTERDAY).map((report) => report.label);
    assert.deepEqual(asked, ['NSE_FO_contract', 'BhavCopy_NSE_FO', 'Contract_Delta']);
    assert.equal(calls[0].reports.filter((report) => report.date === TODAY).length, 14);
  }));

test('a day is never written from another day\'s files', () =>
  withTempDir(async (out) => {
    const earlier = await yesterday();
    await run(out, without(earlier, ...LATE_REPORTS), { date: YESTERDAY });

    await run(out, { ...earlier, ...without(await today(), ...LATE_REPORTS) });

    const stored = await readdir(path.join(out, `${TODAY}.partial`));
    assert.ok(stored.filter((file) => file !== 'manifest.json').every((file) => /05112026|20261105/.test(file)));
    assert.ok((await readdir(path.join(out, YESTERDAY))).every((file) => !/05112026|20261105/.test(file)));
  }));

test('the end-of-day file and the late reports are waited for, without failing', () =>
  withTempDir(async (out) => {
    const lines = [];
    const entries = without(await today(), ...LATE_REPORTS, 'nsccl.20261105.s');

    const result = await run(out, entries, { log: (line) => lines.push(line) });

    assert.equal(result.failure, null);
    assert.deepEqual(await readdir(out), [`${TODAY}.partial`]);
    assert.ok(
      lines.includes(
        `${TODAY}: waiting for nsccl.20261105.s, NSE_FO_contract, BhavCopy_NSE_FO, Contract_Delta, the next run takes them`,
      ),
      lines.join('\n'),
    );
  }));

test('today\'s files without an intraday SPAN file are a failure that names it', () =>
  withTempDir(async (out) => {
    const entries = without(await today(), 'nsccl.20261105.i3', 'BhavCopy');

    const result = await run(out, entries);

    assert.match(result.failure, /2026-11-05 is missing nsccl\.20261105\.i3$/);
    assert.deepEqual(await readdir(out), [`${TODAY}.partial`]);
  }));

test('a holiday is no failure, says so once, and partial days are still finished', () =>
  withTempDir(async (out) => {
    const lines = [];
    const earlier = await yesterday();
    await run(out, without(earlier, ...LATE_REPORTS), { date: YESTERDAY });

    const result = await run(out, earlier, { log: (line) => lines.push(line) });

    assert.equal(result.failure, null);
    assert.equal(dayOf(result, YESTERDAY).status, 'complete');
    assert.deepEqual(await readdir(out), [YESTERDAY]);
    assert.equal(lines.filter((line) => line.includes(`nothing for ${TODAY}`)).length, 1);
  }));

test('a page with nothing wanted downloads nothing and fails nothing', () =>
  withTempDir(async (out) => {
    const lines = [];
    const download = async () => null;

    const result = await fetchDay({ date: TODAY, out, download, now: NOW, log: (line) => lines.push(line) });

    assert.equal(result.failure, null);
    assert.deepEqual(await readdir(out), []);
    assert.equal(lines.filter((line) => line.includes(`nothing for ${TODAY}`)).length, 1);
  }));

test('a failed visit is raised once, with no retry, and partial days stay', () =>
  withTempDir(async (out) => {
    let calls = 0;
    await run(out, without(await yesterday(), ...LATE_REPORTS), { date: YESTERDAY });
    const download = async () => {
      calls += 1;
      throw new Error('blocked');
    };

    await assert.rejects(fetchDay({ date: TODAY, out, download, now: NOW }), /blocked/);

    assert.equal(calls, 1);
    assert.deepEqual(await readdir(out), [`${YESTERDAY}.partial`]);
  }));

test('a local zip is stored without a visit, and is left in place', () =>
  withTempDir(async (dir) => {
    const zip = await writeZip(path.join(dir, 'sample.zip'), await today());
    const before = await readFile(zip);
    const download = async () => assert.fail('no visit is made for a local zip');

    const result = await fetchDay({ date: TODAY, out: path.join(dir, 'out'), zip, download, now: NOW });

    assert.equal(dayOf(result, TODAY).files[0].sourceZip, 'sample.zip');
    assert.deepEqual(await readFile(zip), before);
  }));

test('each step is told as it happens', () =>
  withTempDir(async (out) => {
    const lines = [];

    await run(out, await today(), { log: (line) => lines.push(line) });

    const told = lines.join('\n');
    assert.match(told, /extracted 14 of 14 reports/);
    assert.match(told, /kept 14 files, \d+ bytes/);
    assert.match(told, /removed the download/);
  }));

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readdir } from 'node:fs/promises';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { LATE_REPORTS, UNWANTED_ENTRIES, dayEntries, withTempDir, without, writeZip } from './support.mjs';

const SCRIPT = fileURLToPath(new URL('../fetch.mjs', import.meta.url));

const runFetch = (...args) => spawnSync(process.execPath, [SCRIPT, ...args], { encoding: 'utf8' });

const fetchFrom = async (dir, entries) => {
  const zip = await writeZip(path.join(dir, 'in.zip'), entries);
  const out = path.join(dir, 'out');
  return { run: runFetch('--zip', zip, '--out', out, '--date', '2026-11-04'), out };
};

test('a complete day exits zero and prints each step', () =>
  withTempDir(async (dir) => {
    const { run, out } = await fetchFrom(dir, await dayEntries('20261104', '04112026'));

    assert.equal(run.status, 0, run.stderr);
    assert.match(run.stdout, /extracted 14 of 14 reports/);
    assert.deepEqual(await readdir(out), ['2026-11-04']);
  }));

test('reports still to come exit zero and say what they wait for', () =>
  withTempDir(async (dir) => {
    const entries = without(await dayEntries('20261104', '04112026'), ...LATE_REPORTS);

    const { run, out } = await fetchFrom(dir, entries);

    assert.equal(run.status, 0, run.stderr);
    assert.match(run.stdout, /waiting for NSE_FO_contract, BhavCopy_NSE_FO, Contract_Delta, the next run takes them/);
    assert.deepEqual(await readdir(out), ['2026-11-04.partial']);
  }));

test('a missing intraday SPAN file exits non-zero and names it', () =>
  withTempDir(async (dir) => {
    const entries = without(await dayEntries('20261104', '04112026'), 'nsccl.20261104.i2');

    const { run, out } = await fetchFrom(dir, entries);

    assert.equal(run.status, 1);
    assert.match(run.stderr, /2026-11-04 is missing nsccl\.20261104\.i2/);
    assert.deepEqual(await readdir(out), ['2026-11-04.partial']);
  }));

test('a zip with nothing for the day exits zero', () =>
  withTempDir(async (dir) => {
    const { run } = await fetchFrom(dir, UNWANTED_ENTRIES);

    assert.equal(run.status, 0, run.stderr);
    assert.match(run.stdout, /nothing for 2026-11-04/);
  }));

test('a bad argument exits non-zero with one line', () => {
  const run = runFetch('--date', '2026-11-04');

  assert.equal(run.status, 1);
  assert.match(run.stderr, /--out/);
});

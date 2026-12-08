import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { writeFile } from 'node:fs/promises';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { WSS_OCT, dbieRows, withTempDir, writeWorkbook } from './support.mjs';

const SCRIPT = fileURLToPath(new URL('../fetch.mjs', import.meta.url));

const runFetch = (...args) => spawnSync(process.execPath, [SCRIPT, ...args], { encoding: 'utf8' });

test('a file with a dated move exits zero and names the date', () =>
  withTempDir(async (dir) => {
    const run = runFetch('--out', dir, '--file', WSS_OCT);

    assert.equal(run.status, 0, run.stderr);
    assert.match(run.stdout, /policy repo rate 5\.50% in the week ended 2026-10-23/);
    assert.match(run.stdout, /5\.50% from 2026-10-07, the MPC decision/);
  }));

test('a file that is not Table 5 exits one with one line', () =>
  withTempDir(async (dir) => {
    const page = path.join(dir, 'refused.xlsx');
    await writeFile(page, '<html>418 I am a teapot</html>');

    const run = runFetch('--out', path.join(dir, 'out'), '--file', page);

    assert.equal(run.status, 1);
    assert.equal(run.stderr.trim().split('\n').length, 1);
    assert.match(run.stderr, /refused\.xlsx cannot be read/);
  }));

test('a move the operator must date exits two', () =>
  withTempDir(async (dir) => {
    const out = path.join(dir, 'out');
    const gap = await writeWorkbook(dir, 'gap.xlsx', dbieRows([['2025-10-31', 5.5], ['2026-10-09', 5.25]]));

    const run = runFetch('--out', out, '--file', gap);

    assert.equal(run.status, 2, run.stderr);
    assert.match(run.stderr, /enter this row by hand/);
  }));

test('a bad argument exits one', () => {
  const run = runFetch('--zip', 'x');

  assert.equal(run.status, 1);
  assert.match(run.stderr, /--zip/);
});

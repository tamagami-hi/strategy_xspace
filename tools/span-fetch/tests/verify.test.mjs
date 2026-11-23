import assert from 'node:assert/strict';
import { writeFile } from 'node:fs/promises';
import path from 'node:path';
import { test } from 'node:test';
import { storeDay } from '../store.mjs';
import { verifyDay } from '../verify.mjs';
import { dayEntries, withTempDir, writeZip } from './support.mjs';

const DATE = '2026-11-04';

async function stored(dir) {
  const zipPath = await writeZip(path.join(dir, 'in.zip'), await dayEntries('20261104', '04112026'));
  const out = path.join(dir, 'out');
  await storeDay({ zipPath, sourceZip: 'in.zip', date: DATE, out, fetchedAt: '2026-11-04T17:30:00.000Z' });
  return path.join(out, DATE);
}

test('a stored day matches its manifest', () =>
  withTempDir(async (dir) => {
    assert.equal(await verifyDay(await stored(dir)), 14);
  }));

test('a changed or missing file is named', () =>
  withTempDir(async (dir) => {
    const folder = await stored(dir);

    await writeFile(path.join(folder, 'ael_04112026.csv'), 'other bytes');
    await assert.rejects(verifyDay(folder), /ael_04112026\.csv does not match its manifest/);
  }));

import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { readFile, readdir } from 'node:fs/promises';
import path from 'node:path';
import { test } from 'node:test';
import { fetchDay } from '../day.mjs';
import { LATE_REPORTS, dayEntries, withTempDir, without, writeZip } from './support.mjs';

const SAMPLE_ZIP = process.env.SPAN_SAMPLE_ZIP;
const skip = SAMPLE_ZIP && existsSync(SAMPLE_ZIP) ? false : 'SPAN_SAMPLE_ZIP names no file';
const refuseVisit = async () => assert.fail('the sample needs no visit');

const dayOf = (result, date) => result.days.find((day) => day.date === date);

test('the sample keeps all six SPAN files of 2026-11-04, and lacks that day\'s ban list', { skip }, () =>
  withTempDir(async (out) => {
    const result = await fetchDay({ date: '2026-11-04', out, zip: SAMPLE_ZIP, download: refuseVisit, log: console.log });

    const day = dayOf(result, '2026-11-04');
    assert.deepEqual(day.missing, ['fo_secban']);
    assert.equal(day.files.length, 13);
    assert.equal(day.files.filter((file) => file.file.endsWith('.spn.zst')).length, 6);
    assert.equal(result.failure, null);
  }));

test('the sample stores 2026-11-05 and finishes a waiting 2026-11-04', { skip }, () =>
  withTempDir(async (dir) => {
    const out = path.join(dir, 'out');
    const earlier = without(await dayEntries('20261104', '04112026'), ...LATE_REPORTS, 'nsccl.20261104.s');
    const zip = await writeZip(path.join(dir, 'earlier.zip'), earlier);
    await fetchDay({ date: '2026-11-04', out, zip, download: refuseVisit });

    const result = await fetchDay({ date: '2026-11-05', out, zip: SAMPLE_ZIP, download: refuseVisit, log: console.log });

    assert.equal(dayOf(result, '2026-11-04').status, 'complete');
    assert.equal(dayOf(result, '2026-11-05').status, 'partial');
    assert.deepEqual(dayOf(result, '2026-11-05').missing, ['NSE_FO_contract', 'BhavCopy_NSE_FO', 'Contract_Delta']);
    assert.equal(result.failure, null);
    assert.deepEqual((await readdir(out)).sort(), ['2026-11-04', '2026-11-05.partial']);
    const manifest = JSON.parse(await readFile(path.join(out, '2026-11-05.partial', 'manifest.json'), 'utf8'));
    const intraday = manifest.files.find((file) => file.file === 'nsccl.20261105.i5.spn.zst');
    assert.equal(intraday.zippedAt, '2026-11-05T15:43');
  }));

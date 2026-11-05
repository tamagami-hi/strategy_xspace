import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile, readdir, stat } from 'node:fs/promises';
import path from 'node:path';
import { test } from 'node:test';
import zlib from 'node:zlib';
import { storeDay } from '../store.mjs';
import { UNWANTED_ENTRIES, dayEntries, spanContent, withTempDir, without, writeZip } from './support.mjs';

const FETCHED_AT = '2026-11-04T17:30:00.000Z';
const DATE = '2026-11-04';
const fullDay = () => dayEntries('20261104', '04112026');

const store = (zipPath, out, extra = {}) =>
  storeDay({ zipPath, sourceZip: 'Reports-Daily-Multiple.zip', date: DATE, out, fetchedAt: FETCHED_AT, ...extra });

test('a complete day is published with only the reports it needs', () =>
  withTempDir(async (dir) => {
    const zipPath = await writeZip(path.join(dir, 'in.zip'), { ...(await fullDay()), ...UNWANTED_ENTRIES });
    const out = path.join(dir, 'out');

    const result = await store(zipPath, out);

    assert.equal(result.status, 'complete');
    assert.deepEqual(result.missing, []);
    assert.deepEqual((await readdir(out)).sort(), [DATE]);
    assert.deepEqual((await readdir(path.join(out, DATE))).sort(), [
      'BhavCopy_NSE_FO_0_0_0_20261104_F_0000.csv.zip',
      'Contract_Delta_04112026.csv.zst',
      'FOSett_prce_04112026.csv',
      'FOVOLT_04112026.csv',
      'F_AEL_OPT_CONTRACTS_04112026.csv.gz',
      'NSE_FO_contract_04112026.csv.gz',
      'ael_04112026.csv',
      'fo_secban_04112026.csv',
      'manifest.json',
      'nsccl.20261104.i1.spn.zst',
      'nsccl.20261104.i2.spn.zst',
      'nsccl.20261104.i3.spn.zst',
      'nsccl.20261104.i4.spn.zst',
      'nsccl.20261104.i5.spn.zst',
      'nsccl.20261104.s.spn.zst',
    ]);
  }));

test('SPAN files unpack to the published file, and the rest keep their bytes', () =>
  withTempDir(async (dir) => {
    const entries = await fullDay();
    const zipPath = await writeZip(path.join(dir, 'in.zip'), entries);
    const out = path.join(dir, 'out');

    await store(zipPath, out);

    const folder = path.join(out, DATE);
    for (const kind of ['i1', 'i5', 's']) {
      const packed = await readFile(path.join(folder, `nsccl.20261104.${kind}.spn.zst`));
      assert.equal(zlib.zstdDecompressSync(packed).toString(), spanContent(kind));
    }
    const delta = await readFile(path.join(folder, 'Contract_Delta_04112026.csv.zst'));
    assert.equal(zlib.zstdDecompressSync(delta).toString(), entries['Contract_Delta_04112026.csv']);
    assert.equal(await readFile(path.join(folder, 'ael_04112026.csv'), 'utf8'), 'ael');
  }));

test('the manifest names each file with its size, hash, source and time', () =>
  withTempDir(async (dir) => {
    const zipPath = await writeZip(path.join(dir, 'in.zip'), await fullDay());
    const out = path.join(dir, 'out');

    await store(zipPath, out);

    const folder = path.join(out, DATE);
    const manifest = JSON.parse(await readFile(path.join(folder, 'manifest.json'), 'utf8'));
    assert.equal(manifest.date, DATE);
    assert.deepEqual(manifest.missing, []);
    assert.equal(manifest.files.length, 14);
    for (const entry of manifest.files) {
      const content = await readFile(path.join(folder, entry.file));
      assert.equal(entry.bytes, (await stat(path.join(folder, entry.file))).size);
      assert.equal(entry.sha256, createHash('sha256').update(content).digest('hex'));
      assert.equal(entry.sourceZip, 'Reports-Daily-Multiple.zip');
      assert.equal(entry.fetchedAt, FETCHED_AT);
    }
  }));

test('each SPAN record keeps the time on its inner .spn entry, and only SPAN records have one', () =>
  withTempDir(async (dir) => {
    const out = path.join(dir, 'out');

    await store(await writeZip(path.join(dir, 'in.zip'), await fullDay()), out);

    const manifest = JSON.parse(await readFile(path.join(out, DATE, 'manifest.json'), 'utf8'));
    for (const entry of manifest.files) {
      assert.equal(entry.zippedAt, entry.file.endsWith('.spn.zst') ? '2026-11-05T15:43' : undefined, entry.file);
    }
  }));

test('a day with a report missing names it and keeps the rest in a partial folder', () =>
  withTempDir(async (dir) => {
    const entries = without(await fullDay(), 'BhavCopy', 'nsccl.20261104.i3');
    const zipPath = await writeZip(path.join(dir, 'in.zip'), entries);
    const out = path.join(dir, 'out');

    const result = await store(zipPath, out);

    assert.equal(result.status, 'partial');
    assert.deepEqual(result.missing, ['nsccl.20261104.i3', 'BhavCopy_NSE_FO']);
    assert.deepEqual(await readdir(out), [`${DATE}.partial`]);
    const folder = path.join(out, `${DATE}.partial`);
    const manifest = JSON.parse(await readFile(path.join(folder, 'manifest.json'), 'utf8'));
    assert.deepEqual(manifest.missing, ['nsccl.20261104.i3', 'BhavCopy_NSE_FO']);
    assert.equal(manifest.files.length, 12);
  }));

test('a later run keeps what the partial folder held and completes the day', () =>
  withTempDir(async (dir) => {
    const entries = await fullDay();
    const out = path.join(dir, 'out');
    const firstZip = await writeZip(path.join(dir, 'first.zip'), without(entries, 'BhavCopy'));
    const secondZip = await writeZip(path.join(dir, 'second.zip'), without(entries, 'nsccl.', 'ael_'));
    await store(firstZip, out);

    const result = await store(secondZip, out, { fetchedAt: '2026-11-05T03:00:00.000Z', sourceZip: 'later.zip' });

    assert.equal(result.status, 'complete');
    assert.deepEqual(await readdir(out), [DATE]);
    const manifest = JSON.parse(await readFile(path.join(out, DATE, 'manifest.json'), 'utf8'));
    const entryFor = (name) => manifest.files.find((entry) => entry.file === name);
    assert.equal(manifest.files.length, 14);
    assert.equal(entryFor('ael_04112026.csv').sourceZip, 'Reports-Daily-Multiple.zip');
    assert.equal(entryFor('BhavCopy_NSE_FO_0_0_0_20261104_F_0000.csv.zip').sourceZip, 'later.zip');
  }));

test('a report the partial folder holds is not written again', () =>
  withTempDir(async (dir) => {
    const entries = await fullDay();
    const out = path.join(dir, 'out');
    await store(await writeZip(path.join(dir, 'first.zip'), without(entries, 'BhavCopy')), out);

    const changed = { ...entries, 'ael_04112026.csv': 'a later copy' };
    await store(await writeZip(path.join(dir, 'second.zip'), changed), out, { sourceZip: 'later.zip' });

    assert.equal(await readFile(path.join(out, DATE, 'ael_04112026.csv'), 'utf8'), 'ael');
  }));

test('a zip that adds nothing leaves the partial folder as it was', () =>
  withTempDir(async (dir) => {
    const out = path.join(dir, 'out');
    const entries = without(await fullDay(), 'BhavCopy');
    await store(await writeZip(path.join(dir, 'first.zip'), entries), out);
    const before = await readFile(path.join(out, `${DATE}.partial`, 'manifest.json'));

    const result = await store(await writeZip(path.join(dir, 'second.zip'), UNWANTED_ENTRIES), out, {
      fetchedAt: '2026-11-05T03:00:00.000Z',
    });

    assert.equal(result.status, 'partial');
    assert.deepEqual(result.added, []);
    assert.deepEqual(await readFile(path.join(out, `${DATE}.partial`, 'manifest.json')), before);
  }));

test('a ban list of the next day is not written into this day', () =>
  withTempDir(async (dir) => {
    const entries = { ...without(await fullDay(), 'fo_secban'), 'fo_secban_05112026.csv': 'next day' };
    const out = path.join(dir, 'out');

    const result = await store(await writeZip(path.join(dir, 'in.zip'), entries), out);

    assert.deepEqual(result.missing, ['fo_secban']);
    assert.ok(!(await readdir(path.join(out, `${DATE}.partial`))).includes('fo_secban_05112026.csv'));
  }));

test('a zip with nothing for the date leaves no folder at all', () =>
  withTempDir(async (dir) => {
    const zipPath = await writeZip(path.join(dir, 'in.zip'), UNWANTED_ENTRIES);
    const out = path.join(dir, 'out');

    const result = await store(zipPath, out);

    assert.equal(result.status, 'empty');
    assert.equal(result.missing.length, 14);
    assert.deepEqual(await readdir(out), []);
  }));

test('a SPAN zip without one .spn file is refused and nothing is published', () =>
  withTempDir(async (dir) => {
    const zipPath = await writeZip(path.join(dir, 'in.zip'), {
      ...(await fullDay()),
      'nsccl.20261104.s.zip': 'this is not a zip',
    });
    const out = path.join(dir, 'out');

    await assert.rejects(store(zipPath, out));

    assert.deepEqual(await readdir(out), []);
  }));

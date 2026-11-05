import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isCalendarDate, requiredReports, todayInIst } from '../reports.mjs';

const labelsMatching = (date, name) =>
  requiredReports(date)
    .filter((report) => report.matches(name))
    .map((report) => report.label);

test('every SPAN file of the day is required, under its own kind', () => {
  const labels = requiredReports('2026-11-04').map((report) => report.label);
  for (const kind of ['i1', 'i2', 'i3', 'i4', 'i5', 's']) {
    assert.ok(labels.includes(`nsccl.20261104.${kind}`), kind);
  }
  assert.equal(labels.length, 14);
});

test('each family matches its published spelling for the date', () => {
  const names = [
    'nsccl.20261104.i3.zip',
    'F_AEL_OPT_CONTRACTS_04112026.csv.gz',
    'ael_04112026.csv',
    'NSE_FO_contract_04112026.csv.gz',
    'BhavCopy_NSE_FO_0_0_0_20261104_F_0000.csv.zip',
    'Contract_Delta_04112026.csv',
    'FOSett_prce_04112026.csv',
    'FOVOLT_04112026.csv',
  ];
  for (const name of names) {
    assert.equal(labelsMatching('2026-11-04', name).length, 1, name);
  }
});

test('reports of another date or another family are not matched', () => {
  const names = [
    'nsccl.20261105.i1.zip',
    'ael_05112026.csv',
    'NSE_FO_spdcontract_04112026.csv.gz',
    'FNO_BC04112026.DAT',
    'fo.zip',
    'nested/ael_04112026.csv',
  ];
  for (const name of names) {
    assert.deepEqual(labelsMatching('2026-11-04', name), [], name);
  }
});

test('the ban list belongs to its own trade date and no other', () => {
  assert.deepEqual(labelsMatching('2026-11-05', 'fo_secban_05112026.csv'), ['fo_secban']);
  assert.deepEqual(labelsMatching('2026-11-04', 'fo_secban_05112026.csv'), []);
  assert.deepEqual(labelsMatching('2026-11-06', 'fo_secban_05112026.csv'), []);
});

test('every report knows the date it belongs to', () => {
  assert.ok(requiredReports('2026-11-04').every((report) => report.date === '2026-11-04'));
});

test('only real calendar dates are accepted', () => {
  assert.equal(isCalendarDate('2026-11-05'), true);
  assert.equal(isCalendarDate('2026-02-30'), false);
  assert.equal(isCalendarDate('2026-13-01'), false);
  assert.equal(isCalendarDate('05-11-2026'), false);
});

test('today is the date in India, not in UTC', () => {
  assert.equal(todayInIst(new Date('2026-11-05T19:00:00Z')), '2026-11-06');
  assert.equal(todayInIst(new Date('2026-11-05T17:00:00Z')), '2026-11-05');
});

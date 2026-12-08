import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { FORM, readTable5 } from '../table5.mjs';
import { readWorkbook } from '../xlsx.mjs';
import { DBIE_EXPORT, WSS_DEC, WSS_OCT, dbieRows, workbook, wssRows } from './support.mjs';

const fromFile = async (file) => readTable5(await readWorkbook(await readFile(file)));
const fromRows = async (rows) => readTable5(await readWorkbook(await workbook(rows)));
const pairs = (weeks) => weeks.map((week) => [week.week_ended, week.policy_repo_pct]);

test("DBIE's export gives its 50 weeks, oldest first, the missing week left a gap", async () => {
  const { form, weeks } = await fromFile(DBIE_EXPORT);

  assert.equal(form, FORM.dbieExport);
  assert.equal(weeks.length, 50);
  assert.deepEqual(pairs(weeks.slice(0, 1)), [['2025-12-12', 5.25]]);
  assert.deepEqual(pairs(weeks.slice(-1)), [['2026-11-27', 5.5]]);
  assert.deepEqual(pairs(weeks.filter((week) => week.week_ended.startsWith('2026-01'))).map(([date]) => date), [
    '2026-01-02',
    '2026-01-09',
    '2026-01-23',
    '2026-01-30',
  ]);
  assert.deepEqual(pairs(weeks.filter((week) => ['2026-10-02', '2026-10-09'].includes(week.week_ended))), [
    ['2026-10-02', 5.25],
    ['2026-10-09', 5.5],
  ]);
});

test("the WSS table of 2026-12-04 gives its five weeks, not the year-ago one", async () => {
  const { form, weeks } = await fromFile(WSS_DEC);

  assert.equal(form, FORM.wssTable);
  assert.deepEqual(pairs(weeks), [
    ['2026-10-30', 5.5],
    ['2026-11-06', 5.5],
    ['2026-11-13', 5.5],
    ['2026-11-20', 5.5],
    ['2026-11-27', 5.5],
  ]);
});

test('the WSS table of 2026-10-30 shows the move to 5.50%', async () => {
  const { weeks } = await fromFile(WSS_OCT);

  assert.deepEqual(pairs(weeks), [
    ['2026-09-25', 5.25],
    ['2026-10-02', 5.25],
    ['2026-10-09', 5.5],
    ['2026-10-16', 5.5],
    ['2026-10-23', 5.5],
  ]);
});

test('a week without a rate is left out, never filled', async () => {
  const { weeks } = await fromRows(dbieRows([['2026-11-13', 5.5], ['2026-11-20', '-'], ['2026-11-27', '5.50']]));

  assert.deepEqual(pairs(weeks), [
    ['2026-11-13', 5.5],
    ['2026-11-27', 5.5],
  ]);
});

test('a WSS table across the new year dates each week by the year above it', async () => {
  const rows = wssRows({
    years: [2025, 2026, null, null, 2027, null],
    dates: ['Jan. 2', 'Dec. 11', 'Dec. 18', 'Dec. 25', 'Jan. 1', 'Jan. 8'],
    repo: [5.25, 6, 6, 6, 6, '..'],
  });

  assert.deepEqual(pairs((await fromRows(rows)).weeks), [
    ['2026-12-11', 6],
    ['2026-12-18', 6],
    ['2026-12-25', 6],
    ['2027-01-01', 6],
  ]);
});

test('a WSS table whose first column is not a year earlier is refused', async () => {
  const rows = wssRows({ years: [2026, null], dates: ['Nov. 20', 'Nov. 27'], repo: [5.5, 5.5] });

  await assert.rejects(fromRows(rows), /not the year-ago week/);
});

test('a WSS week that is not a date is refused', async () => {
  for (const bad of ['Feb. 30', 'Foo. 3']) {
    const rows = wssRows({ years: [2025, 2026], dates: ['Mar. 6', bad], repo: [6, 5.25] });
    await assert.rejects(fromRows(rows), /not a (week )?date/, bad);
  }
});

test('an export without the policy repo rate column is refused', async () => {
  await assert.rejects(fromRows(dbieRows([['2026-11-27', 5.5]], 'Bank Rate')), /no "Policy Repo Rate" column/);
});

test('a sheet that is not Table 5 is refused', async () => {
  await assert.rejects(fromRows({ 2: { B: 'Foreign Exchange Reserves' } }), /not RBI's Table 5/);
});

test('a table with no rate in any week is refused', async () => {
  await assert.rejects(fromRows(dbieRows([['2026-11-27', '-']])), /no week in the file/);
});

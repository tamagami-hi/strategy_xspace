import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { checkDecisions, decisionsBetween, hasFutureDecision, loadDecisions } from '../mpc.mjs';
import { DBIE_VISIBLE, decisionsDocument } from './support.mjs';

const MONTHS = { Jan: '01', Feb: '02', Mar: '03', Apr: '04', May: '05', Jun: '06', Jul: '07', Aug: '08', Sep: '09', Oct: '10', Nov: '11', Dec: '12' };
const isoOf = (shown) => {
  const [, month, day, year] = shown.match(/^(\w{3}) (\d{1,2}), (\d{4})$/);
  return `${year}-${MONTHS[month]}-${day.padStart(2, '0')}`;
};

test('the shipped list loads oldest first, each date with its source', async () => {
  const decisions = await loadDecisions();

  assert.deepEqual(
    decisions.map((decision) => decision.date),
    [...decisions.map((decision) => decision.date)].sort(),
  );
  for (const date of ['2022-05-04', '2025-12-05', '2026-10-07', '2026-12-04']) {
    assert.ok(decisions.some((decision) => decision.date === date), date);
  }
  assert.match(decisions.find((decision) => decision.date === '2026-12-04').source, /prid 64116/);
  assert.ok(decisions.every((decision) => decision.date >= '2022-01-01'));
});

test("the shipped list dates every move in DBIE's weekly rates of 2021 to 2025 by exactly one decision", async () => {
  const decisions = await loadDecisions();
  const weeks = JSON.parse(await readFile(DBIE_VISIBLE, 'utf8'))
    .map(([shown, rate]) => [isoOf(shown), Number(rate)])
    .sort(([a], [b]) => a.localeCompare(b));

  const moves = weeks
    .slice(1)
    .map((after, index) => [weeks[index], after])
    .filter(([before, after]) => before[1] !== after[1]);

  const dated = moves.map(([before, after]) => decisionsBetween(decisions, before[0], after[0]).map((decision) => decision.date));

  assert.equal(weeks.length, 250);
  assert.deepEqual(dated, [
    ['2022-05-04'],
    ['2022-06-08'],
    ['2022-08-05'],
    ['2022-09-30'],
    ['2022-12-07'],
    ['2023-02-08'],
    ['2025-02-07'],
    ['2025-04-09'],
    ['2025-06-06'],
    ['2025-12-05'],
  ]);
});

test('a decision counts after the last old week and up to the first new one', () => {
  const decisions = checkDecisions(decisionsDocument(['2026-10-02', '2026-10-07', '2026-10-09', '2026-10-16']));

  assert.deepEqual(
    decisionsBetween(decisions, '2026-10-02', '2026-10-09').map((decision) => decision.date),
    ['2026-10-07', '2026-10-09'],
  );
});

test('a future decision is found only after today', () => {
  const decisions = checkDecisions(decisionsDocument(['2026-10-07', '2026-12-04']));

  assert.equal(hasFutureDecision(decisions, '2026-12-03'), true);
  assert.equal(hasFutureDecision(decisions, '2026-12-04'), false);
});

test('a list with a bad date, no source or a date twice is refused', () => {
  assert.throws(() => checkDecisions(decisionsDocument(['2026-02-30'])), /not a YYYY-MM-DD date/);
  assert.throws(() => checkDecisions({ decisions: [{ date: '2026-10-07', source: ' ' }] }), /cites no source/);
  assert.throws(() => checkDecisions(decisionsDocument(['2026-10-07', '2026-10-07'])), /listed twice/);
  assert.throws(() => checkDecisions({ decisions: [] }), /lists no MPC decisions/);
});

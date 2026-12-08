import assert from 'node:assert/strict';
import { test } from 'node:test';
import { BASIS, describeChange, describeConflict, findChanges, mergeWeeks } from '../changes.mjs';
import { checkDecisions } from '../mpc.mjs';
import { decisionsDocument } from './support.mjs';

const weeksOf = (pairs) => pairs.map(([week_ended, policy_repo_pct]) => ({ week_ended, policy_repo_pct }));
const seriesOf = (pairs, sha256 = 'a') => mergeWeeks([{ sha256, weeks: weeksOf(pairs) }]).series;
const decisions = (...dates) => checkDecisions(decisionsDocument(dates));

const OCTOBER = [
  ['2026-09-25', 5.25],
  ['2026-10-02', 5.25],
  ['2026-10-09', 5.5],
  ['2026-10-16', 5.5],
];

test('files that agree merge into one series, each week from the file that first held it', () => {
  const { series, conflicts } = mergeWeeks([
    { sha256: 'first', weeks: weeksOf(OCTOBER.slice(0, 3)) },
    { sha256: 'second', weeks: weeksOf(OCTOBER.slice(1)) },
  ]);

  assert.deepEqual(conflicts, []);
  assert.deepEqual(
    series.map((week) => [week.week_ended, week.sha256]),
    [
      ['2026-09-25', 'first'],
      ['2026-10-02', 'first'],
      ['2026-10-09', 'first'],
      ['2026-10-16', 'second'],
    ],
  );
});

test('two files that disagree on a week are a conflict', () => {
  const { conflicts } = mergeWeeks([
    { sha256: 'first', weeks: weeksOf([['2026-10-09', 5.5]]) },
    { sha256: 'second', weeks: weeksOf([['2026-10-09', 5.25]]) },
  ]);

  assert.equal(conflicts.length, 1);
  assert.match(describeConflict(conflicts[0]), /2026-10-09 reads 5\.50% in first and 5\.25% in second/);
});

test('a move with one MPC decision between its weeks takes that date', () => {
  const [change] = findChanges(seriesOf(OCTOBER), decisions('2026-08-06', '2026-10-07', '2026-12-04'));

  assert.deepEqual(change, {
    rate_pct: 5.5,
    effective_from: '2026-10-07',
    basis: BASIS.mpcDecision,
    evidence: {
      previous_pct: 5.25,
      last_week_before: { week_ended: '2026-10-02', sha256: 'a' },
      first_week_at_rate: { week_ended: '2026-10-09', sha256: 'a' },
      mpc_decisions_between: ['2026-10-07'],
      mpc_source: 'RBI press release of 2026-10-07',
    },
  });
  assert.equal(describeChange(change), '5.50% from 2026-10-07, the MPC decision');
});

test('a decision on the Friday of the first week at the new rate dates it', () => {
  const series = seriesOf([
    ['2026-11-27', 5.5],
    ['2026-12-04', 6],
  ]);

  assert.equal(findChanges(series, decisions('2026-11-27', '2026-12-04'))[0].effective_from, '2026-12-04');
});

test('a move with no MPC decision between its weeks has an unknown date', () => {
  const [change] = findChanges(seriesOf(OCTOBER), decisions('2026-08-06', '2026-12-04'));

  assert.equal(change.basis, BASIS.unknownDate);
  assert.equal(change.effective_from, null);
  assert.match(describeChange(change), /5\.25% to 5\.50%: no MPC decision date .* weeks ended 2026-10-02 and 2026-10-09.*enter this row by hand/);
});

test('a move across a gap holding two decisions has an unknown date', () => {
  const series = seriesOf([
    ['2026-06-05', 5.25],
    ['2026-10-09', 5.5],
  ]);

  const [change] = findChanges(series, decisions('2026-08-06', '2026-10-07'));

  assert.equal(change.basis, BASIS.unknownDate);
  assert.deepEqual(change.evidence.mpc_decisions_between, ['2026-08-06', '2026-10-07']);
  assert.match(describeChange(change), /2 MPC decision dates lie .*the weeks between are missing/);
});

test('an unchanged rate is no change', () => {
  assert.deepEqual(findChanges(seriesOf(OCTOBER.slice(2)), decisions('2026-10-07')), []);
});

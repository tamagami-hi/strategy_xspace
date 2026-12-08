import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parseOptions } from '../options.mjs';

test('the default is a headless visit into the server folder', () => {
  assert.deepEqual(parseOptions([]), { out: '/srv/data/STRATEGY_SPACE/rates/repo/', file: undefined, headed: false });
});

test('a file and a folder are taken as given', () => {
  assert.deepEqual(parseOptions(['--out', '/out', '--file', 'table.xlsx']), { out: '/out', file: 'table.xlsx', headed: false });
});

test('a visible browser is asked for with --headed', () => {
  assert.equal(parseOptions(['--headed']).headed, true);
});

test('a visible browser with a file is refused', () => {
  assert.throws(() => parseOptions(['--file', 'table.xlsx', '--headed']), /--headed/);
});

test('an unknown option is refused', () => {
  assert.throws(() => parseOptions(['--date', '2026-12-04']), /--date/);
});

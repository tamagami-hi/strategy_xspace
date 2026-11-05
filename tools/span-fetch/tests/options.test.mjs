import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parseOptions } from '../options.mjs';

const NOW = new Date('2026-11-05T17:00:00Z');

test('the server default is headless, today in India', () => {
  assert.deepEqual(parseOptions(['--out', '/out'], NOW), {
    date: '2026-11-05',
    out: '/out',
    zip: undefined,
    headed: false,
    slowMo: 0,
  });
});

test('headed runs take a slow-motion delay', () => {
  const options = parseOptions(['--out', '/out', '--headed', '--slow-mo', '400', '--date', '2026-11-04'], NOW);

  assert.equal(options.headed, true);
  assert.equal(options.slowMo, 400);
  assert.equal(options.date, '2026-11-04');
});

test('a run without an output folder is refused', () => {
  assert.throws(() => parseOptions([], NOW), /--out/);
});

test('a date that is not one is refused', () => {
  assert.throws(() => parseOptions(['--out', '/out', '--date', '2026-02-30'], NOW), /--date/);
});

test('a slow-motion delay that is not a whole number is refused', () => {
  assert.throws(() => parseOptions(['--out', '/out', '--slow-mo', 'fast'], NOW), /--slow-mo/);
});

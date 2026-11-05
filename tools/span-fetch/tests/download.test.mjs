import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { access, readFile } from 'node:fs/promises';
import path from 'node:path';
import { test } from 'node:test';
import { chromium } from 'playwright';
import { blockReason, downloadReports } from '../download.mjs';
import { requiredReports } from '../reports.mjs';
import { namedRowsPage, pageWithoutControl, startFakeSite, titledRowsPage } from './fake-site.mjs';
import { withTempDir } from './support.mjs';

const DATE = '2026-11-04';
const TIMEOUTS = { navigationMs: 5_000, rowsMs: 2_000, settleMs: 300, controlMs: 1_000, downloadMs: 2_000 };
const CHANNEL = existsSync(chromium.executablePath()) ? undefined : 'chrome';
const NEEDED = ['ael_04112026.csv', 'nsccl.20261104.s.zip', 'BhavCopy_NSE_FO_0_0_0_20261104_F_0000.csv.zip'];
const OTHERS = ['ael_03112026.csv', 'MF_VAR_04112026.csv'];

async function visit(site, dir, extra = {}) {
  return downloadReports({
    reports: requiredReports(DATE),
    dir,
    failureDir: path.join(dir, 'failure'),
    url: site.url,
    channel: CHANNEL,
    timeouts: TIMEOUTS,
    ...extra,
  });
}

async function withSite(options, use) {
  const site = await startFakeSite(options);
  try {
    return await withTempDir((dir) => use(site, dir));
  } finally {
    await site.close();
  }
}

test('an ordinary page has no block reason', () => {
  assert.equal(blockReason({ status: 200, title: 'All Reports', text: 'Daily Reports' }), null);
});

test('an error status is a block', () => {
  assert.match(blockReason({ status: 403, title: '', text: '' }), /403/);
});

test('a challenge or denial page is a block', () => {
  for (const text of ['Access Denied', 'Please verify you are human', 'Just a moment...', 'complete the CAPTCHA']) {
    assert.ok(blockReason({ status: 200, title: '', text }), text);
  }
});

test('only the needed reports are ticked, and the zip is saved', () =>
  withSite({ html: namedRowsPage([...NEEDED, ...OTHERS]) }, async (site, dir) => {
    const lines = [];

    const result = await visit(site, dir, { log: (line) => lines.push(line) });

    assert.deepEqual(site.picked.sort(), [...NEEDED].sort());
    assert.equal(result.sourceZip, 'Reports-Daily-Multiple.zip');
    assert.equal(result.zipPath, path.join(dir, 'Reports-Daily-Multiple.zip'));
    await access(result.zipPath);
    assert.equal(site.visits.length, 1);
    const told = lines.join('\n');
    for (const step of [/page opened/, /reports found: 3 of 14/, /download started/, /file saved/]) {
      assert.match(told, step);
    }
  }));

test('rows without file names fall back to the page\'s select-all', () =>
  withSite({ html: titledRowsPage(['Bhavcopy', 'Volatility']) }, async (site, dir) => {
    await visit(site, dir);

    assert.deepEqual(site.picked.sort(), ['report-Bhavcopy', 'report-Volatility']);
  }));

test('a page holding nothing wanted downloads nothing and is no failure', () =>
  withSite({ html: namedRowsPage(OTHERS) }, async (site, dir) => {
    const result = await visit(site, dir);

    assert.equal(result, null);
    assert.deepEqual(site.picked, []);
    assert.equal(site.visits.length, 1);
  }));

test('reports of several dates are ticked in the one visit', () =>
  withSite({ html: namedRowsPage([...NEEDED, 'ael_05112026.csv', ...OTHERS]) }, async (site, dir) => {
    const reports = [...requiredReports(DATE), ...requiredReports('2026-11-05')];

    await visit(site, dir, { reports });

    assert.deepEqual(site.picked.sort(), [...NEEDED, 'ael_05112026.csv'].sort());
    assert.equal(site.visits.length, 1);
  }));

test('a refused page is one clear error from one visit, with a snapshot', () =>
  withSite({ html: '<title>Access Denied</title>', status: 403 }, async (site, dir) => {
    await assert.rejects(visit(site, dir), /blocked.*will not retry.*403/);

    assert.equal(site.visits.length, 1);
    assert.match(await readFile(path.join(dir, 'failure', 'page.html'), 'utf8'), /Access Denied/);
  }));

test('a challenge served as a success stops the run', () =>
  withSite({ html: '<title>x</title><body>Please verify you are human</body>' }, async (site, dir) => {
    await assert.rejects(visit(site, dir), /blocked.*will not retry/);

    assert.equal(site.visits.length, 1);
  }));

test('a page that never lists reports says so and is not reloaded', () =>
  withSite({ html: '<title>x</title><body>Daily Reports</body>' }, async (site, dir) => {
    await assert.rejects(visit(site, dir), /never listed its reports/);

    assert.equal(site.visits.length, 1);
  }));

test('a page without the multi-file control says so', () =>
  withSite({ html: pageWithoutControl(NEEDED) }, async (site, dir) => {
    await assert.rejects(visit(site, dir), /no multi-file download control/);
  }));

test('a download that never starts times out with one error', () =>
  withSite({ html: namedRowsPage(NEEDED), serveZip: false }, async (site, dir) => {
    await assert.rejects(visit(site, dir), /no download started/);

    assert.equal(site.visits.length, 1);
  }));

test('a host that cannot be reached is one clear error', () =>
  withTempDir(async (dir) => {
    const site = { url: 'http://127.0.0.1:9/all-reports-derivatives' };

    await assert.rejects(visit(site, dir), /could not open .* will not retry/);
  }));

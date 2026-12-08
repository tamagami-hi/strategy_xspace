import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { access, readFile } from 'node:fs/promises';
import path from 'node:path';
import { test } from 'node:test';
import { chromium } from 'playwright';
import { blockReason, downloadTable5 } from '../download.mjs';
import { challengePage, emptyPage, pageWithoutExport, startFakeSite, tablePage } from './fake-site.mjs';
import { DBIE_EXPORT, withTempDir } from './support.mjs';

const TIMEOUTS = { navigationMs: 5_000, tableMs: 1_500, downloadMs: 2_000 };
const CHANNEL = existsSync(chromium.executablePath()) ? undefined : 'chrome';

async function withSite(options, use) {
  const site = await startFakeSite(options);
  try {
    return await withTempDir((dir) => use(site, dir));
  } finally {
    await site.close();
  }
}

const visit = (site, dir) =>
  downloadTable5({ dir: path.join(dir, 'download'), failureDir: path.join(dir, 'failure'), url: site.url, channel: CHANNEL, timeouts: TIMEOUTS });

const failureSaved = (dir) => access(path.join(dir, 'failure', 'page.html'));

test('an ordinary page has no block reason', () => {
  assert.equal(blockReason({ status: 200, title: 'DBIE', text: 'Database on Indian Economy' }), null);
});

test("RBI's 418 and a challenge page are refusals", () => {
  assert.match(blockReason({ status: 418, title: '', text: '' }), /HTTP 418/);
  for (const text of ['Access Denied', 'Please verify you are human', 'Just a moment...', 'The requested URL was rejected. Request Rejected']) {
    assert.ok(blockReason({ status: 200, title: '', text }), text);
  }
});

test("the page's own Export saves Table 5 in one visit", () =>
  withSite({ html: tablePage, exportFile: DBIE_EXPORT }, async (site, dir) => {
    const result = await visit(site, dir);

    assert.equal(path.basename(result.file), site.exportName);
    assert.equal(result.sourceUrl, site.url);
    assert.deepEqual(await readFile(result.file), await readFile(DBIE_EXPORT));
    assert.deepEqual(site.visits, ['/DBIE/']);
  }));

test('an HTTP 418 stops at once, with one visit and what the page showed', () =>
  withSite({ html: '<title>418</title>', status: 418 }, async (site, dir) => {
    await assert.rejects(visit(site, dir), /refused at .*will not retry: the site answered HTTP 418/);
    assert.deepEqual(site.visits, ['/DBIE/']);
    await failureSaved(dir);
  }));

test('a challenge stops at once', () =>
  withSite({ html: challengePage }, async (site, dir) => {
    await assert.rejects(visit(site, dir), /refused .*challenge or a denial/);
    assert.deepEqual(site.visits, ['/DBIE/']);
  }));

test('a page that never shows the table times out without a retry', () =>
  withSite({ html: emptyPage }, async (site, dir) => {
    await assert.rejects(visit(site, dir), /never showed Table 5's weeks within 1500 ms, and will not retry/);
    assert.deepEqual(site.visits, ['/DBIE/']);
    await failureSaved(dir);
  }));

test('a table without its Export button stops', () =>
  withSite({ html: pageWithoutExport }, async (site, dir) => {
    await assert.rejects(visit(site, dir), /no "Export" button/);
  }));

test('an Export that downloads nothing stops', () =>
  withSite({ html: tablePage }, async (site, dir) => {
    await assert.rejects(visit(site, dir), /no download came from "Export"/);
  }));

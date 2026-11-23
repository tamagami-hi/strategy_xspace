import { mkdir, stat, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { chromium } from 'playwright';

export const REPORTS_URL = 'https://www.nseindia.com/all-reports-derivatives';

export const TIMEOUTS = {
  navigationMs: 60_000,
  rowsMs: 45_000,
  settleMs: 3_000,
  tickedMs: 3_000,
  controlMs: 15_000,
  downloadMs: 300_000,
};
const MIN_LISTED_ROWS = 2;
const MULTI_DOWNLOAD_LABEL = /multiple\s+files?\s+download|download\s+multiple/i;
const SELECT_ALL_LABEL = /select\s+all/i;
const FILE_NAME_PATTERN = /[\w-]+\.(zip|csv|gz|dat|xls|lst)\b/i;
const BLOCK_PATTERNS = [
  /access denied/i,
  /captcha/i,
  /verify you are (a )?human/i,
  /are you a (human|robot)/i,
  /just a moment/i,
  /request unsuccessful/i,
  /unusual traffic/i,
];

export const firstLine = (message) => message.split('\n')[0];

export function blockReason({ status, title, text }) {
  if (status >= 400) return `the site answered HTTP ${status}`;
  const pattern = BLOCK_PATTERNS.find((candidate) => candidate.test(`${title}\n${text}`));
  return pattern ? `the page shows a challenge or a denial (${pattern.source})` : null;
}

export async function launchBrowser({ headed, slowMo, channel, log }) {
  if (!headed) return chromium.launch({ headless: true, slowMo, channel });
  try {
    const browser = await chromium.launch({ headless: false, slowMo, channel: 'chrome' });
    log('browser: the installed Chrome');
    return browser;
  } catch (error) {
    log(`browser: Playwright's Chromium, as Chrome did not start (${firstLine(error.message)})`);
    return chromium.launch({ headless: false, slowMo });
  }
}

export async function pageBlockReason(page, status) {
  const text = await page.locator('body').innerText();
  return blockReason({ status, title: await page.title(), text });
}

export async function openReportsPage(page, url, timeouts, log) {
  let response;
  try {
    response = await page.goto(url, { waitUntil: 'domcontentloaded', timeout: timeouts.navigationMs });
  } catch (error) {
    throw new Error(`could not open ${url}, and will not retry: ${firstLine(error.message)}`);
  }
  const reason = await pageBlockReason(page, response.status());
  if (reason) throw new Error(`blocked at ${url}, and will not retry: ${reason}`);
  log(`page opened: ${url}`);
}

export async function waitForRows(page, timeouts) {
  try {
    await page.waitForFunction(
      (minimum) => document.querySelectorAll('input[type=checkbox]').length >= minimum,
      MIN_LISTED_ROWS,
      { timeout: timeouts.rowsMs },
    );
  } catch {
    const reason = await pageBlockReason(page, 200);
    if (reason) throw new Error(`blocked, and will not retry: ${reason}`);
    throw new Error(`the page never listed its reports within ${timeouts.rowsMs} ms, and will not retry`);
  }
  await page.waitForTimeout(timeouts.settleMs);
}

const rowsHtml = (boxes) =>
  boxes.evaluateAll((all) =>
    all.map((box) => {
      let row = box;
      while (row.parentElement?.querySelectorAll('input[type=checkbox]').length === 1) row = row.parentElement;
      return row.outerHTML;
    }),
  );

const reportsInRow = (html, reports) => {
  const tokens = html.match(/[\w.-]+/g) ?? [];
  return reports.filter((report) => tokens.some((token) => report.matches(token)));
};

async function tickSelectAll(page) {
  const selectAll = page.getByText(SELECT_ALL_LABEL).filter({ visible: true }).first();
  if ((await selectAll.count()) === 0) {
    throw new Error('the page shows no file names and no select-all, so its reports cannot be found');
  }
  await selectAll.dispatchEvent('click');
}

const reportName = (report) => `${report.date} ${report.label}`;

async function tickNeededReports(page, reports, log) {
  const boxes = page.locator('input[type=checkbox]');
  const rows = await rowsHtml(boxes);
  const wanted = rows
    .map((html, index) => ({ index, found: reportsInRow(html, reports) }))
    .filter((row) => row.found.length > 0);
  if (wanted.length === 0) {
    if (rows.some((html) => FILE_NAME_PATTERN.test(html))) {
      log(`reports found: none of the ${reports.length} wanted`);
      return false;
    }
    log('reports found: the rows show no file names, so using the page\'s select-all');
    await tickSelectAll(page);
    return true;
  }
  for (const row of wanted) await boxes.nth(row.index).dispatchEvent('click');
  const found = new Set(wanted.flatMap((row) => row.found.map(reportName)));
  const unlisted = reports.map(reportName).filter((name) => !found.has(name));
  const note = unlisted.length > 0 ? `, not listed: ${unlisted.join(', ')}` : '';
  log(`reports found: ${found.size} of ${reports.length}${note}`);
  return true;
}

export function nextDownload(context, timeoutMs) {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      reject(new Error(`no download started within ${timeoutMs} ms, and will not retry`));
    }, timeoutMs);
    timer.unref();
    const watch = (page) => {
      page.once('download', (download) => {
        clearTimeout(timer);
        resolve(download);
      });
    };
    context.pages().forEach(watch);
    context.on('page', watch);
  });
}

async function saveDownload(context, page, dir, timeouts, log) {
  const control = page.getByText(MULTI_DOWNLOAD_LABEL).filter({ visible: true }).first();
  try {
    await control.waitFor({ state: 'visible', timeout: timeouts.controlMs });
  } catch {
    throw new Error('the page has no multi-file download control, and will not retry');
  }
  const [download] = await Promise.all([nextDownload(context, timeouts.downloadMs), control.dispatchEvent('click')]);
  log('download started');
  const sourceZip = path.basename(download.suggestedFilename());
  const zipPath = path.join(dir, sourceZip);
  await download.saveAs(zipPath);
  log(`file saved: ${sourceZip}, ${(await stat(zipPath)).size} bytes`);
  return { zipPath, sourceZip };
}

export async function saveFailure(page, failureDir, log) {
  try {
    await mkdir(failureDir, { recursive: true });
    await writeFile(path.join(failureDir, 'page.html'), await page.content());
    await page.screenshot({ path: path.join(failureDir, 'page.png'), fullPage: true });
    log(`what the page showed is in ${failureDir}`);
  } catch (error) {
    log(`could not save what the page showed: ${firstLine(error.message)}`);
  }
}

export async function downloadReports({
  reports,
  dir,
  failureDir,
  url = REPORTS_URL,
  headed = false,
  slowMo = 0,
  channel,
  timeouts = TIMEOUTS,
  log = () => {},
}) {
  const browser = await launchBrowser({ headed, slowMo, channel, log });
  try {
    const context = await browser.newContext({ acceptDownloads: true });
    const page = await context.newPage();
    try {
      await openReportsPage(page, url, timeouts, log);
      await waitForRows(page, timeouts);
      const isAnythingTicked = await tickNeededReports(page, reports, log);
      if (!isAnythingTicked) return null;
      return await saveDownload(context, page, dir, timeouts, log);
    } catch (error) {
      await saveFailure(page, failureDir, log);
      throw error;
    }
  } finally {
    await browser.close();
  }
}

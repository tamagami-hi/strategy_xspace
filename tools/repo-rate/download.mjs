import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { chromium } from 'playwright';

export const TABLE5_URL = 'https://data.rbi.org.in/DBIE/#/dbie/wssreport5';

export const TIMEOUTS = { navigationMs: 60_000, tableMs: 45_000, downloadMs: 60_000 };

const BLOCK_PATTERNS = [
  /access denied/i,
  /captcha/i,
  /verify you are (a )?human/i,
  /are you a (human|robot)/i,
  /just a moment/i,
  /request unsuccessful/i,
  /unusual traffic/i,
  /request rejected/i,
];
const WEEK_CELL = /^[A-Z][a-z]{2} \d{1,2}, \d{4}$/;
const REPO_HEADER = 'Policy Repo Rate';
const EXPORT_LABEL = 'Export';

export const firstLine = (message) => message.split('\n')[0];

export function blockReason({ status, title, text }) {
  if (status >= 400) return `the site answered HTTP ${status}`;
  const pattern = BLOCK_PATTERNS.find((candidate) => candidate.test(`${title}\n${text}`));
  return pattern ? `the page shows a challenge or a denial (${pattern.source})` : null;
}

async function pageBlockReason(page, status) {
  const text = await page.locator('body').innerText().catch(() => '');
  return blockReason({ status, title: await page.title(), text });
}

async function openTable(page, url, timeouts, log) {
  let response;
  try {
    response = await page.goto(url, { waitUntil: 'domcontentloaded', timeout: timeouts.navigationMs });
  } catch (error) {
    throw new Error(`could not open ${url}, and will not retry: ${firstLine(error.message)}`);
  }
  const reason = await pageBlockReason(page, response?.status() ?? 0);
  if (reason) throw new Error(`refused at ${url}, and will not retry: ${reason}`);
  log(`page opened: ${url}`);
  try {
    await page.waitForFunction(
      ({ header, week }) =>
        [...document.querySelectorAll('th')].some((cell) => cell.innerText.trim() === header) &&
        [...document.querySelectorAll('td')].some((cell) => new RegExp(week).test(cell.innerText.trim())),
      { header: REPO_HEADER, week: WEEK_CELL.source },
      { timeout: timeouts.tableMs },
    );
  } catch {
    const blocked = await pageBlockReason(page, 200);
    if (blocked) throw new Error(`refused, and will not retry: ${blocked}`);
    throw new Error(`the page never showed Table 5's weeks within ${timeouts.tableMs} ms, and will not retry`);
  }
}

async function exportTable(page, dir, timeouts, log) {
  const control = page.getByRole('button', { name: EXPORT_LABEL, exact: true });
  if ((await control.count()) === 0) throw new Error(`the page has no "${EXPORT_LABEL}" button, and will not retry`);
  let download;
  try {
    [download] = await Promise.all([page.waitForEvent('download', { timeout: timeouts.downloadMs }), control.first().click()]);
  } catch (error) {
    throw new Error(`no download came from "${EXPORT_LABEL}", and will not retry: ${firstLine(error.message)}`);
  }
  const name = path.basename(download.suggestedFilename());
  const target = path.join(dir, name);
  await download.saveAs(target);
  log(`file saved: ${name}`);
  return target;
}

async function saveFailure(page, failureDir, log) {
  try {
    await mkdir(failureDir, { recursive: true });
    await writeFile(path.join(failureDir, 'page.html'), await page.content());
    await page.screenshot({ path: path.join(failureDir, 'page.png'), fullPage: true });
    log(`what the page showed is in ${failureDir}`);
  } catch (error) {
    log(`could not save what the page showed: ${firstLine(error.message)}`);
  }
}

export async function downloadTable5({ dir, failureDir, url = TABLE5_URL, headed = false, channel, timeouts = TIMEOUTS, log = () => {} }) {
  await mkdir(dir, { recursive: true });
  const browser = await chromium.launch({ headless: !headed, channel });
  try {
    const context = await browser.newContext({ acceptDownloads: true });
    const page = await context.newPage();
    try {
      await openTable(page, url, timeouts, log);
      return { file: await exportTable(page, dir, timeouts, log), sourceUrl: url };
    } catch (error) {
      await saveFailure(page, failureDir, log);
      throw error;
    }
  } finally {
    await browser.close();
  }
}

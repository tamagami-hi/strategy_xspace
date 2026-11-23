import { mkdir, rename, stat } from 'node:fs/promises';
import path from 'node:path';
import {
  REPORTS_URL,
  firstLine,
  TIMEOUTS,
  launchBrowser,
  openReportsPage,
  pageBlockReason,
  saveFailure,
  waitForRows,
} from './download.mjs';

const SECTION = '#cr_deriv_equity_archives';
const TAB = `a[href="${SECTION}"]`;
const DATE_INPUT = `${SECTION}_date`;
const DOWNLOAD = `${SECTION}_downloadbtn`;
const CALENDAR_BUTTON = `${SECTION} .gj-datepicker button`;
const ROWS = `${SECTION} .reportsDownload`;
const NOT_SERVED = '#error-snackbar';
const NEEDED = [
  /Span Risk Parameter File/i,
  /Daily Settlement Prices/i,
  /Daily Volatility/i,
  /Security in ban period/i,
  /Exposure Limit file/i,
  /Contract wise ELM file/i,
  /UDiFF Common Bhavcopy Final/i,
  /MII - Contract File/i,
  /NCL Contract Delta/i,
];
const MOST_MONTHS = 60;
const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
const PARTIAL_SUFFIX = '.part';

export class DayUnavailable extends Error {}

export class DayNotServed extends Error {}

const partsOf = (date) => {
  const [year, month, day] = date.split('-').map(Number);
  return { year, month, day };
};

export const zipNameOf = (date) => {
  const [year, month, day] = date.split('-');
  return `Reports-Archives-Multiple-${day}${month}${year}.zip`;
};

export function dateShown(text) {
  const match = /^(\d{1,2})[-/ .]([A-Za-z]{3,9}|\d{1,2})[-/ .](\d{4})$/.exec(text.trim());
  if (!match) return null;
  const [, day, monthText, year] = match;
  const named = MONTHS.indexOf(monthText.slice(0, 3).toLowerCase());
  const month = named === -1 ? Number(monthText) : named + 1;
  return { year: Number(year), month, day: Number(day) };
}

const sameDay = (left, right) =>
  left !== null && left.year === right.year && left.month === right.month && left.day === right.day;

async function press(control, name, timeouts) {
  try {
    await control.waitFor({ state: 'visible', timeout: timeouts.controlMs });
  } catch {
    throw new Error(`${name} did not appear within ${timeouts.controlMs} ms, and will not retry`);
  }
  await control.dispatchEvent('click');
}

async function openArchives(page, timeouts) {
  const dateBox = page.locator(DATE_INPUT);
  if (await dateBox.isVisible()) return;
  await press(page.locator(TAB).first(), 'the Archives tab', timeouts);
  await dateBox.waitFor({ state: 'visible', timeout: timeouts.controlMs });
}

async function calendarGuid(page, timeouts) {
  const made = page.waitForFunction(
    (selector) => document.querySelector(selector)?.getAttribute('data-guid') || false,
    DATE_INPUT,
    { timeout: timeouts.controlMs },
  );
  try {
    return await (await made).jsonValue();
  } catch {
    throw new Error(`the page never set up its calendar within ${timeouts.controlMs} ms, and will not retry`);
  }
}

async function openCalendar(page, timeouts) {
  const guid = await calendarGuid(page, timeouts);
  const calendar = page.locator(`.gj-picker[guid="${guid}"]`);
  if (!(await calendar.isVisible())) {
    await press(page.locator(CALENDAR_BUTTON), 'the calendar button', timeouts);
    await calendar.waitFor({ state: 'visible', timeout: timeouts.controlMs });
  }
  return calendar;
}

const monthsShown = async (calendar) =>
  Number(await calendar.getAttribute('year')) * 12 + Number(await calendar.getAttribute('month'));

async function turnTo(calendar, wanted, timeouts) {
  const target = wanted.year * 12 + (wanted.month - 1);
  for (let step = 0; step <= MOST_MONTHS; step += 1) {
    const off = target - (await monthsShown(calendar));
    if (off === 0) return;
    const arrows = calendar.locator(':is([role="navigator"], [data-role="navigator"]) > div');
    const arrow = off < 0 ? arrows.first() : arrows.last();
    const before = await monthsShown(calendar);
    await press(arrow, 'the calendar arrow', timeouts);
    const moved = await calendar.evaluate(
      (node, was) =>
        Number(node.getAttribute('year')) * 12 + Number(node.getAttribute('month')) !== was,
      before,
    );
    if (!moved) throw new Error('the calendar did not turn to the month asked for, and will not retry');
  }
  throw new Error('the calendar never reached the month asked for, and will not retry');
}

async function closeCalendar(page, calendar, timeouts) {
  if (await calendar.isVisible()) await press(page.locator(CALENDAR_BUTTON), 'the calendar button', timeouts);
}

async function pickDate(page, date, timeouts) {
  const wanted = partsOf(date);
  const calendar = await openCalendar(page, timeouts);
  await turnTo(calendar, wanted, timeouts);
  const cell = calendar.locator(`td[day="${wanted.day}"][month="${wanted.month - 1}"][year="${wanted.year}"]`);
  if ((await cell.count()) === 0 || (await cell.first().evaluate((node) => node.classList.contains('disabled')))) {
    await closeCalendar(page, calendar, timeouts);
    throw new DayUnavailable(`${date}: not offered by the calendar`);
  }
  await press(cell.first().locator('div').first(), 'the day in the calendar', timeouts);
  const shown = dateShown(await page.locator(DATE_INPUT).inputValue());
  if (!sameDay(shown, wanted)) {
    throw new Error(`the date box shows ${await page.locator(DATE_INPUT).inputValue()}, not ${date}`);
  }
}

async function tickNeeded(page, date, log) {
  const rows = page.locator(ROWS);
  const wanted = await rows.evaluateAll(
    (all, sources) => all.map((row) => sources.some((source) => new RegExp(source, 'i').test(row.querySelector('label')?.textContent ?? ''))),
    NEEDED.map((pattern) => pattern.source),
  );
  const unmatched = [];
  for (const [at, pattern] of NEEDED.entries()) {
    const found = await rows.evaluateAll((all, source) => all.some((row) => new RegExp(source, 'i').test(row.querySelector('label')?.textContent ?? '')), pattern.source);
    if (!found) unmatched.push(NEEDED[at].source);
  }
  if (unmatched.length > 0) throw new Error(`the page lists no report for ${unmatched.join(', ')} on ${date}, and will not retry`);
  let ticked = 0;
  for (const [at, want] of wanted.entries()) {
    const box = rows.nth(at).locator('input[type=checkbox]');
    if ((await box.isChecked()) !== want) await box.dispatchEvent('click');
    if ((await box.isChecked()) !== want) throw new Error(`a report did not stay ${want ? 'ticked' : 'unticked'} on ${date}, and will not retry`);
    if (want) ticked += 1;
  }
  log(`${date}: ticked the ${ticked} reports needed, of ${wanted.length}`);
}

function nextDownload(page, timeoutMs) {
  return new Promise((resolve, reject) => {
    const stop = () => {
      clearTimeout(timer);
      page.off('download', take);
      page.off('popup', fromPopup);
    };
    const take = (download) => {
      stop();
      resolve(download);
    };
    const fromPopup = (popup) => popup.once('download', take);
    const timer = setTimeout(() => {
      stop();
      reject(new Error(`no download started within ${timeoutMs} ms, and will not retry`));
    }, timeoutMs);
    page.on('download', take);
    page.on('popup', fromPopup);
  });
}

async function notServed(page, date) {
  const note = (await page.locator(NOT_SERVED).textContent().catch(() => null))?.trim();
  if (!note || !/not found|unavailable/i.test(note)) return;
  throw new DayNotServed(`${date}: NSE answered "${note}"`);
}

async function startDownload({ page, date, timeouts, log }) {
  const reason = await pageBlockReason(page, 200);
  if (reason) throw new Error(`blocked, and will not retry: ${reason}`);
  await pickDate(page, date, timeouts);
  await page.waitForTimeout(timeouts.settleMs);
  await tickNeeded(page, date, log);
  await page.waitForTimeout(timeouts.tickedMs);
  await page.evaluate((selector) => document.querySelector(selector)?.replaceChildren(), NOT_SERVED);
  const control = page.locator(DOWNLOAD);
  const waited = nextDownload(page, timeouts.downloadMs);
  waited.catch(() => {});
  const answered = page
    .waitForFunction(
      (selector) => /not found|unavailable/i.test(document.querySelector(selector)?.textContent ?? ''),
      NOT_SERVED,
      { timeout: timeouts.downloadMs },
    )
    .then(() => null)
    .catch(() => null);
  await press(control, 'the multi-file download', timeouts);
  const download = await Promise.race([waited, answered]);
  if (!download) await notServed(page, date);
  if (!download) throw new Error(`no download started within ${timeouts.downloadMs} ms, and will not retry`);
  const sourceZip = path.basename(download.suggestedFilename());
  if (sourceZip !== zipNameOf(date)) {
    throw new Error(`the page offered ${sourceZip} for ${date}, which is another day's archive, and will not retry`);
  }
  log(`${date}: download started`);
  return { download, sourceZip };
}

async function saveDownload({ download, sourceZip, date, dir, log }) {
  const zipPath = path.join(dir, sourceZip);
  await download.saveAs(`${zipPath}${PARTIAL_SUFFIX}`);
  await rename(`${zipPath}${PARTIAL_SUFFIX}`, zipPath);
  log(`${date}: file saved: ${sourceZip}, ${(await stat(zipPath)).size} bytes`);
  return zipPath;
}

async function openTab(context, { url, timeouts, log }) {
  const page = await context.newPage();
  await openReportsPage(page, url, timeouts, log);
  await waitForRows(page, timeouts);
  await openArchives(page, timeouts);
  return page;
}

export async function downloadArchives({
  dates,
  dir,
  failureDir,
  url = REPORTS_URL,
  headed = false,
  slowMo = 0,
  channel,
  pauseMs = 60_000,
  downloads = 1,
  timeouts = TIMEOUTS,
  onZip = async () => {},
  sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
  log = () => {},
}) {
  await mkdir(dir, { recursive: true });
  const browser = await launchBrowser({ headed, slowMo, channel, log });
  const waiting = [...dates];
  const downloaded = [];
  const unavailable = [];
  const unserved = [];
  let failure = null;
  let started = 0;
  let turns = Promise.resolve();
  const myTurn = () => {
    turns = turns.then(async () => {
      if (started > 0) await sleep(pauseMs);
      started += 1;
    });
    return turns;
  };
  const stopAt = async (page, error) => {
    failure ??= error;
    await saveFailure(page, failureDir, log);
  };
  const workTab = async (page) => {
    while (waiting.length > 0 && !failure) {
      const date = waiting.shift();
      await myTurn();
      if (failure) break;
      let startedDay;
      try {
        startedDay = await startDownload({ page, date, timeouts, log });
      } catch (error) {
        if (error instanceof DayNotServed) {
          log(error.message);
          unserved.push(date);
          continue;
        }
        if (!(error instanceof DayUnavailable)) {
          await stopAt(page, error);
          break;
        }
        log(error.message);
        unavailable.push(date);
        continue;
      }
      try {
        const zipPath = await saveDownload({ ...startedDay, date, dir, log });
        downloaded.push(date);
        await onZip(date, zipPath);
      } catch (error) {
        await stopAt(page, new Error(`${date}: the download failed: ${firstLine(error.message)}, and will not retry`));
      }
    }
  };
  try {
    const context = await browser.newContext({ acceptDownloads: true });
    const pages = [];
    for (let tab = 0; tab < Math.min(downloads, dates.length); tab += 1) {
      const page = await openTab(context, { url, timeouts, log }).catch(async (error) => {
        const shown = context.pages().at(-1);
        if (shown) await saveFailure(shown, failureDir, log);
        throw error;
      });
      pages.push(page);
    }
    await Promise.all(pages.map(workTab));
    if (failure) throw failure;
  } finally {
    await browser.close();
  }
  return { downloaded, unavailable, unserved };
}

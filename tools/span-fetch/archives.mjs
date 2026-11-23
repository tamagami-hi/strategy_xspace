import { mkdir, rename, stat } from 'node:fs/promises';
import path from 'node:path';
import {
  REPORTS_URL,
  firstLine,
  TIMEOUTS,
  launchBrowser,
  nextDownload,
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
const SELECT_ALL = `${SECTION} input.check_uncheck`;
const ROWS = `${SECTION} .reportsDownload`;
const BOXES = `${ROWS} input[type=checkbox]`;
const DISCONTINUED = /discontinued/i;
const MOST_MONTHS = 60;
const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
const PARTIAL_SUFFIX = '.part';

export class DayUnavailable extends Error {}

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

const tickedCount = (boxes) => boxes.evaluateAll((all) => all.filter((box) => box.checked).length);

async function untickDiscontinued(page) {
  const rows = page.locator(ROWS);
  const old = await rows.evaluateAll(
    (all, source) => all.flatMap((row, at) => (new RegExp(source, 'i').test(row.textContent) ? [at] : [])),
    DISCONTINUED.source,
  );
  for (const at of old) {
    const box = rows.nth(at).locator('input[type=checkbox]');
    if (await box.isChecked()) await box.dispatchEvent('click');
  }
  return old.length;
}

async function tickEverything(page, date, timeouts, log) {
  const boxes = page.locator(BOXES);
  const total = await boxes.count();
  for (let attempt = 0; attempt < 2 && (await tickedCount(boxes)) < total; attempt += 1) {
    await page.locator(SELECT_ALL).first().dispatchEvent('click');
  }
  const left = await untickDiscontinued(page);
  const ticked = await tickedCount(boxes);
  if (ticked === 0) throw new DayUnavailable(`${date}: no report can be ticked`);
  if (ticked !== total - left) throw new Error(`${ticked} reports stayed ticked on ${date}, not ${total - left}, and will not retry`);
  log(`${date}: ticked ${ticked} of ${total} reports, ${left} discontinued left out`);
}

async function startDownload({ context, page, date, timeouts, log }) {
  const reason = await pageBlockReason(page, 200);
  if (reason) throw new Error(`blocked, and will not retry: ${reason}`);
  await pickDate(page, date, timeouts);
  await page.waitForTimeout(timeouts.settleMs);
  await tickEverything(page, date, timeouts, log);
  await page.waitForTimeout(timeouts.tickedMs);
  const control = page.locator(DOWNLOAD);
  const [download] = await Promise.all([
    nextDownload(context, timeouts.downloadMs),
    press(control, 'the multi-file download', timeouts),
  ]);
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
  const downloaded = [];
  const unavailable = [];
  const running = new Set();
  let failure = null;
  const finish = async (started) => {
    try {
      const zipPath = await saveDownload({ ...started, dir, log });
      downloaded.push(started.date);
      await onZip(started.date, zipPath);
    } catch (error) {
      failure ??= new Error(`${started.date}: the download failed: ${firstLine(error.message)}, and will not retry`);
    }
  };
  try {
    const context = await browser.newContext({ acceptDownloads: true });
    const page = await context.newPage();
    try {
      await openReportsPage(page, url, timeouts, log);
      await waitForRows(page, timeouts);
      await openArchives(page, timeouts);
      for (const [index, date] of dates.entries()) {
        if (failure) break;
        if (index > 0) await sleep(pauseMs);
        try {
          const started = { date, ...(await startDownload({ context, page, date, timeouts, log })) };
          const task = finish(started).finally(() => running.delete(task));
          running.add(task);
          if (running.size >= downloads) await Promise.race(running);
        } catch (error) {
          if (!(error instanceof DayUnavailable)) throw error;
          log(error.message);
          unavailable.push(date);
        }
      }
      await Promise.all(running);
      if (failure) throw failure;
    } catch (error) {
      await Promise.allSettled(running);
      await saveFailure(page, failureDir, log);
      throw error;
    }
  } finally {
    await browser.close();
  }
  return { downloaded, unavailable };
}

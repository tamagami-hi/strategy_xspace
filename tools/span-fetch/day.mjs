import { mkdir, rm } from 'node:fs/promises';
import path from 'node:path';
import { isDayComplete, partialDates, pendingReports, storeDay } from './store.mjs';

const INTRADAY_SPAN = /\.i[1-5]$/;

async function datesToFetch(out, date) {
  const partials = await partialDates(out);
  if (await isDayComplete(out, date)) return partials;
  return [...new Set([...partials, date])].sort();
}

const nothingLine = (dates) => `nothing for ${dates.join(', ')} on the page: a holiday, or not published yet`;

const failingLabels = (day, today) =>
  day.date === today && day.files.length > 0 ? day.missing.filter((label) => INTRADAY_SPAN.test(label)) : [];

function tellDay(day, today, log) {
  if (day.status === 'empty') {
    log(nothingLine([day.date]));
    return;
  }
  const failing = failingLabels(day, today);
  const waiting = day.missing.filter((label) => !failing.includes(label));
  if (waiting.length > 0) log(`${day.date}: waiting for ${waiting.join(', ')}, the next run takes them`);
}

function failureOf(days, today) {
  const failing = days.flatMap((day) => failingLabels(day, today));
  return failing.length > 0 ? `${today} is missing ${failing.join(', ')}` : null;
}

async function storeDays({ source, dates, date, out, fetchedAt, log }) {
  const days = [];
  for (const day of dates) {
    const stored = await storeDay({ ...source, date: day, out, fetchedAt, log });
    tellDay(stored, date, log);
    days.push(stored);
  }
  return { status: 'stored', days, failure: failureOf(days, date) };
}

export async function fetchDay({ date, out, zip, download, now = () => new Date(), log = () => {} }) {
  await mkdir(out, { recursive: true });
  const dates = await datesToFetch(out, date);
  if (dates.length === 0) {
    log(`${date} is already complete: nothing to do`);
    return { status: 'skipped', days: [], failure: null };
  }
  const reports = (await Promise.all(dates.map((day) => pendingReports(out, day)))).flat();
  const work = path.join(out, `.download-${date}`);
  await rm(work, { recursive: true, force: true });
  await mkdir(work);
  try {
    const source = zip
      ? { zipPath: zip, sourceZip: path.basename(zip) }
      : await download({ reports, dir: work, failureDir: path.join(out, '.last-failure'), log });
    if (!source) {
      log(nothingLine(dates));
      return { status: 'nothing', days: [], failure: null };
    }
    return await storeDays({ source, dates, date, out, fetchedAt: now().toISOString(), log });
  } finally {
    await rm(work, { recursive: true, force: true });
    log('removed the download and every report not kept');
  }
}

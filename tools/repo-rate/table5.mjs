import { Unreadable, columnIndex } from './xlsx.mjs';

const LABEL_COLUMN = 'B';
const REPO_LABEL = 'Policy Repo Rate';
const DBIE_WEEK_LABEL = 'Week Ended';
const WSS_WEEK_LABEL = 'Item/Week Ended';
const MONTHS = { Jan: 1, Feb: 2, Mar: 3, Apr: 4, May: 5, Jun: 6, Jul: 7, Aug: 8, Sep: 9, Sept: 9, Oct: 10, Nov: 11, Dec: 12 };
const WSS_DATE = /^([A-Z][a-z]{2,3})\.? (\d{1,2})$/;
const EXCEL_EPOCH_MS = Date.UTC(1899, 11, 30);
const DAY_MS = 86_400_000;
const YEAR_AGO_MIN_DAYS = 300;

export const FORM = { dbieExport: 'dbie_export', wssTable: 'wss_table' };

const label = (value) => (typeof value === 'string' ? value.replace(/\s+/g, ' ').trim() : value);
const labelOf = (row) => label(row?.cells.get(LABEL_COLUMN));
const byColumn = (cells) => [...cells.entries()].sort(([a], [b]) => columnIndex(a) - columnIndex(b));

export const daysBetween = (from, to) => (Date.parse(to) - Date.parse(from)) / DAY_MS;

function isoDate(year, month, day) {
  const date = new Date(Date.UTC(year, month - 1, day));
  if (date.getUTCFullYear() !== year || date.getUTCMonth() !== month - 1 || date.getUTCDate() !== day) {
    throw new Unreadable(`${year}-${month}-${day} is not a date`);
  }
  return date.toISOString().slice(0, 10);
}

function percent(value) {
  if (typeof value === 'number' && Number.isFinite(value)) return value;
  if (typeof value === 'string' && /^\d+(\.\d+)?$/.test(value.trim())) return Number(value);
  return null;
}

const rowAfter = (rows, row) => rows.find((candidate) => candidate.row === row.row + 1);

function readDbieExport(rows, weekRow) {
  const header = rowAfter(rows, weekRow);
  if (labelOf(header) !== DBIE_WEEK_LABEL) throw new Unreadable('the export has no column headers under "Week Ended"');
  const repoColumn = byColumn(header.cells).find(([, value]) => label(value) === REPO_LABEL)?.[0];
  if (!repoColumn) throw new Unreadable(`the export has no "${REPO_LABEL}" column`);
  return rows
    .filter((row) => row.row > header.row && typeof row.cells.get(LABEL_COLUMN) === 'number')
    .map((row) => ({
      week_ended: new Date(EXCEL_EPOCH_MS + row.cells.get(LABEL_COLUMN) * DAY_MS).toISOString().slice(0, 10),
      policy_repo_pct: percent(row.cells.get(repoColumn)),
    }));
}

function wssWeekDates(yearRow, dateRow) {
  if (!dateRow) throw new Unreadable('the table has no row of week dates');
  const years = byColumn(yearRow.cells).filter(([column, value]) => column !== LABEL_COLUMN && Number.isInteger(value));
  return byColumn(dateRow.cells)
    .filter(([column]) => column !== LABEL_COLUMN)
    .map(([column, value]) => {
      const match = label(value)?.match?.(WSS_DATE);
      const month = match && MONTHS[match[1]];
      if (!month) throw new Unreadable(`"${value}" in ${column}${dateRow.row} is not a week date`);
      const year = years.filter(([yearColumn]) => columnIndex(yearColumn) <= columnIndex(column)).at(-1)?.[1];
      if (!year) throw new Unreadable(`the week in ${column}${dateRow.row} has no year`);
      return { column, week_ended: isoDate(year, month, Number(match[2])) };
    });
}

function readWssTable(rows, yearRow) {
  const dateRow = rowAfter(rows, yearRow);
  const dates = wssWeekDates(yearRow, dateRow);
  const repoRow = rows.find((row) => row.row > dateRow.row && labelOf(row) === REPO_LABEL);
  if (!repoRow) throw new Unreadable(`the table has no "${REPO_LABEL}" row`);
  if (dates.length < 2) throw new Unreadable('the table has no weeks beside its year-ago column');
  const [yearAgo, ...weeks] = dates;
  if (daysBetween(yearAgo.week_ended, weeks[0].week_ended) < YEAR_AGO_MIN_DAYS) {
    throw new Unreadable(`the first column, ${yearAgo.week_ended}, is not the year-ago week before ${weeks[0].week_ended}`);
  }
  return weeks.map(({ column, week_ended }) => ({ week_ended, policy_repo_pct: percent(repoRow.cells.get(column)) }));
}

function checkedWeeks(weeks) {
  const known = weeks.filter((week) => week.policy_repo_pct !== null).sort((a, b) => a.week_ended.localeCompare(b.week_ended));
  if (known.length === 0) throw new Unreadable(`no week in the file has a ${REPO_LABEL}`);
  known.slice(1).forEach((week, index) => {
    if (week.week_ended === known[index].week_ended) throw new Unreadable(`the week ended ${week.week_ended} appears twice`);
  });
  return known;
}

export function readTable5(rows) {
  const dbieRow = rows.find((row) => labelOf(row) === DBIE_WEEK_LABEL);
  if (dbieRow) return { form: FORM.dbieExport, weeks: checkedWeeks(readDbieExport(rows, dbieRow)) };
  const wssRow = rows.find((row) => labelOf(row) === WSS_WEEK_LABEL);
  if (wssRow) return { form: FORM.wssTable, weeks: checkedWeeks(readWssTable(rows, wssRow)) };
  throw new Unreadable(`the file is not RBI's Table 5: no "${DBIE_WEEK_LABEL}" or "${WSS_WEEK_LABEL}" row`);
}

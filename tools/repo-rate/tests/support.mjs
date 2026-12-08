import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import yazl from 'yazl';

export const fixture = (name) => fileURLToPath(new URL(`./fixtures/${name}`, import.meta.url));

export const WSS_DEC = fixture('wss-t5-2026-12-04.xlsx');
export const WSS_OCT = fixture('wss-t5-2026-10-30.xlsx');
export const DBIE_EXPORT = fixture('dbie-wss5-export-2026-12-08.xlsx');
export const DBIE_VISIBLE = fixture('dbie-wss5-visible-2021-2025.json');

export async function withTempDir(use) {
  const dir = await mkdtemp(path.join(os.tmpdir(), 'repo-rate-'));
  try {
    return await use(dir);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

const escape = (text) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

const cell = (reference, value) =>
  typeof value === 'number'
    ? `<c r="${reference}"><v>${value}</v></c>`
    : `<c r="${reference}" t="inlineStr"><is><t>${escape(value)}</t></is></c>`;

export function sheetXml(rows) {
  const body = Object.entries(rows)
    .map(([row, cells]) => {
      const inner = Object.entries(cells)
        .map(([column, value]) => cell(`${column}${row}`, value))
        .join('');
      return `<row r="${row}">${inner}</row>`;
    })
    .join('');
  return `<?xml version="1.0" encoding="UTF-8"?><worksheet><sheetData>${body}</sheetData></worksheet>`;
}

export function zipBuffer(entries) {
  return new Promise((resolve, reject) => {
    const zip = new yazl.ZipFile();
    for (const [name, content] of Object.entries(entries)) zip.addBuffer(Buffer.from(content), name);
    zip.end();
    const chunks = [];
    zip.outputStream.on('data', (chunk) => chunks.push(chunk));
    zip.outputStream.on('end', () => resolve(Buffer.concat(chunks)));
    zip.outputStream.on('error', reject);
  });
}

export const workbook = (rows) => zipBuffer({ 'xl/worksheets/sheet1.xml': sheetXml(rows) });

export const excelSerial = (date) => (Date.parse(date) - Date.UTC(1899, 11, 30)) / 86_400_000;

export function dbieRows(weeks, repoHeader = 'Policy Repo Rate') {
  const rows = {
    2: { B: 'Ratios and Rates' },
    6: { B: 'Week Ended', C: 'Ratios', E: 'Rates' },
    7: { B: 'Week Ended', C: 'Cash Reserve Ratio', D: 'Statutory Liquidity Ratio', E: repoHeader, F: 'Fixed Reverse Repo Rate' },
  };
  [...weeks].reverse().forEach(([date, repo], index) => {
    rows[8 + index] = { B: excelSerial(date), C: 3, D: 18, E: repo, F: 3.35 };
  });
  rows[9 + weeks.length] = { B: 'See Notes on Tables' };
  return rows;
}

export const dbieExport = (weeks) => workbook(dbieRows(weeks));

export function wssRows({ years, dates, repo }) {
  const columns = ['C', 'D', 'E', 'F', 'G', 'H'];
  const at = (values) => Object.fromEntries(values.map((value, index) => [columns[index], value]).filter(([, value]) => value !== null));
  return {
    2: { B: '5. Ratios and Rates' },
    13: { B: 'Item/Week Ended', ...at(years) },
    14: at(dates),
    15: at(dates.map((_, index) => index + 1)),
    20: { B: 'Rates' },
    21: { B: 'Policy Repo Rate', ...at(repo) },
    22: { B: 'Fixed Reverse Repo Rate', ...at(dates.map(() => 3.35)) },
  };
}

export async function writeWorkbook(dir, name, rows) {
  const target = path.join(dir, name);
  await writeFile(target, await workbook(rows));
  return target;
}

export const decisionsDocument = (dates) => ({
  decisions: dates.map((date) => ({ date, source: `RBI press release of ${date}` })),
});

export async function writeDecisions(dir, dates) {
  const target = path.join(dir, 'mpc-dates.json');
  await writeFile(target, JSON.stringify(decisionsDocument(dates)));
  return target;
}

import { promisify } from 'node:util';
import yauzl from 'yauzl';

const openBuffer = promisify(yauzl.fromBuffer);
const SHEET_ENTRY = /^xl\/worksheets\/[^/]+\.xml$/;
const SHARED_STRINGS_ENTRY = 'xl/sharedStrings.xml';
const CELL = /<c\b([^>]*?)(?:\/>|>([\s\S]*?)<\/c>)/g;
const SHARED_STRING = /<si>([\s\S]*?)<\/si>|<si\/>/g;
const TEXT_RUN = /<t(?:\s[^>]*)?>([\s\S]*?)<\/t>/g;
const ENTITIES = { lt: '<', gt: '>', amp: '&', quot: '"', apos: "'" };

export class Unreadable extends Error {}

const decode = (xml) =>
  xml.replace(/&(#x[0-9a-f]+|#\d+|\w+);/gi, (whole, name) => {
    if (name[0] !== '#') return ENTITIES[name] ?? whole;
    return String.fromCodePoint(name[1].toLowerCase() === 'x' ? parseInt(name.slice(2), 16) : Number(name.slice(1)));
  });

const textOf = (xml) => [...xml.matchAll(TEXT_RUN)].map((run) => decode(run[1])).join('');

const attribute = (attributes, name) => attributes.match(new RegExp(`\\b${name}="([^"]*)"`))?.[1];

async function readEntries(buffer, wanted) {
  let zipfile;
  try {
    zipfile = await openBuffer(buffer, { lazyEntries: true });
  } catch (error) {
    throw new Unreadable(`the file is not an xlsx workbook (${error.message})`);
  }
  const entries = new Map();
  await new Promise((resolve, reject) => {
    zipfile.once('error', reject);
    zipfile.once('end', resolve);
    zipfile.on('entry', (entry) => {
      if (!wanted(entry.fileName)) {
        zipfile.readEntry();
        return;
      }
      zipfile.openReadStream(entry, async (error, stream) => {
        if (error) {
          zipfile.close();
          reject(error);
          return;
        }
        const chunks = [];
        for await (const chunk of stream) chunks.push(chunk);
        entries.set(entry.fileName, Buffer.concat(chunks).toString('utf8'));
        zipfile.readEntry();
      });
    });
    zipfile.readEntry();
  });
  return entries;
}

function cellValue(attributes, inner, sharedStrings) {
  const type = attribute(attributes, 't');
  if (type === 'inlineStr') return textOf(inner);
  const raw = inner.match(/<v>([\s\S]*?)<\/v>/)?.[1];
  if (raw === undefined) return undefined;
  if (type === 's') return sharedStrings[Number(raw)];
  if (type === 'str' || type === 'e') return decode(raw);
  if (type === 'b') return raw === '1';
  return Number(raw);
}

export const columnIndex = (letters) => [...letters].reduce((total, letter) => total * 26 + letter.charCodeAt(0) - 64, 0);

export function parseSheet(sheetXml, sharedStrings = []) {
  const rows = new Map();
  for (const [, attributes, inner = ''] of sheetXml.matchAll(CELL)) {
    const reference = attribute(attributes, 'r')?.match(/^([A-Z]+)(\d+)$/);
    if (!reference) throw new Unreadable('a cell has no reference');
    const value = cellValue(attributes, inner, sharedStrings);
    if (value === undefined || value === '') continue;
    const row = Number(reference[2]);
    if (!rows.has(row)) rows.set(row, new Map());
    rows.get(row).set(reference[1], value);
  }
  return [...rows.entries()].sort(([a], [b]) => a - b).map(([row, cells]) => ({ row, cells }));
}

export async function readWorkbook(buffer) {
  const entries = await readEntries(buffer, (name) => SHEET_ENTRY.test(name) || name === SHARED_STRINGS_ENTRY);
  const sheets = [...entries.keys()].filter((name) => SHEET_ENTRY.test(name));
  if (sheets.length !== 1) throw new Unreadable(`the workbook holds ${sheets.length} sheets, not one`);
  const sharedXml = entries.get(SHARED_STRINGS_ENTRY) ?? '';
  const sharedStrings = [...sharedXml.matchAll(SHARED_STRING)].map((match) => textOf(match[1] ?? ''));
  return parseSheet(entries.get(sheets[0]), sharedStrings);
}

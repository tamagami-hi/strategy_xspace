import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { Unreadable, columnIndex, readWorkbook } from '../xlsx.mjs';
import { DBIE_EXPORT, WSS_DEC, sheetXml, workbook, zipBuffer } from './support.mjs';

const rowLabelled = (rows, text) => rows.find((row) => row.cells.get('B') === text);

test('the WSS table reads its shared strings and numbers', async () => {
  const rows = await readWorkbook(await readFile(WSS_DEC));

  const repo = rowLabelled(rows, 'Policy Repo Rate');
  assert.deepEqual([...repo.cells.values()], ['Policy Repo Rate', 5.5, 5.5, 5.5, 5.5, 5.5, 5.5]);
  assert.equal(rowLabelled(rows, 'Item/Week Ended').cells.get('D'), 2026);
  assert.equal(rows.find((row) => row.row === 14).cells.get('H'), 'Nov. 27');
});

test("DBIE's export reads its date serials and inline strings", async () => {
  const rows = await readWorkbook(await readFile(DBIE_EXPORT));

  const header = rows.find((row) => row.row === 7);
  assert.equal(header.cells.get('E'), 'Policy Repo Rate');
  assert.deepEqual([rows.find((row) => row.row === 8).cells.get('B'), rows.find((row) => row.row === 8).cells.get('E')], [46353, 5.5]);
});

test('entities and inline text are decoded', async () => {
  const xml = sheetXml({ 3: { B: 'Term Deposit Rate >1 Year & more' } }).replace(
    '</row>',
    '<c r="C3" t="inlineStr"><is><t>A&#x42;&#67;</t></is></c><c r="D3" t="str"><v>8.40&lt;10.00</v></c></row>',
  );
  const rows = await readWorkbook(await zipBuffer({ 'xl/worksheets/sheet1.xml': xml }));

  assert.equal(rows[0].cells.get('B'), 'Term Deposit Rate >1 Year & more');
  assert.equal(rows[0].cells.get('C'), 'ABC');
  assert.equal(rows[0].cells.get('D'), '8.40<10.00');
});

test('rows come in order, and empty cells are left out', async () => {
  const xml = sheetXml({ 9: { C: 2 }, 4: { B: 'x' } }).replace('<row r="4">', '<row r="4"><c r="Z4"/>');
  const rows = await readWorkbook(await zipBuffer({ 'xl/worksheets/sheet1.xml': xml }));

  assert.deepEqual(
    rows.map((row) => [row.row, [...row.cells.keys()]]),
    [
      [4, ['B']],
      [9, ['C']],
    ],
  );
});

test('a file that is not a workbook is unreadable', async () => {
  await assert.rejects(readWorkbook(Buffer.from('<html>418 I am a teapot</html>')), Unreadable);
});

test('a workbook with two sheets is unreadable', async () => {
  const xml = sheetXml({ 2: { B: 'x' } });
  const buffer = await zipBuffer({ 'xl/worksheets/sheet1.xml': xml, 'xl/worksheets/sheet2.xml': xml });

  await assert.rejects(readWorkbook(buffer), /2 sheets, not one/);
});

test('columns are numbered as a spreadsheet numbers them', () => {
  assert.deepEqual(['A', 'H', 'Z', 'AA', 'AB'].map(columnIndex), [1, 8, 26, 27, 28]);
});

import { mkdtemp, rm } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { createWriteStream } from 'node:fs';
import { finished } from 'node:stream/promises';
import yazl from 'yazl';

export function zipBuffer(entries, options = {}) {
  return new Promise((resolve, reject) => {
    const zip = new yazl.ZipFile();
    for (const [name, content] of Object.entries(entries)) {
      zip.addBuffer(Buffer.from(content), name, options);
    }
    zip.end();
    const chunks = [];
    zip.outputStream.on('data', (chunk) => chunks.push(chunk));
    zip.outputStream.on('end', () => resolve(Buffer.concat(chunks)));
    zip.outputStream.on('error', reject);
  });
}

export async function writeZip(target, entries) {
  const stream = createWriteStream(target);
  stream.end(await zipBuffer(entries));
  await finished(stream);
  return target;
}

export async function withTempDir(use) {
  const dir = await mkdtemp(path.join(os.tmpdir(), 'span-fetch-'));
  try {
    return await use(dir);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

const SPAN_KINDS = ['i1', 'i2', 'i3', 'i4', 'i5', 's'];
const INNER_SPAN_KINDS = { i1: 'i01', i2: 'i02', i3: 'i03', i4: 'i04', i5: 'i05', s: 's' };

const SPAN_FINISHED = new Date(2026, 10, 5, 15, 43, 20);

export const spanContent = (kind) => `<spanFile>${kind} of the day</spanFile>`.repeat(50);

export async function dayEntries(compactDate, indianDate) {
  const entries = {};
  for (const kind of SPAN_KINDS) {
    const inner = `nsccl.${compactDate}.${INNER_SPAN_KINDS[kind]}.spn`;
    entries[`nsccl.${compactDate}.${kind}.zip`] = await zipBuffer({ [inner]: spanContent(kind) }, { mtime: SPAN_FINISHED });
  }
  return {
    ...entries,
    [`F_AEL_OPT_CONTRACTS_${indianDate}.csv.gz`]: 'ael contracts',
    [`ael_${indianDate}.csv`]: 'ael',
    [`NSE_FO_contract_${indianDate}.csv.gz`]: 'contract',
    [`BhavCopy_NSE_FO_0_0_0_${compactDate}_F_0000.csv.zip`]: 'bhavcopy',
    [`Contract_Delta_${indianDate}.csv`]: 'delta,delta,delta\n'.repeat(100),
    [`FOSett_prce_${indianDate}.csv`]: 'settlement',
    [`FOVOLT_${indianDate}.csv`]: 'volatility',
    [`fo_secban_${indianDate}.csv`]: 'ban',
  };
}

export const without = (entries, ...prefixes) =>
  Object.fromEntries(Object.entries(entries).filter(([name]) => !prefixes.some((prefix) => name.startsWith(prefix))));

export const LATE_REPORTS = ['BhavCopy', 'NSE_FO_contract', 'Contract_Delta'];

export const UNWANTED_ENTRIES = {
  'FNO_BC04112026.DAT': 'not needed',
  'NSE_FO_spdcontract_04112026.csv.gz': 'not needed',
  'MF_VAR_04112026.csv': 'not needed',
  'fo.zip': 'not needed',
};

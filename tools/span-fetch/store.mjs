import { createHash } from 'node:crypto';
import { createReadStream, createWriteStream } from 'node:fs';
import { copyFile, mkdir, readFile, readdir, rename, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { pipeline } from 'node:stream/promises';
import zlib from 'node:zlib';
import { FORM, requiredReports } from './reports.mjs';
import { entryStream, entryTime, forEachEntry, openZipBuffer, openZipFile, readEntry } from './zip.mjs';

const ZSTD_LEVEL = 19;
const MANIFEST_NAME = 'manifest.json';
const PARTIAL_SUFFIX = '.partial';
const PARTIAL_FOLDER = /^\d{4}-\d{2}-\d{2}\.partial$/;

const zstdStream = () =>
  zlib.createZstdCompress({
    params: {
      [zlib.constants.ZSTD_c_compressionLevel]: ZSTD_LEVEL,
      [zlib.constants.ZSTD_c_checksumFlag]: 1,
    },
  });

async function writeSpan(zipfile, entry, target) {
  const spanZip = await openZipBuffer(await readEntry(zipfile, entry));
  const zippedTimes = [];
  await forEachEntry(spanZip, async (inner) => {
    if (!inner.fileName.endsWith('.spn')) return;
    zippedTimes.push(entryTime(inner));
    await pipeline(await entryStream(spanZip, inner), zstdStream(), createWriteStream(target));
  });
  if (zippedTimes.length !== 1) throw new Error(`${entry.fileName} holds ${zippedTimes.length} .spn files, not one`);
  return { zippedAt: zippedTimes[0] };
}

async function writeReport(zipfile, entry, report, target) {
  if (report.form === FORM.spanZip) return writeSpan(zipfile, entry, target);
  const source = await entryStream(zipfile, entry);
  const stages = report.form === FORM.zstd ? [source, zstdStream()] : [source];
  await pipeline(...stages, createWriteStream(target));
  return {};
}

export async function digestFile(filePath) {
  const hash = createHash('sha256');
  let bytes = 0;
  for await (const chunk of createReadStream(filePath)) {
    hash.update(chunk);
    bytes += chunk.length;
  }
  return { bytes, sha256: hash.digest('hex') };
}

async function describeFile(folder, file, report, sourceZip, fetchedAt) {
  return { file, report, ...(await digestFile(path.join(folder, file))), sourceZip, fetchedAt };
}

async function extractReports({ zipPath, sourceZip, reports, folder, fetchedAt }) {
  const zipfile = await openZipFile(zipPath);
  const entryCount = zipfile.entryCount;
  const added = [];
  await forEachEntry(zipfile, async (entry) => {
    const report = reports.find((candidate) => candidate.matches(entry.fileName));
    if (!report) return;
    const file = report.storedName(entry.fileName);
    const details = await writeReport(zipfile, entry, report, path.join(folder, file));
    added.push({ ...(await describeFile(folder, file, report.label, sourceZip, fetchedAt)), ...details });
  });
  return { added, entryCount };
}

async function readManifest(folder) {
  try {
    return JSON.parse(await readFile(path.join(folder, MANIFEST_NAME), 'utf8'));
  } catch (error) {
    if (error.code === 'ENOENT') return null;
    throw error;
  }
}

const partialFolder = (out, date) => path.join(out, `${date}${PARTIAL_SUFFIX}`);

const heldFiles = async (partial) => (await readManifest(partial))?.files ?? [];

export async function pendingReports(out, date) {
  const held = await heldFiles(partialFolder(out, date));
  return requiredReports(date).filter((report) => !held.some((file) => file.report === report.label));
}

export async function partialDates(out) {
  const names = await readdir(out);
  return names
    .filter((name) => PARTIAL_FOLDER.test(name))
    .map((name) => name.slice(0, -PARTIAL_SUFFIX.length))
    .sort();
}

async function publish({ staging, finished, partial, isComplete }) {
  if (isComplete) {
    await rename(staging, finished);
    await rm(partial, { recursive: true, force: true });
    return finished;
  }
  await rm(partial, { recursive: true, force: true });
  await rename(staging, partial);
  return partial;
}

const statusOf = (files, missing) => {
  if (files.length === 0) return 'empty';
  return missing.length === 0 ? 'complete' : 'partial';
};

export const isDayComplete = async (out, date) => (await readManifest(path.join(out, date))) !== null;

export async function storeDay({ zipPath, sourceZip, date, out, fetchedAt, log = () => {} }) {
  const staging = path.join(out, `.staging-${date}`);
  const partial = partialFolder(out, date);
  await rm(staging, { recursive: true, force: true });
  await mkdir(staging, { recursive: true });
  try {
    const held = await heldFiles(partial);
    const reports = await pendingReports(out, date);
    const { added, entryCount } = await extractReports({ zipPath, sourceZip, reports, folder: staging, fetchedAt });
    log(`${date}: extracted ${added.length} of ${entryCount} reports from ${sourceZip}`);
    const files = [...added, ...held].sort((left, right) => left.file.localeCompare(right.file));
    const missing = requiredReports(date)
      .map((report) => report.label)
      .filter((label) => !files.some((file) => file.report === label));
    const status = statusOf(files, missing);
    if (added.length === 0) return { status, date, missing, files, added };
    await Promise.all(held.map(({ file }) => copyFile(path.join(partial, file), path.join(staging, file))));
    await writeFile(path.join(staging, MANIFEST_NAME), `${JSON.stringify({ date, missing, files }, null, 2)}\n`);
    const folder = await publish({ staging, finished: path.join(out, date), partial, isComplete: status === 'complete' });
    const bytes = files.reduce((total, file) => total + file.bytes, 0);
    log(`${date}: kept ${files.length} files, ${bytes} bytes, in ${folder}`);
    return { status, date, missing, files, added, folder, bytes };
  } finally {
    await rm(staging, { recursive: true, force: true });
  }
}

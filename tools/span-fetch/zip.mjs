import { promisify } from 'node:util';
import yauzl from 'yauzl';

const openFile = promisify(yauzl.open);
const openBuffer = promisify(yauzl.fromBuffer);
const ZIP_OPTIONS = { lazyEntries: true };

export const openZipFile = (zipPath) => openFile(zipPath, ZIP_OPTIONS);
export const openZipBuffer = (buffer) => openBuffer(buffer, ZIP_OPTIONS);

export const entryStream = (zipfile, entry) => promisify(zipfile.openReadStream.bind(zipfile))(entry);

export function forEachEntry(zipfile, visit) {
  return new Promise((resolve, reject) => {
    const stop = (error) => {
      zipfile.close();
      reject(error);
    };
    zipfile.once('error', reject);
    zipfile.once('end', resolve);
    zipfile.on('entry', (entry) => {
      visit(entry).then(() => zipfile.readEntry(), stop);
    });
    zipfile.readEntry();
  });
}

const twoDigits = (value) => String(value).padStart(2, '0');

export function entryTime({ lastModFileDate, lastModFileTime }) {
  const year = (lastModFileDate >> 9) + 1980;
  const month = (lastModFileDate >> 5) & 0xf;
  const day = lastModFileDate & 0x1f;
  const hour = lastModFileTime >> 11;
  const minute = (lastModFileTime >> 5) & 0x3f;
  return `${year}-${twoDigits(month)}-${twoDigits(day)}T${twoDigits(hour)}:${twoDigits(minute)}`;
}

export async function readEntry(zipfile, entry) {
  const chunks = [];
  for await (const chunk of await entryStream(zipfile, entry)) chunks.push(chunk);
  return Buffer.concat(chunks);
}

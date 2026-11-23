import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { digestFile } from './store.mjs';

export async function verifyDay(folder) {
  const { files } = JSON.parse(await readFile(path.join(folder, 'manifest.json'), 'utf8'));
  for (const { file, bytes, sha256 } of files) {
    const found = await digestFile(path.join(folder, file)).catch(() => null);
    if (found === null || found.bytes !== bytes || found.sha256 !== sha256) {
      throw new Error(`${file} does not match its manifest`);
    }
  }
  return files.length;
}

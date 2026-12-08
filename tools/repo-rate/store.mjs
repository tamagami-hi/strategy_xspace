import { createHash } from 'node:crypto';
import { access, appendFile, mkdir, readFile, rename, writeFile } from 'node:fs/promises';
import path from 'node:path';

export const OBSERVATIONS = 'observations.jsonl';
export const CHANGES = 'changes.json';
export const FILES = 'files';
export const FAILURE = '.last-failure';

export const sha256 = (buffer) => createHash('sha256').update(buffer).digest('hex');

export const keptPath = (out, digest) => path.join(out, FILES, `${digest}.xlsx`);

const exists = (target) => access(target).then(() => true, () => false);

export async function keepFile(out, buffer, digest) {
  const target = keptPath(out, digest);
  await mkdir(path.dirname(target), { recursive: true });
  if (!(await exists(target))) await writeFile(target, buffer);
  return target;
}

export async function appendObservation(out, observation) {
  const { observed_on, week_ended, policy_repo_pct, source_url, fetched_at, sha256: digest } = observation;
  const line = JSON.stringify({ observed_on, week_ended, policy_repo_pct, source_url, fetched_at, sha256: digest });
  await appendFile(path.join(out, OBSERVATIONS), `${line}\n`);
}

export async function readObservations(out) {
  const file = path.join(out, OBSERVATIONS);
  if (!(await exists(file))) return [];
  return (await readFile(file, 'utf8'))
    .split('\n')
    .filter((line) => line.trim() !== '')
    .map((line, index) => {
      try {
        return JSON.parse(line);
      } catch {
        throw new Error(`${file} line ${index + 1} is not JSON`);
      }
    });
}

export const keptDigests = (observations) => [...new Set(observations.map((observation) => observation.sha256))];

export async function writeChanges(out, changes) {
  const target = path.join(out, CHANGES);
  await writeFile(`${target}.tmp`, `${JSON.stringify(changes, null, 2)}\n`);
  await rename(`${target}.tmp`, target);
}

export async function keepUnreadable(out, buffer, name) {
  const target = path.join(out, FAILURE, path.basename(name));
  await mkdir(path.dirname(target), { recursive: true });
  await writeFile(target, buffer);
  return target;
}

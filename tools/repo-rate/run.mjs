import { readFile, rm } from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { describeChange, describeConflict, findChanges, mergeWeeks } from './changes.mjs';
import { hasFutureDecision, loadDecisions } from './mpc.mjs';
import {
  FAILURE,
  appendObservation,
  keepFile,
  keepUnreadable,
  keptDigests,
  keptPath,
  readObservations,
  sha256,
  writeChanges,
} from './store.mjs';
import { readTable5 } from './table5.mjs';
import { Unreadable, readWorkbook } from './xlsx.mjs';

export const EXIT = { done: 0, failed: 1, needsOperator: 2 };

const DOWNLOAD_DIR = '.download';

export const dateInIndia = (now) =>
  new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Kolkata', year: 'numeric', month: '2-digit', day: '2-digit' }).format(now);

const readWeeks = async (buffer) => readTable5(await readWorkbook(buffer)).weeks;

async function obtain({ out, file, download }) {
  if (file) return { buffer: await readFile(file), name: path.basename(file), sourceUrl: pathToFileURL(path.resolve(file)).href };
  const dir = path.join(out, DOWNLOAD_DIR);
  try {
    const fetched = await download({ dir, failureDir: path.join(out, FAILURE) });
    return { buffer: await readFile(fetched.file), name: path.basename(fetched.file), sourceUrl: fetched.sourceUrl };
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

async function history(out, decisions) {
  const files = [];
  for (const digest of keptDigests(await readObservations(out))) {
    files.push({ sha256: digest, weeks: await readWeeks(await readFile(keptPath(out, digest))) });
  }
  const { series, conflicts } = mergeWeeks(files);
  return { conflicts, changes: conflicts.length > 0 ? null : findChanges(series, decisions) };
}

export async function runOnce({ out, file, download, now = new Date(), decisionsFile, log = () => {}, warn = () => {} }) {
  const decisions = await loadDecisions(decisionsFile);
  const source = await obtain({ out, file, download });
  const digest = sha256(source.buffer);
  let weeks;
  try {
    weeks = await readWeeks(source.buffer);
  } catch (error) {
    if (!(error instanceof Unreadable)) throw error;
    const kept = await keepUnreadable(out, source.buffer, source.name);
    throw new Error(`${source.name} cannot be read, and is kept in ${kept}: ${error.message}`);
  }
  const latest = weeks.at(-1);
  const today = dateInIndia(now);
  await keepFile(out, source.buffer, digest);
  await appendObservation(out, {
    observed_on: today,
    week_ended: latest.week_ended,
    policy_repo_pct: latest.policy_repo_pct,
    source_url: source.sourceUrl,
    fetched_at: now.toISOString(),
    sha256: digest,
  });
  log(`${source.name}: ${weeks.length} weeks, ${weeks[0].week_ended} to ${latest.week_ended}, sha256 ${digest}`);
  log(`policy repo rate ${latest.policy_repo_pct.toFixed(2)}% in the week ended ${latest.week_ended}`);
  if (!hasFutureDecision(decisions, today)) {
    warn(`warning: mpc-dates.json holds no MPC decision date after ${today}; add RBI's next dates with their press release`);
  }
  const { conflicts, changes } = await history(out, decisions);
  if (changes === null) {
    conflicts.forEach((conflict) => warn(describeConflict(conflict)));
    return EXIT.needsOperator;
  }
  await writeChanges(out, changes);
  if (changes.length === 0) log('no change in the weeks held');
  for (const seen of changes) (seen.effective_from ? log : warn)(describeChange(seen));
  return changes.some((seen) => !seen.effective_from) ? EXIT.needsOperator : EXIT.done;
}

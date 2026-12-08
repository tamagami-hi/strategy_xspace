import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';

export const MPC_DATES_FILE = fileURLToPath(new URL('./mpc-dates.json', import.meta.url));

const isCalendarDate = (text) =>
  typeof text === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(text) && new Date(`${text}T00:00:00Z`).toISOString().startsWith(text);

export function checkDecisions(document, file = MPC_DATES_FILE) {
  const decisions = document?.decisions;
  if (!Array.isArray(decisions) || decisions.length === 0) throw new Error(`${file} lists no MPC decisions`);
  const seen = new Set();
  for (const decision of decisions) {
    if (!isCalendarDate(decision?.date)) throw new Error(`${file}: ${JSON.stringify(decision?.date)} is not a YYYY-MM-DD date`);
    if (typeof decision.source !== 'string' || decision.source.trim() === '') {
      throw new Error(`${file}: the decision of ${decision.date} cites no source`);
    }
    if (seen.has(decision.date)) throw new Error(`${file}: ${decision.date} is listed twice`);
    seen.add(decision.date);
  }
  return decisions.map(({ date, source }) => ({ date, source })).sort((a, b) => a.date.localeCompare(b.date));
}

export async function loadDecisions(file = MPC_DATES_FILE) {
  let document;
  try {
    document = JSON.parse(await readFile(file, 'utf8'));
  } catch (error) {
    throw new Error(`cannot read ${file}: ${error.message}`);
  }
  return checkDecisions(document, file);
}

export const decisionsBetween = (decisions, after, through) =>
  decisions.filter((decision) => decision.date > after && decision.date <= through);

export const hasFutureDecision = (decisions, today) => decisions.some((decision) => decision.date > today);

import { parseArgs } from 'node:util';
import { isCalendarDate, todayInIst } from './reports.mjs';

const OPTIONS = {
  date: { type: 'string' },
  out: { type: 'string' },
  zip: { type: 'string' },
  headed: { type: 'boolean', default: false },
  'slow-mo': { type: 'string', default: '0' },
};

export function parseOptions(argv, now = new Date()) {
  const { values } = parseArgs({ args: argv, options: OPTIONS });
  if (!values.out) throw new Error('--out <folder> is required');
  const date = values.date ?? todayInIst(now);
  if (!isCalendarDate(date)) throw new Error(`--date must be a real YYYY-MM-DD date, not ${date}`);
  if (!/^\d+$/.test(values['slow-mo'])) throw new Error(`--slow-mo must be milliseconds, not ${values['slow-mo']}`);
  return { date, out: values.out, zip: values.zip, headed: values.headed, slowMo: Number(values['slow-mo']) };
}

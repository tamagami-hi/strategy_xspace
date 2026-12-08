import { parseArgs } from 'node:util';

export const DEFAULT_OUT = '/srv/data/STRATEGY_SPACE/rates/repo/';

const OPTIONS = {
  out: { type: 'string', default: DEFAULT_OUT },
  file: { type: 'string' },
  headed: { type: 'boolean', default: false },
};

export function parseOptions(argv) {
  const { values } = parseArgs({ args: argv, options: OPTIONS });
  if (values.file !== undefined && values.headed) throw new Error('--headed opens a browser, and --file makes no visit');
  return { out: values.out, file: values.file, headed: values.headed };
}

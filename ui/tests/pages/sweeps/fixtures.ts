import { metrics } from '../../results/fixtures'
import type { Metric } from '../../../src/api/types'

export const PARAMETERS = {
  sl_pct: { value: 25, sweep: { from: 15, to: 40, step: 5 } },
  entry_time: { value: '09:20:00', sweep: { values: ['09:20:00', '09:30:00', '09:45:00'] } },
  lots: { value: 1, sweep: null },
}

export function trial(index: number, net: number | null, patch: Record<string, unknown> = {}) {
  const base = metrics(net ?? 0, 10 + index)
  return {
    trial_index: index,
    parameters: { sl_pct: 15 + index * 5, entry_time: '09:20:00' },
    metrics: { ...base, net_pnl: { value: net, n: 7, unit: 'paise' } satisfies Metric },
    run_id: `t${index}`,
    is_oos: null,
    window: null,
    ...patch,
  }
}

export const SWEEP = {
  id: 'w1',
  kind: 'grid',
  search: 'grid',
  status: 'done',
  objective: 'net_pnl',
  strategy: { id: 's1', name: 'straddle', version: 2 },
  parameters: { sl_pct: [15, 20, 25], entry_time: ['09:20:00', '09:30:00'], lots: [1] },
  trials_total: 6,
  trials_done: 6,
  lifetime_trials: 42,
  best_trial: trial(2, 90000),
  analysis_id: null,
}

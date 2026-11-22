import { json } from '../admin/serve'
import { page } from '../runs/fixtures'
import { SWEEP, trial } from './fixtures'

export const PATH = '/sweeps/w1'
export const API = 'GET /api/v1/sweeps/w1'
export const TRIALS = `${API}/trials?limit=500`
export const SURFACE = `${API}/surface?x=sl_pct&y=entry_time&metric=net_pnl`
export const SURFACE_REPLY = {
  x: { name: 'sl_pct', values: [15, 20, 25] },
  y: { name: 'entry_time', values: ['09:20:00', '09:30:00'] },
  metric: 'net_pnl',
  unit: 'paise',
  z: [
    [10000, null, 30050],
    [-500, 20000, null],
  ],
  fixed: { lots: 1 },
}

export function routes(patch: Record<string, unknown> = {}) {
  return {
    [API]: json({ ...SWEEP, ...patch }),
    [TRIALS]: json(page([trial(0, 5000), trial(1, null), trial(2, 90000)])),
    [SURFACE]: json(SURFACE_REPLY),
  }
}

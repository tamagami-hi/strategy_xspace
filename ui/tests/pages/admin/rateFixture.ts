import type { RateCheck, RateImportState, RateRowInForce } from '../../../src/api/types/admin'

export const PPB = 10_000_000
export const READ_TS = Date.UTC(2026, 11, 26, 15, 30)
export const DECEMBER: RateRowInForce = { id: 7, effective_from: '2026-12-04', rate_ppb: 6 * PPB }

export const check = (overrides: Partial<RateCheck> = {}): RateCheck => ({
  answer: 'same',
  in_force: DECEMBER,
  week: { week_ended: '2026-12-18', rbi_ppb: 6 * PPB, row: DECEMBER, read_ts: READ_TS },
  ...overrides,
})

export const importState = (overrides: Partial<RateImportState> = {}): RateImportState => ({
  configured: true,
  last: {
    job_id: 'j1',
    status: 'done',
    finished_ts: READ_TS,
    error: null,
    summary: {
      sha256: { changes: 'a'.repeat(64), observations: 'b'.repeat(64) },
      newest_week: { week_ended: '2026-12-18', rate_ppb: 6 * PPB },
      entered: [],
    },
  },
  folder_changed: false,
  open: 0,
  waiting: false,
  agree: [],
  disagreements: [],
  undated: [],
  check: check(),
  ...overrides,
})

import type { Given } from '../../../src/api/types/sharing'
import { CLOSE_1540 } from '../runs/fixtures'

export const ANN = { id: 'u1', username: 'ann' }
export const BOB = { id: 'u2', username: 'bob' }
export const CAM = { id: 'u3', username: 'cam' }
export const DEE = { id: 'u4', username: 'dee' }
export const GRACE = { id: 'u5', username: 'grace' }

export const STRADDLE = {
  id: 's1',
  name: 'straddle',
  latest_version: 2,
  updated_ts: 0,
  runs: 0,
  underlyings: ['NIFTY'],
  archived: false,
  copied_from: null,
}

export function given(kind: Given['kind'], id: string, name: string, patch: Partial<Given> = {}): Given {
  return {
    kind,
    subject: { id, name },
    source: null,
    owner: ANN,
    receiver: BOB,
    created_ts: CLOSE_1540,
    ...patch,
  }
}

export const GIVEN: Given[] = [
  given('run', 'r1', 'October'),
  given('copy', 's8', 'straddle', { receiver: DEE, source: { id: 's1', name: 'straddle', version: 2 } }),
]

export const ACCOUNTS = [ANN, BOB, GRACE].map((user) => ({
  ...user,
  role: 'user',
  active: true,
  must_change_password: false,
  storage_quota_bytes: null,
  created_ts: 0,
  last_login_ts: null,
}))

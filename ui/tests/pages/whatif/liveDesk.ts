import { screen } from '@testing-library/react'
import type { NewReplay } from '../../../src/api/types/replay'
import type { LiveStatus } from '../../../src/api/types/live'
import type { WhatIfSetting } from '../../../src/api/types/whatif'
import type { Later, Route } from '../admin/serve'
import { begun, settle, visit } from './desk'

const STATUS = 'GET /api/v1/live/status'
const OPENS = 'POST /api/v1/replays'
export const LIVE_LINK = '/what-if?data=live&underlying=NIFTY'

export function liveOpened(whatIf: WhatIfSetting | null = null, isSnapshot = false, id = 'r1'): Route {
  return (body) => {
    const { source, date } = body as NewReplay
    const first_ts = Date.parse(`${date}T09:15:00+05:30`)
    return Response.json({
      replay_id: id,
      grid: { first_ts, last_ts: first_ts + 375 * 60_000, seconds: 22_500, gaps: [], step_seconds: 60 },
      chain: { expiry: '2021-02-04', strikes: [1_415_000, 1_420_000, 1_425_000] },
      ...(source === 'live' ? { source, live: { snapshot: isSnapshot, what_if: whatIf } } : {}),
    })
  }
}

export function visitLive(first: LiveStatus, { path = LIVE_LINK, opens = liveOpened(), ...routes }: { path?: string; opens?: Route } & Record<string, Route | Later | string> = {}) {
  const told = { status: first }
  const visited = visit(path, { [STATUS]: () => Response.json(told.status), [OPENS]: opens, ...(routes as Record<string, Route>) })
  const tell = async (status: LiveStatus) => {
    told.status = status
    await visited.client.invalidateQueries({ queryKey: ['live', 'status'] })
    await settle()
  }
  return { ...visited, tell }
}

export async function startLive(...asked: Parameters<typeof visitLive>) {
  const visited = visitLive(...asked)
  return { ...(await begun(visited)), tell: visited.tell }
}

export function dataLine() {
  return screen.getByRole('group', { name: 'The data' })
}

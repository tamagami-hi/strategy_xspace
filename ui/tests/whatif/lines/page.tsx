import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen, within } from '@testing-library/react'
import { useState } from 'react'
import { vi } from 'vitest'
import type { WhatIfSetting } from '../../../src/api/types/whatif'
import type { ReplaySeriesReply } from '../../../src/replay/charts/daySeries'
import type { ReplaySession } from '../../../src/replay/useReplaySession'
import { LinesPart } from '../../../src/whatif/lines/LinesPart'
import type { WhatIfPartProps } from '../../../src/whatif/part'
import { FIRST_SWITCHES } from '../../../src/whatif/switches'
import { json, serve } from '../../pages/admin/serve'
import { OFFER, PICTURE, SETTING } from '../answers'

export const THREE = 1678872600000
export const MINUTE = 60_000
export const SPOT = 'GET /api/v1/replays/r1/series?of=spot'
export const STRADDLE = 'GET /api/v1/replays/r1/series?of=straddle&strike_paise=2000000'
export const NO_LINE: WhatIfSetting = { ...SETTING, line: null, line_reached_by_paths: null }

export const SESSION: ReplaySession = {
  id: 'r1',
  grid: { first_ts: THREE - 60 * MINUTE, last_ts: THREE + 30 * MINUTE, seconds: 91, gaps: [], step_seconds: 60 },
  chain: { expiry: '2023-03-16', strikes: [1_995_000, 2_000_000, 2_005_000] },
  date: '2023-03-15',
  underlying: 'NIFTY',
  attached: null,
  plan: null,
  source: 'candles',
}

export function reply(values: readonly number[]): ReplaySeriesReply {
  return { from_ts: THREE, after: values.map((_, at) => at * 60), value: [...values], step_seconds: 60, source: 'candles' }
}

export const REAL = Array.from({ length: 31 }, (_, minute) => 2_000_400 + (minute <= 20 ? -200 * minute : 30_000))
export const REAL_STRADDLE = Array.from({ length: 31 }, (_, minute) => 13_400 + (minute <= 20 ? 10 * minute : 5000))

export function linesTab(change: Partial<WhatIfPartProps> = {}, routes: Parameters<typeof serve>[0] = {}) {
  const sent = serve({ [SPOT]: json(reply(REAL)), [STRADDLE]: json(reply(REAL_STRADDLE)), ...routes })
  const onAsk = vi.fn()
  const onSwitches = vi.fn()
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const first: WhatIfPartProps = {
    session: SESSION,
    offer: OFFER,
    setting: SETTING,
    live: null,
    picture: PICTURE,
    position: THREE,
    shown: [],
    charts: [],
    switches: FIRST_SWITCHES,
    asking: false,
    refused: null,
    onAsk,
    onSwitches,
    onChart: vi.fn(),
    ...change,
  }
  let put: (next: Partial<WhatIfPartProps>) => void = () => undefined
  function Page() {
    const [props, setProps] = useState(first)
    put = (next) => setProps((held) => ({ ...held, ...next }))
    const turned = (switches: WhatIfPartProps['switches']) => {
      onSwitches(switches)
      setProps((held) => ({ ...held, switches }))
    }
    return <LinesPart {...props} onSwitches={turned} />
  }
  const view = render(
    <QueryClientProvider client={client}>
      <Page />
    </QueryClientProvider>,
  )
  return { onAsk, onSwitches, sent, view, put: (next: Partial<WhatIfPartProps>) => put(next) }
}

export function columns() {
  return screen.getAllByRole('columnheader').map((each) => each.textContent?.trim()).filter((each) => each !== '')
}

export function row(name: string, at = 0) {
  const found = within(screen.getByRole('table')).getAllByRole('row', { name: new RegExp(`^${name}`) })[at]
  return within(found).getAllByRole('cell').map((each) => each.textContent)
}

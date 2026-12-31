import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { expect, it } from 'vitest'
import type { ChartSource } from '../../src/replay/charts/source'
import { realSeriesKey, useRealSeries } from '../../src/whatif/useRealSeries'
import { json, serve } from '../pages/admin/serve'
import { SESSION, reply } from './lines/page'

const REPLAY = 'GET /api/v1/replays/r1'

function read(source: ChartSource, route: string) {
  serve({ [`${REPLAY}/${route}`]: json({ ...reply([13_400, 13_350]), strike: [2_000_000, 2_005_000] }) })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const wrapper = ({ children }: { children: ReactNode }) => <QueryClientProvider client={client}>{children}</QueryClientProvider>
  const { result } = renderHook(() => useRealSeries(SESSION, source), { wrapper })
  return { client, result }
}

it.each<[ChartSource, string]>([
  [{ kind: 'atm_straddle' }, 'what-if/real?of=atm_straddle'],
  [{ kind: 'atm_iv' }, 'what-if/real?of=atm_iv'],
  [{ kind: 'spot' }, 'series?of=spot'],
  [{ kind: 'straddle', strike: 2_000_000 }, 'series?of=straddle&strike_paise=2000000'],
])('reads the real day of %o where its strike is chosen as on the paths', async (source, route) => {
  const { result, client } = read(source, route)
  await waitFor(() => expect(result.current.data?.value).toEqual([134, 133.5]))
  expect(result.current.data?.strike).toEqual([2_000_000, 2_005_000])
  await client.invalidateQueries({ queryKey: ['replay', 'r1', 'series'], refetchType: 'none' })
  expect(client.getQueryState(realSeriesKey('r1', source))?.isInvalidated).toBe(true)
})

it("never shares the replay page's own at-the-money straddle", () => {
  const { client, result } = read({ kind: 'atm_straddle' }, 'what-if/real?of=atm_straddle')
  client.setQueryData(['replay', 'r1', 'series', 'atm_straddle'], { ts: [1], value: [1], strike: null })
  expect(result.current.data).toBeUndefined()
})

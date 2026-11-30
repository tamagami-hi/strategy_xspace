import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { describe, expect, it } from 'vitest'
import { Legend } from '../../../src/replay/charts/Legend'
import { type ChartSource, hasOwnPrice, readsServerSeries } from '../../../src/replay/charts/source'
import { useDaySeries } from '../../../src/replay/charts/useDaySeries'
import type { ReplaySession } from '../../../src/replay/useReplaySession'
import { json, serve } from '../../pages/admin/serve'
import { CHAIN, GRID, at } from '../fixtures'

const SESSION: ReplaySession = { id: 'r1', grid: GRID, chain: CHAIN, date: '2026-10-29', underlying: 'NIFTY', attached: 's1', plan: null }
const CONDITION: ChartSource = { kind: 'condition', key: 'entry:0:0', label: 'Entry, side 1: spike("atm_iv", 5m, 10, 5m).up >= param("k")' }
const SPOT_PATH = '/api/v1/replays/r1/series?of=spot'

function wrapper({ children }: { children: ReactNode }) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return <QueryClientProvider client={client}>{children}</QueryClientProvider>
}

describe("a condition's own chart", () => {
  it('asks the server for no series, where a price source asks for its own', async () => {
    const sent = serve({ [`GET ${SPOT_PATH}`]: json({ from_ts: GRID.first_ts, after: [0], value: [2_500_000] }) })
    const { result } = renderHook(() => ({ condition: useDaySeries(SESSION, CONDITION), spot: useDaySeries(SESSION, { kind: 'spot' }) }), { wrapper })
    await waitFor(() => expect(result.current.spot.isSuccess).toBe(true))
    expect(result.current.condition.fetchStatus).toBe('idle')
    expect(result.current.condition.error).toBeNull()
    expect(sent.map((each) => each.path)).toEqual([SPOT_PATH])
  })

  it('is the one source besides Strategy MTM the server holds no series of, and the one with no price of its own', () => {
    const sources: ChartSource[] = [
      { kind: 'spot' },
      { kind: 'vix' },
      { kind: 'atm_straddle' },
      { kind: 'atm_iv' },
      { kind: 'pe', strike: 2_500_000 },
      { kind: 'ce_iv', strike: 2_500_000 },
      { kind: 'strategy_mtm' },
      CONDITION,
    ]
    expect(sources.filter((source) => !readsServerSeries(source)).map((source) => source.kind)).toEqual(['strategy_mtm', 'condition'])
    expect(sources.filter((source) => !hasOwnPrice(source)).map((source) => source.kind)).toEqual(['condition'])
  })

  it('names itself and its lines in the legend, never "no price yet"', () => {
    const { container } = render(
      <Legend
        name={CONDITION.kind === 'condition' ? CONDITION.label : ''}
        reading={null}
        priced={false}
        width={1}
        position={at(10)}
        candles={false}
        lines={[{ key: 'l', title: 'line spike("atm_iv", 5m, 10, 5m).up', value: 2.98, live: false, colour: '#123456' }]}
      />,
    )
    expect(container.textContent).toContain('Entry, side 1')
    expect(container.textContent).toContain('2.98, not in force')
    expect(container.textContent).not.toContain('no price yet')
  })
})

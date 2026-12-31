import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, render, screen } from '@testing-library/react'
import { Profiler, useState } from 'react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { LiveChain } from '../../src/api/types/live'
import { chartTime } from '../../src/charts/chartTime'
import type { ChartSource } from '../../src/replay/charts/source'
import type { ReplaySession } from '../../src/replay/useReplaySession'
import { WhatIfChart } from '../../src/whatif/WhatIfChart'
import { FIRST_SWITCHES } from '../../src/whatif/switches'
import { realSeriesKey } from '../../src/whatif/useRealSeries'
import { json, serve } from '../pages/admin/serve'
import { chartOf } from '../replay/lightweightCharts'
import { EXPIRY, LISTED, chainOf, secondOf } from './charts/heardChain'
import { DAY, SESSION, SPOT, fresh } from './shownChart'
import { OPEN, answer, closeOf } from './madePicture'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

const CHAIN = 'GET /api/v1/live/chain?underlying=NIFTY'
const RUNNING: ReplaySession = {
  ...SESSION,
  source: undefined,
  grid: { ...SESSION.grid, first_ts: OPEN, last_ts: closeOf(DAY) },
  chain: { expiry: EXPIRY, strikes: [...LISTED] },
  live: { snapshot: false, what_if: null },
}
const THIRTY = { ts: SPOT.ts.slice(0, 30), value: SPOT.value.slice(0, 30), strike: null, step: 60 }
const FIVE: Record<string, ChartSource> = {
  Spot: { kind: 'spot' },
  VIX: { kind: 'vix' },
  Straddle: { kind: 'straddle', strike: LISTED[0] },
  Call: { kind: 'ce', strike: LISTED[0] },
  Put: { kind: 'pe', strike: LISTED[1] },
}
const never = () => () => undefined

function visit(charts: Record<string, ChartSource>, { session = RUNNING, chain = (() => chainOf(Date.now(), 10_050)) as () => LiveChain, answers = (() => true) as () => boolean } = {}) {
  const sent = serve({ [CHAIN]: () => (answers() ? json(chain()) : json({}, 500))(undefined) })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const onRender = vi.fn()
  let show: (session: ReplaySession) => void = () => undefined
  Object.values(charts).forEach((source) => client.setQueryData(realSeriesKey('r1', source), THIRTY))
  const picture = answer()
  function Page() {
    const [shown, setShown] = useState(session)
    show = setShown
    return Object.entries(charts).map(([name, source]) => (
      <WhatIfChart
        key={name}
        chart={{ session: shown, source, name, look: { width: 60, style: 'candles' }, position: closeOf(30) }}
        picture={picture}
        switches={FIRST_SWITCHES}
        onPointer={() => undefined}
        watchPointer={never}
      />
    ))
  }
  const { unmount } = render(
    <QueryClientProvider client={client}>
      <Profiler id="charts" onRender={onRender}>
        <Page />
      </Profiler>
    </QueryClientProvider>,
  )
  return { sent, onRender, unmount, show: (next: ReplaySession) => act(() => show(next)), asked: () => sent.filter(({ path }) => path.includes('/live/')).length }
}

function after(ms: number) {
  return act(() => vi.advanceTimersByTimeAsync(ms))
}

function newest(name: string) {
  return chartOf(name).data().at(-1)
}

describe('the charts on a running day', () => {
  beforeEach(() => {
    fresh()
    vi.useFakeTimers({ now: secondOf(31, 5) })
  })

  afterEach(() => {
    vi.useRealTimers()
    document.documentElement.style.fontSize = ''
  })

  it('each follow their own price with one question a second for all of them, and React stands still', async () => {
    let index = 10_050
    const { asked, onRender } = visit(FIVE, { chain: () => chainOf(Date.now(), index) })
    await after(100)
    const time = chartTime(closeOf(30))
    expect(Object.keys(FIVE).map(newest)).toMatchObject([100.5, 12.5, 160, 90, 72].map((close) => ({ time, close })))
    const [before, rendered] = [asked(), onRender.mock.calls.length]
    index = 9_990
    await after(10_000)
    expect(asked() - before).toBe(10)
    expect(newest('Spot')).toEqual({ time, open: 100.5, high: 100.5, low: 99.9, close: 99.9 })
    expect(onRender.mock.calls.length).toBe(rendered)
    expect(screen.getAllByText('09:45:15')).toHaveLength(5)
  })

  it('stand at the last finished minute when the server has not answered for a minute', async () => {
    let isThere = true
    visit({ Spot: { kind: 'spot' } }, { answers: () => isThere })
    await after(100)
    expect(chartOf('Spot').data()).toHaveLength(31)
    isThere = false
    await after(50_000)
    expect(chartOf('Spot').data()).toHaveLength(31)
    await after(15_000)
    expect(chartOf('Spot').data()).toHaveLength(30)
    isThere = true
    await after(2_000)
    expect(chartOf('Spot').data()).toHaveLength(31)
  })

  it.each<[string, ChartSource, ReplaySession]>([
    ['of a past day', { kind: 'spot' }, SESSION],
    ['of a day that has ended', { kind: 'spot' }, { ...RUNNING, live: { snapshot: true, what_if: null } }],
    ['of volatility', { kind: 'atm_iv' }, RUNNING],
  ])('%s never ask for the price of now', async (_, source, session) => {
    const { asked } = visit({ Chart: source }, { session })
    await after(5_000)
    expect(asked()).toBe(0)
    expect(chartOf('Chart').data()).toHaveLength(30)
    expect(chartOf('Chart').series().update).not.toHaveBeenCalled()
  })

  it('stop asking when they are gone, and let go of the price of now when the day ends', async () => {
    const { asked, show, unmount } = visit({ Spot: { kind: 'spot' } })
    await after(1_100)
    show({ ...RUNNING, live: { snapshot: true, what_if: null } })
    expect(chartOf('Spot').data()).toHaveLength(30)
    const told = asked()
    await after(3_000)
    expect(asked()).toBe(told)
    show(RUNNING)
    await after(1_100)
    expect(asked()).toBeGreaterThan(told)
    unmount()
    const last = asked()
    await after(3_000)
    expect(asked()).toBe(last)
  })
})

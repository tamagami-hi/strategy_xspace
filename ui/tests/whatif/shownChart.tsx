import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, fireEvent, render, screen } from '@testing-library/react'
import { Profiler } from 'react'
import { vi } from 'vitest'
import { chartTime, tsAt } from '../../src/charts/chartTime'
import type { DaySeries } from '../../src/replay/charts/daySeries'
import type { ReplaySession } from '../../src/replay/useReplaySession'
import type { PictureAnswer } from '../../src/api/types/whatif'
import { FIRST_SWITCHES } from '../../src/whatif/switches'
import { type ChartShown, WhatIfChart, type WhatIfChartProps } from '../../src/whatif/WhatIfChart'
import { chartOf, resetCharts } from '../replay/lightweightCharts'
import { type Painted, recorder, stubCanvas } from './canvas'
import { MINUTE, OPEN, answer, closeOf } from './madePicture'

export const NAME = 'NIFTY spot'
export const DAY = 375
export const HEIGHT = 30_000
const PATH_WIDTH = 2
const MINUTES_DRAWN = 3
const MINUTES = Array.from({ length: DAY }, (_, at) => at + 1)
export const SPOT: DaySeries = {
  ts: MINUTES.map(closeOf),
  value: MINUTES.map((minute) => 100 + minute / 100),
  strike: null,
  step: 60,
}
export const SESSION: ReplaySession = {
  id: 'r1',
  grid: { first_ts: closeOf(1), last_ts: closeOf(DAY), seconds: DAY, gaps: [], step_seconds: 60 },
  chain: null,
  date: '2026-08-12',
  underlying: 'NIFTY',
  attached: null,
  plan: null,
  source: 'candles',
}
export const CHART: ChartShown = { session: SESSION, source: { kind: 'spot' }, name: NAME, look: { width: 60, style: 'candles' }, position: closeOf(3) }

type Listener = (minute: number | null) => void
type Extra = Partial<Pick<WhatIfChartProps, 'switches' | 'trusted' | 'laid' | 'levels' | 'seen' | 'said'>>

export function shown(chart: Partial<ChartShown> = {}, picture: PictureAnswer | null = answer(), series: DaySeries | null = SPOT, extra: Extra = {}) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const listeners = new Set<Listener>()
  const onPointer = vi.fn()
  const onRender = vi.fn()
  const watchPointer = (listener: Listener) => {
    listeners.add(listener)
    return () => listeners.delete(listener)
  }
  const page = (next: Partial<ChartShown>, drawn: PictureAnswer | null, more: Extra) => {
    const asked = { ...CHART, ...next }
    const { kind } = asked.source
    if (series !== null) {
      client.setQueryData(['replay', SESSION.id, 'series', 'strike' in asked.source ? `${kind} ${asked.source.strike}` : kind], series)
    }
    return (
      <QueryClientProvider client={client}>
        <Profiler id="chart" onRender={onRender}>
          <WhatIfChart chart={asked} picture={drawn} switches={FIRST_SWITCHES} {...more} onPointer={onPointer} watchPointer={watchPointer} />
        </Profiler>
      </QueryClientProvider>
    )
  }
  const view = render(page(chart, picture, extra))
  return {
    onPointer,
    onRender,
    listeners,
    unmount: view.unmount,
    again: (next: Partial<ChartShown>, drawn: PictureAnswer | null, more: Extra = extra) => view.rerender(page({ ...chart, ...next }, drawn, more)),
    point: (minute: number | null) => act(() => listeners.forEach((listener) => listener(minute))),
  }
}

export function canvas() {
  return screen.getByRole('img', { name: NAME })
}

export function enter() {
  fireEvent.pointerEnter(canvas())
}

export function pointAt(minute: number) {
  chartOf(NAME).point({ point: { x: 10, y: 20 }, time: chartTime(closeOf(minute - 1)) })
}

let stub: ReturnType<typeof stubCanvas> | null = null

export function fresh() {
  resetCharts()
  stub = stubCanvas()
  document.documentElement.style.fontSize = '16px'
}

export function clouds() {
  return stub?.made ?? []
}

export function painted(): Painted[] {
  const chart = chartOf(NAME)
  chart.scale.timeToCoordinate.mockImplementation((time) => (tsAt(time) - OPEN) / MINUTE)
  const { painted: all, target } = recorder((each) => stub?.imageOf(each), { width: 900, height: HEIGHT })
  const views = chart.added().flatMap((series) => series.primitives().flatMap((primitive) => primitive.paneViews?.() ?? []))
  views.forEach((view) => (view.renderer() as { draw: (target: object) => void }).draw(target))
  return all
}

export function pathEnds() {
  return painted().flatMap((each) => {
    const isPath = each.kind === 'stroke' && each.wide === PATH_WIDTH && each.path.length === MINUTES_DRAWN
    return isPath ? [Math.round((HEIGHT - (each.path.at(-1)?.[1] ?? 0)) * 100) / 100] : []
  })
}

export function wordsPainted() {
  return painted().flatMap((each) => (each.kind === 'text' ? [each.words] : []))
}

export function sizes() {
  const watching = new Set<(entries: { contentRect: { width: number; height: number } }[]) => void>()
  class Sizes {
    readonly told: (entries: { contentRect: { width: number; height: number } }[]) => void
    constructor(told: (entries: { contentRect: { width: number; height: number } }[]) => void) {
      this.told = told
    }
    observe() {
      watching.add(this.told)
    }
    disconnect() {
      watching.delete(this.told)
    }
  }
  vi.stubGlobal('ResizeObserver', Sizes)
  return { watching, to: (width: number, height: number) => act(() => watching.forEach((told) => told([{ contentRect: { width, height } }]))) }
}

export function marksApart() {
  const options = chartOf(NAME).applyOptions.mock.calls.map(([each]) => each as { rightPriceScale?: { tickMarkDensity?: number } })
  return options.findLast(({ rightPriceScale }) => rightPriceScale?.tickMarkDensity !== undefined)?.rightPriceScale?.tickMarkDensity
}

import { vi } from 'vitest'

export interface Datum {
  time: number
  value?: number
  open?: number
  high?: number
  low?: number
  close?: number
  color?: string
}
export interface Marker {
  time: number
  position: string
  shape: string
  color: string
  text?: string
  size?: number
}
export interface PriceLine {
  price: number
  title: string
  color: string
}
export interface Pointing {
  point?: { x: number; y: number }
  time?: number
  sourceEvent?: object
}

export const BAR_WIDTH = 10
export const PRICE_TOP = 30_000
export const PLOT_WIDTH = 1200

function inOrder(data: readonly Datum[]) {
  if (data.some((datum, at) => at > 0 && datum.time <= data[at - 1].time)) {
    throw new Error('data must be asc ordered by time')
  }
}

export const PRICE_PANE_HEIGHT = 200

export interface FakePrimitive {
  attached?: (param: { series: unknown; chart: unknown; requestUpdate: () => void }) => void
  paneViews?: () => readonly { renderer: () => unknown }[]
  priceAxisViews?: () => readonly { text: () => string; visible?: () => boolean }[]
  autoscaleInfo?: () => { priceRange: { minValue: number; maxValue: number } } | null
}

function fakeSeries(kind: string, options: Record<string, unknown> = {}, pane = 0, changed = () => {}, popped: (count: number) => void = () => {}) {
  let data: Datum[] = []
  let lines: PriceLine[] = []
  let primitives: FakePrimitive[] = []
  const requests = { count: 0 }
  const scale = { applyOptions: vi.fn() }
  return {
    kind,
    options,
    pane,
    data: () => data,
    lines: () => lines,
    setData: vi.fn((next: Datum[]) => {
      inOrder(next)
      data = [...next]
      changed()
    }),
    update: vi.fn((datum: Datum) => {
      const last = data.at(-1)
      if (last !== undefined && datum.time < last.time) {
        throw new Error('Cannot update oldest data')
      }
      data = last?.time === datum.time ? [...data.slice(0, -1), datum] : [...data, datum]
      changed()
    }),
    pop: vi.fn((count: number) => {
      const taken = data.slice(-count).reverse()
      data = data.slice(0, -count)
      popped(taken.length)
      return taken
    }),
    applyOptions: vi.fn(),
    primitives: () => primitives,
    requests,
    attachPrimitive: vi.fn(function attach(this: unknown, primitive: FakePrimitive) {
      primitives = [...primitives, primitive]
      primitive.attached?.({ series: this, chart: null, requestUpdate: () => (requests.count += 1) })
    }),
    createPriceLine: vi.fn((line: PriceLine) => {
      const made = { ...line, applyOptions: vi.fn((next: Partial<PriceLine>) => Object.assign(made, next)) }
      lines = [...lines, made]
      changed()
      return made
    }),
    priceScale: () => scale,
    removePriceLine: vi.fn((line: PriceLine) => {
      lines = lines.filter((each) => each !== line)
      changed()
    }),
    coordinateToPrice: vi.fn((y: number) => PRICE_TOP - y),
    priceToCoordinate: vi.fn((price: number) => PRICE_TOP - price),
  }
}

export type FakeSeries = ReturnType<typeof fakeSeries>

interface Held {
  series: FakeSeries | null
  extra: FakeSeries[]
  moved: ((at: Pointing) => void) | null
  removed: boolean
  needs: number
  axis: number
  minimum: number
  planned: boolean
  resized: (() => void)[]
  zoomed: (() => void)[]
  inView: { from: number; to: number } | null
  plotWidth: number
  shown: { from: number; to: number } | null
  autoScale: boolean[]
}

interface ChartOptions {
  rightPriceScale?: { minimumWidth?: number }
}

interface ScaleOptions {
  autoScale?: boolean
}

function fakeChart(box: HTMLElement, options: object) {
  const held: Held = {
    series: null,
    extra: [],
    moved: null,
    removed: false,
    needs: 0,
    axis: 0,
    minimum: 0,
    planned: false,
    resized: [],
    zoomed: [],
    inView: null,
    plotWidth: PLOT_WIDTH,
    shown: null,
    autoScale: [],
  }
  const times = () =>
    [...new Set([held.series, ...held.extra].flatMap((each) => each?.data().map((datum) => datum.time) ?? []))].sort((left, right) => left - right)
  const paneHeights = [vi.fn(), vi.fn()]
  const layOut = () => {
    held.planned = false
    const width = Math.max(held.needs, held.minimum)
    if (width !== held.axis) {
      held.axis = width
      held.resized.forEach((handler) => handler())
    }
  }
  const changed = () => {
    if (!held.planned) {
      held.planned = true
      requestAnimationFrame(layOut)
    }
  }
  const scale = {
    subscribeSizeChange: vi.fn((handler: () => void) => {
      held.resized = [...held.resized, handler]
    }),
    unsubscribeSizeChange: vi.fn((handler: () => void) => {
      held.resized = held.resized.filter((each) => each !== handler)
    }),
    scrollToRealTime: vi.fn(),
    fitContent: vi.fn(),
    timeToCoordinate: vi.fn((time: number): number | null => {
      const found = (held.series?.data() ?? []).findIndex((datum) => datum.time === time)
      return found === -1 ? null : found * BAR_WIDTH
    }),
    coordinateToLogical: vi.fn((x: number) => x / BAR_WIDTH),
    logicalToCoordinate: vi.fn((logical: number) => logical * BAR_WIDTH),
    subscribeVisibleLogicalRangeChange: vi.fn((handler: () => void) => {
      held.zoomed = [...held.zoomed, handler]
    }),
    unsubscribeVisibleLogicalRangeChange: vi.fn(),
    setVisibleLogicalRange: vi.fn((range: { from: number; to: number }) => {
      held.shown = range
    }),
    getVisibleLogicalRange: vi.fn(() => held.shown),
    getVisibleRange: vi.fn(() => {
      const every = times()
      return held.inView ?? (every.length === 0 ? null : { from: every[0], to: every[every.length - 1] })
    }),
    width: vi.fn(() => held.plotWidth),
    timeToIndex: vi.fn((time: number): number | null => {
      const found = times().indexOf(time)
      return found === -1 ? null : found
    }),
  }
  const series = () => {
    if (held.series === null) {
      throw new Error('the chart has no series')
    }
    return held.series
  }
  return {
    box,
    options,
    scale,
    markers: { setMarkers: vi.fn() },
    applyOptions: vi.fn((next: ChartOptions) => {
      held.minimum = next.rightPriceScale?.minimumWidth ?? held.minimum
      changed()
    }),
    priceScale: vi.fn((_id: string, pane = 0) => ({
      width: () => held.axis,
      options: () => ({ autoScale: held.autoScale[pane] ?? true }),
      applyOptions: (next: ScaleOptions) => {
        held.autoScale[pane] = next.autoScale ?? held.autoScale[pane] ?? true
      },
    })),
    autoScaled: (pane = 0) => held.autoScale[pane] ?? true,
    times,
    labelsNeed: (width: number) => {
      held.needs = width
    },
    laysOutAlone: changed,
    sizeChanged: () => held.resized.forEach((handler) => handler()),
    zoomTo: (range: { from: number; to: number } | null) => {
      held.inView = range
      held.zoomed.forEach((handler) => handler())
    },
    drawnAcross: (width: number) => {
      held.plotWidth = width
      held.resized.forEach((handler) => handler())
    },
    axisWidth: () => held.axis,
    minimumAxis: () => held.minimum,
    addSeries: vi.fn((kind: string, options: Record<string, unknown> = {}, pane = 0) => {
      const made = fakeSeries(kind, options, pane, changed, (count) => {
        held.shown = held.shown && { from: held.shown.from - count, to: held.shown.to - count }
      })
      if (held.series === null && kind !== 'histogram') {
        held.series = made
      } else {
        held.extra = [...held.extra, made]
      }
      return made
    }),
    removeSeries: vi.fn((series: FakeSeries) => {
      held.extra = held.extra.filter((each) => each !== series)
    }),
    panes: () =>
      paneHeights.slice(0, held.extra.some((each) => each.pane > 0) ? 2 : 1).map((setHeight, pane) => ({
        setHeight,
        getHeight: () => PRICE_PANE_HEIGHT,
        getSeries: () => [held.series, ...held.extra].filter((each) => each?.pane === pane),
      })),
    paneHeights,
    added: () => held.extra,
    line: (title: string) => held.extra.find((each) => each.options.title === title),
    timeScale: () => scale,
    subscribeCrosshairMove: vi.fn((moved: (at: Pointing) => void) => {
      held.moved = moved
    }),
    setCrosshairPosition: vi.fn(),
    clearCrosshairPosition: vi.fn(),
    resize: vi.fn(),
    remove: vi.fn(() => {
      held.removed = true
    }),
    series,
    data: () => series().data(),
    lines: () => series().lines(),
    marks(): Marker[] {
      return (this.markers.setMarkers.mock.lastCall?.[0] ?? []) as Marker[]
    },
    point: (pointing: Pointing) => held.moved?.(pointing),
    isShown: () => !held.removed,
  }
}

export type FakeChart = ReturnType<typeof fakeChart>

const made: FakeChart[] = []

export function fakeCharts() {
  return {
    CandlestickSeries: 'candles',
    LineSeries: 'line',
    HistogramSeries: 'histogram',
    CrosshairMode: { Normal: 0 },
    LineStyle: { Solid: 0, Dotted: 1, Dashed: 2 },
    LineType: { Simple: 0, WithSteps: 1 },
    createChart: (box: HTMLElement, options: object) => {
      const chart = fakeChart(box, options)
      made.push(chart)
      return chart
    },
    createSeriesMarkers: (series: FakeSeries) => made.find((chart) => chart.series() === series)?.markers,
  }
}

export function resetCharts() {
  made.splice(0)
}

export function shownCharts() {
  return made.filter((chart) => chart.isShown())
}

export function chartOf(label: string): FakeChart {
  const found = shownCharts().find((chart) => chart.box.getAttribute('aria-label') === label)
  if (found === undefined) {
    throw new Error(`no chart of ${label} is shown`)
  }
  return found
}

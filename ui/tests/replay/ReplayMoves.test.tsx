import { act, fireEvent, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Sent } from '../pages/admin/serve'
import { json } from '../pages/admin/serve'
import { GRID, SECOND, T0, fill, point, state, stubFrames } from './fixtures'
import { DAY, PATH, controls, replayRoutes, seriesPath, watch } from './page'

const chart = vi.hoisted(() => {
  const series = { setData: vi.fn(), update: vi.fn(), applyOptions: vi.fn() }
  const markers = { setMarkers: vi.fn() }
  const made = {
    addSeries: vi.fn(() => series),
    remove: vi.fn(),
    applyOptions: vi.fn(),
    timeScale: () => ({ fitContent: vi.fn(), applyOptions: vi.fn(), options: () => ({ barSpacing: 6 }), width: () => 0 }),
    subscribeCrosshairMove: vi.fn(),
  }
  return { series, made, markers }
})

vi.mock('lightweight-charts', () => ({
  createChart: () => chart.made,
  createSeriesMarkers: () => chart.markers,
  LineSeries: 'line',
  CandlestickSeries: 'candles',
}))

const TARGET = T0 + 7200 * SECOND
const TARGET_SERIES = seriesPath(TARGET)
const TARGET_REPLY = {
  rows: [
    { ts: T0, spot_price: 2_500_000 },
    { ts: TARGET, spot_price: 2_510_000 },
  ],
  gaps: [],
}
const CHOSEN = {
  security_id: 72,
  key: 'OPT:NFO:NIFTY:2026-11-03:2420000:CE',
  kind: 'OPT',
  underlying: 'NIFTY',
  expiry: '2026-11-03',
  strike_paise: 2_420_000,
  option_type: 'CE',
  first_date: '2026-10-01',
  last_date: '2026-11-03',
}
const BARS_PATH = `/api/v1/market/bars?security_id=1&date=${DAY}&timeframe=1m&source=derived`
const SEARCH_PATH = `/api/v1/market/instruments?q=NIFTY%2024200&date=${DAY}&limit=20`

function bar(minute: number, flags = {}) {
  return {
    ts: T0 + minute * 60 * SECOND,
    open_paise: 2_500_000,
    high_paise: 2_500_500,
    low_paise: 2_499_000,
    close_paise: 2_500_100,
    volume: 10,
    partial: false,
    gapped: false,
    ...flags,
  }
}

function steps(sent: Sent[]) {
  return sent
    .filter((each) => each.path.endsWith('/control') || each.path.includes('/market/series'))
    .map((each) => (each.path.includes('/market/series') ? each.path : (each.body as { action: string }).action))
}

function drawnValues() {
  return (chart.series.setData.mock.lastCall?.[0] as { value?: number }[]).map((each) => each.value)
}

function seekTo(ts: number) {
  const slider = screen.getByRole('slider', { name: 'Seek' })
  fireEvent.change(slider, { target: { value: String(ts) } })
  fireEvent.pointerUp(slider)
}

describe('moving through the day', () => {
  beforeEach(() => {
    vi.clearAllMocks()
  })

  it('a seek pauses, refetches the chart for the new position and resumes if it was playing', async () => {
    const frames = stubFrames()
    const routes = replayRoutes({ [`GET ${TARGET_SERIES}`]: json(TARGET_REPLY) })
    const { sent, stream } = await watch(PATH, routes)
    act(() => {
      stream.send('state', state(5))
      frames.run()
    })
    const before = sent.length
    seekTo(TARGET)
    await waitFor(() => expect(controls(sent).at(-1)).toEqual({ action: 'play' }))
    expect(steps(sent.slice(before))).toEqual(['pause', 'seek', TARGET_SERIES, 'play'])
    expect(controls(sent)).toContainEqual({ action: 'seek', ts: TARGET })
    await waitFor(() => expect(drawnValues()).toEqual([25_000, undefined, 25_100]))
  })

  it('a seek while paused neither pauses nor resumes', async () => {
    const frames = stubFrames()
    const routes = replayRoutes({ [`GET ${TARGET_SERIES}`]: json(TARGET_REPLY) })
    const { sent, stream } = await watch(PATH, routes)
    act(() => {
      stream.send('state', state(5, { playing: false }))
      frames.run()
    })
    const before = sent.length
    seekTo(TARGET)
    await waitFor(() => expect(sent.at(-1)?.path).toBe(TARGET_SERIES))
    expect(steps(sent.slice(before))).toEqual(['seek', TARGET_SERIES])
  })

  it('appends after a seek only what follows the new position', async () => {
    const frames = stubFrames()
    const routes = replayRoutes({ [`GET ${TARGET_SERIES}`]: json(TARGET_REPLY) })
    const { sent, stream } = await watch(PATH, routes)
    act(() => {
      stream.send('state', state(5, { playing: false }))
      frames.run()
    })
    const before = sent.length
    seekTo(TARGET)
    await waitFor(() => expect(sent.length).toBeGreaterThan(before + 1))
    await waitFor(() => expect(chart.series.setData).toHaveBeenLastCalledWith(expect.arrayContaining([expect.objectContaining({ value: 25_100 })])))
    chart.series.update.mockClear()
    act(() => {
      stream.send('state', state(7201, { chart_points: [point(7200), point(7201)] }))
      frames.run()
    })
    expect(chart.series.update).toHaveBeenCalledOnce()
  })

  it('drops the fills past a seek back from the chart and the list', async () => {
    const frames = stubFrames()
    const early = T0 + 5 * SECOND
    const routes = replayRoutes({ [`GET ${seriesPath(early)}`]: json({ rows: [], gaps: [] }) })
    const { stream } = await watch(PATH, routes)
    act(() => {
      stream.send('fill', fill(3))
      stream.send('fill', fill(50))
      stream.send('state', state(60, { playing: false }))
      frames.run()
    })
    expect(chart.markers.setMarkers.mock.lastCall?.[0]).toHaveLength(2)
    seekTo(early)
    await waitFor(() => expect(chart.markers.setMarkers.mock.lastCall?.[0]).toHaveLength(1))
  })

  it('resumes and says so when the refetch fails, leaving no line to contradict the position', async () => {
    const frames = stubFrames()
    const { sent, stream } = await watch()
    act(() => {
      stream.send('state', state(5))
      frames.run()
    })
    seekTo(TARGET)
    await waitFor(() => expect(controls(sent).at(-1)).toEqual({ action: 'play' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('not found')
    expect(chart.series.setData).toHaveBeenLastCalledWith([])
  })

  it('does not seek on every step of a drag, only where it is let go', async () => {
    const routes = replayRoutes({ [`GET ${TARGET_SERIES}`]: json(TARGET_REPLY) })
    const { sent } = await watch(PATH, routes)
    const slider = screen.getByRole('slider', { name: 'Seek' })
    fireEvent.change(slider, { target: { value: String(T0 + 100 * SECOND) } })
    fireEvent.change(slider, { target: { value: String(TARGET) } })
    expect(controls(sent)).toEqual([])
    fireEvent.pointerUp(slider)
    await waitFor(() => expect(controls(sent)).toEqual([{ action: 'seek', ts: TARGET }]))
  })

  it('takes the last of two quick seeks, pausing and resuming once', async () => {
    const frames = stubFrames()
    const next = TARGET + 60 * SECOND
    const routes = replayRoutes({
      [`GET ${TARGET_SERIES}`]: json(TARGET_REPLY),
      [`GET ${seriesPath(next)}`]: json(TARGET_REPLY),
    })
    const { sent, stream } = await watch(PATH, routes)
    act(() => {
      stream.send('state', state(5))
      frames.run()
    })
    seekTo(TARGET)
    seekTo(next)
    await waitFor(() => expect(controls(sent).at(-1)).toEqual({ action: 'play' }))
    const actions = controls(sent).map((each) => (each as { action: string }).action)
    expect(actions.filter((action) => action === 'pause')).toHaveLength(1)
    expect(actions.filter((action) => action === 'play')).toHaveLength(1)
    expect(controls(sent)).toContainEqual({ action: 'seek', ts: next })
  })
})

describe('the chart', () => {
  beforeEach(() => {
    vi.clearAllMocks()
  })

  it('marks fills on the spot', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    act(() => {
      stream.send('fill', fill(3))
      frames.run()
    })
    expect(chart.markers.setMarkers.mock.lastCall?.[0]).toEqual([
      { time: expect.any(Number), position: 'aboveBar', shape: 'arrowDown', color: expect.any(String) },
    ])
    expect(screen.getByText('▲ buy, ▼ sell; point at a mark for its fills')).toBeInTheDocument()
  })

  it('draws derived bars of a chosen timeframe, each only once it has closed, and flags what is partial', async () => {
    const frames = stubFrames()
    const routes = replayRoutes({
      [`GET ${BARS_PATH}`]: json({
        source: 'derived',
        bars: [bar(0), bar(1, { gapped: true }), bar(2)],
      }),
    })
    const { stream } = await watch(PATH, routes)
    await userEvent.selectOptions(screen.getByLabelText('Timeframe'), '1m')
    await waitFor(() => expect(chart.made.addSeries).toHaveBeenLastCalledWith('candles', expect.anything()))
    act(() => {
      stream.send('state', state(125, { playing: false, chart_points: [point(125)] }))
      frames.run()
    })
    await waitFor(() => expect(chart.series.setData.mock.lastCall?.[0]).toHaveLength(2))
    expect(chart.series.setData.mock.lastCall?.[0][0]).toMatchObject({ open: 25_000, high: 25_005, low: 24_990, close: 25_001 })
    expect(screen.getByText('derived bars, each shown once closed; 1 of 2 partial or gapped')).toBeInTheDocument()
    expect(chart.series.update).not.toHaveBeenCalled()
  })

  it('pauses, redraws and resumes when the chart changes during play', async () => {
    const frames = stubFrames()
    const routes = replayRoutes({ [`GET ${BARS_PATH}`]: json({ source: 'derived', bars: [bar(0)] }) })
    const { sent, stream } = await watch(PATH, routes)
    act(() => {
      stream.send('state', state(5))
      frames.run()
    })
    await userEvent.selectOptions(screen.getByLabelText('Timeframe'), '1m')
    await waitFor(() => expect(controls(sent)).toEqual([{ action: 'pause' }, { action: 'play' }]))
    expect(sent.some((each) => each.path === BARS_PATH)).toBe(true)
  })

  it("draws a chosen security's line, revealing only what has happened, and leaves the spot's points out", async () => {
    const frames = stubFrames()
    const routes = replayRoutes({
      [`GET ${SEARCH_PATH}`]: json({ items: [CHOSEN], next_cursor: null, total: 1 }),
      [`GET ${seriesPath(GRID.last_ts, 'ltp', 72)}`]: json({
        rows: [
          { ts: T0, ltp: 10_000 },
          { ts: T0 + SECOND, ltp: 10_100 },
          { ts: T0 + 2 * SECOND, ltp: 10_200 },
          { ts: T0 + 3 * SECOND, ltp: 10_300 },
        ],
        gaps: [],
      }),
    })
    const { stream } = await watch(PATH, routes)
    await userEvent.type(screen.getByLabelText('Find a security'), 'NIFTY 24200')
    await screen.findByRole('option', { name: 'NIFTY ₹24,200.00 CE 2026-11-03' })
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), '72')
    await waitFor(() => expect(chart.series.setData).toHaveBeenLastCalledWith([expect.objectContaining({ value: 100 })]))
    act(() => {
      stream.send('state', state(2, { chart_points: [point(1), point(2)] }))
      frames.run()
    })
    expect(chart.series.update.mock.calls.map(([datum]) => datum.value)).toEqual([101, 102])
  })

  it('marks on a chosen security only its own fills', async () => {
    const frames = stubFrames()
    const routes = replayRoutes({
      [`GET ${SEARCH_PATH}`]: json({ items: [CHOSEN], next_cursor: null, total: 1 }),
      [`GET ${seriesPath(GRID.last_ts, 'ltp', 72)}`]: json({ rows: [], gaps: [] }),
    })
    const { stream } = await watch(PATH, routes)
    act(() => {
      stream.send('fill', fill(3))
      stream.send('fill', fill(4, { security_id: 73 }))
      frames.run()
    })
    expect(chart.markers.setMarkers.mock.lastCall?.[0]).toHaveLength(2)
    await userEvent.type(screen.getByLabelText('Find a security'), 'NIFTY 24200')
    await screen.findByRole('option', { name: 'NIFTY ₹24,200.00 CE 2026-11-03' })
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), '72')
    await waitFor(() => expect(chart.markers.setMarkers.mock.lastCall?.[0]).toHaveLength(1))
  })

  it('still draws what the stream sends when the spot cannot be found', async () => {
    const frames = stubFrames()
    const routes = replayRoutes({
      [`GET /api/v1/market/instruments?q=NIFTY&kind=IDX&date=${DAY}&limit=20`]: json({ items: [], next_cursor: null, total: 0 }),
    })
    const { stream } = await watch(PATH, routes)
    expect(await screen.findByRole('alert')).toHaveTextContent('The archive lists no spot for NIFTY')
    act(() => {
      stream.send('state', state(1, { chart_points: [point(1)] }))
      frames.run()
    })
    expect(chart.series.update).toHaveBeenCalledOnce()
  })
})

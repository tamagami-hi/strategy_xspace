import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { GRID, SECOND, T0, fill, state, stubFrames } from './fixtures'
import { CATALOGUE, DAY, PATH, pressWatch, replayRoutes, streamOf, watch } from './page'

const chart = vi.hoisted(() => {
  const series = { setData: vi.fn(), update: vi.fn() }
  const made = { addSeries: vi.fn(() => series), remove: vi.fn() }
  return { series, made }
})

vi.mock('lightweight-charts', () => ({
  createChart: () => chart.made,
  createSeriesMarkers: () => ({ setMarkers: vi.fn() }),
  LineSeries: 'line',
  CandlestickSeries: 'candles',
}))

function clockChanges(clock: HTMLElement) {
  const observer = new MutationObserver(() => undefined)
  observer.observe(clock, { characterData: true, childList: true, subtree: true })
  return () => observer.takeRecords().length
}

describe('ReplayPage', () => {
  beforeEach(() => {
    vi.clearAllMocks()
  })

  it('offers the days of the chosen underlying and opens one on asking, not before', async () => {
    const { sent } = renderAt(PATH, replayRoutes())
    await screen.findByRole('option', { name: /2026-10-29/ })
    expect(changes(sent)).toEqual([])
    await pressWatch()
    const clock = await screen.findByRole('timer', { name: 'Replay clock' })
    expect(clock).toHaveTextContent('09:15:00')
    expect(changes(sent)[0]).toMatchObject({ method: 'POST', path: '/api/v1/replays', csrf: 'the-csrf' })
    expect(changes(sent)[0].body).toEqual({ date: DAY, underlying: 'NIFTY' })
    expect(streamOf().url).toBe('/api/v1/replays/r1/stream')
    expect(screen.getByText(`Watching ${DAY}, NIFTY, without a strategy`)).toBeInTheDocument()
  })

  it('lists a day whose axis is untrusted but will not open it', async () => {
    renderAt('/replay?underlying=NIFTY', replayRoutes())
    const option = await screen.findByRole('option', { name: /2026-08-20/ })
    expect(option).toBeDisabled()
    expect(option).toHaveTextContent('axis untrusted, left out')
    expect(screen.getByRole('button', { name: 'Watch the day' })).toBeDisabled()
  })

  describe('while the list of days is not served', () => {
    const NOT_SERVED = json({ error: { code: 'not_found', message: 'not found' } }, 404)
    const DAYS_ROUTE = 'GET /api/v1/market/days?source=index:NIFTY'

    it('takes a typed day, and says why it asks', async () => {
      const { sent } = renderAt('/replay?underlying=NIFTY', replayRoutes({ [DAYS_ROUTE]: NOT_SERVED }))
      await waitFor(() => expect(screen.getByLabelText('Day')).toHaveAttribute('type', 'date'))
      const day = screen.getByLabelText('Day')
      expect(screen.getByText('The list of days is not served yet: type the day.')).toBeInTheDocument()
      expect(screen.queryByRole('alert')).not.toBeInTheDocument()
      expect(screen.getByRole('button', { name: 'Watch the day' })).toBeDisabled()
      fireEvent.change(day, { target: { value: DAY } })
      await pressWatch()
      await screen.findByRole('timer', { name: 'Replay clock' })
      expect(changes(sent)[0].body).toEqual({ date: DAY, underlying: 'NIFTY' })
    })

    it('opens the day it was sent to', async () => {
      renderAt(PATH, replayRoutes({ [DAYS_ROUTE]: NOT_SERVED }))
      await waitFor(() => expect(screen.getByRole('button', { name: 'Watch the day' })).toBeEnabled())
      expect(screen.getByLabelText('Day')).toHaveValue(DAY)
    })

    it('will not open a day the catalogue calls untrusted', async () => {
      const untrusted = '2026-08-20'
      const entries = CATALOGUE.underlyings.map((each) => ({ ...each, untrusted_days: [untrusted] }))
      renderAt('/replay?underlying=NIFTY', replayRoutes({
        [DAYS_ROUTE]: NOT_SERVED,
        'GET /api/v1/market/underlyings': json({ ...CATALOGUE, underlyings: entries }),
      }))
      await waitFor(() => expect(screen.getByLabelText('Day')).toHaveAttribute('type', 'date'))
      fireEvent.change(screen.getByLabelText('Day'), { target: { value: untrusted } })
      expect(await screen.findByText(`${untrusted}: its strike axis is untrusted, so it is left out`)).toBeInTheDocument()
      expect(screen.getByRole('button', { name: 'Watch the day' })).toBeDisabled()
    })
  })

  it('shows the state of the session before anything plays', async () => {
    await watch()
    expect(await screen.findByText(/Spot ₹25,000.00/)).toBeInTheDocument()
    expect(screen.getByText(/VIX 14.25/)).toBeInTheDocument()
  })

  it('leaves an unknown spot blank, never a zero', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    act(() => {
      stream.send('state', state(4, { spot_paise: null, vix_x100: null }))
      frames.run()
    })
    expect(screen.queryByText(/Spot ₹/)).not.toBeInTheDocument()
    expect(screen.getByText('Spot unknown at this second')).toBeInTheDocument()
  })

  it("at 60x-sized bursts of state events updates the clock's DOM at most once a frame", async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    const clock = screen.getByRole('timer', { name: 'Replay clock' })
    const counted = clockChanges(clock)
    act(() => {
      Array.from({ length: 60 }, (_, each) => each + 1).forEach((seconds) => stream.send('state', state(seconds)))
    })
    expect(clock).toHaveTextContent('09:15:00')
    expect(counted()).toBe(0)
    act(() => frames.run())
    expect(clock).toHaveTextContent('09:16:00')
    expect(counted()).toBe(1)
    act(() => frames.run())
    expect(counted()).toBe(0)
  })

  it('appends every chart point through the chart handle, once a frame, with no redraw', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    await waitFor(() => expect(chart.series.setData).toHaveBeenCalled())
    chart.series.setData.mockClear()
    const points = (from: number) => [0, 1].map((each) => ({ ts: T0 + (from + each) * SECOND, price_paise: 2_500_100 }))
    act(() => {
      stream.send('state', state(2, { chart_points: points(1) }))
      stream.send('state', state(4, { chart_points: points(3) }))
    })
    expect(chart.series.update).not.toHaveBeenCalled()
    act(() => frames.run())
    expect(chart.series.update).toHaveBeenCalledTimes(4)
    expect(chart.series.setData).not.toHaveBeenCalled()
  })

  it('lists fills, the strategy\'s events and gaps, each with its second', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    act(() => {
      stream.send('event', { ts: T0 + 5 * SECOND, kind: 'armed', detail: 'entry armed' })
      stream.send('fill', fill(6))
      stream.send('gap', { from_ts: T0 + 7 * SECOND, to_ts: T0 + 9 * SECOND })
      frames.run()
    })
    const log = within(await screen.findByRole('table', { name: 'Events' }))
    expect(log.getByRole('cell', { name: 'armed: entry armed' })).toBeInTheDocument()
    expect(log.getByRole('cell', { name: 'sell 65 of 72 at ₹101.70, leg 1, entry' })).toBeInTheDocument()
    expect(log.getByRole('cell', { name: 'no data until 09:15:09' })).toBeInTheDocument()
    expect(log.getByRole('cell', { name: '09:15:07' })).toBeInTheDocument()
  })

  it('says the day has ended, with its metrics', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    act(() => {
      stream.send('end', { summary: { net_pnl: { value: 12_345, n: 1, unit: 'paise' } } })
      frames.run()
    })
    const summary = screen.getByRole('status', { name: 'End of the day' })
    expect(summary).toHaveTextContent('The day has ended')
    expect(summary).toHaveTextContent('Net P&L ₹123.45')
  })

  it('says when the stream drops, until a state comes back', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    act(() => {
      stream.fail()
      frames.run()
    })
    expect(screen.getByRole('alert')).toHaveTextContent('The stream dropped')
    act(() => {
      stream.send('state', state(3))
      frames.run()
    })
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('sends the controls it is asked for', async () => {
    const frames = stubFrames()
    const { sent, stream } = await watch()
    act(() => {
      stream.send('state', state(3, { playing: false, speed: 1 }))
      frames.run()
    })
    await userEvent.click(screen.getByRole('button', { name: 'Play' }))
    await userEvent.click(screen.getByRole('button', { name: 'Step one second' }))
    await userEvent.click(within(screen.getByRole('group', { name: 'Speed' })).getByRole('button', { name: '30x' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(4))
    expect(changes(sent).slice(1).map((each) => each.body)).toEqual([
      { action: 'play' },
      { action: 'step', seconds: 1 },
      { action: 'speed', speed: 30 },
    ])
  })

  it('says a control that fails', async () => {
    const frames = stubFrames()
    const { stream } = await watch(
      PATH,
      replayRoutes({
        'POST /api/v1/replays/r1/control': json({ error: { code: 'not_found', message: 'the replay has closed' } }, 404),
      }),
    )
    act(() => {
      stream.send('state', state(3, { playing: false }))
      frames.run()
    })
    await userEvent.click(screen.getByRole('button', { name: 'Play' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('the replay has closed')
  })

  it('closes the session on leaving the page, and stops the stream', async () => {
    const { sent, router, stream } = await watch()
    await act(() => router.navigate({ to: '/jobs' }))
    await waitFor(() => expect(changes(sent).at(-1)).toMatchObject({ method: 'DELETE', path: '/api/v1/replays/r1' }))
    expect(changes(sent).at(-1)?.csrf).toBe('the-csrf')
    expect(stream.closed).toBe(true)
  })

  it('closes an older session first when another is opened, and says so', async () => {
    let opened = 0
    const routes = replayRoutes({
      'POST /api/v1/replays': () => {
        opened += 1
        return Response.json({ replay_id: `r${opened}`, grid: GRID }, { status: 201 })
      },
      'GET /api/v1/replays/r2': json(state(0, { playing: false })),
    })
    const { sent, stream } = await watch(PATH, routes)
    await pressWatch()
    await screen.findByText(`The earlier replay of ${DAY}, NIFTY, was closed first.`)
    expect(changes(sent).map((each) => `${each.method} ${each.path}`)).toEqual([
      'POST /api/v1/replays',
      'DELETE /api/v1/replays/r1',
      'POST /api/v1/replays',
    ])
    expect(stream.closed).toBe(true)
    expect(streamOf('r2').closed).toBe(false)
  })

  it('opens the next session even when the older one had already gone', async () => {
    const routes = replayRoutes({
      'DELETE /api/v1/replays/r1': json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    const { sent } = await watch(PATH, routes)
    await pressWatch()
    await waitFor(() => expect(changes(sent).at(-1)).toMatchObject({ method: 'POST', path: '/api/v1/replays' }))
    expect(changes(sent)).toHaveLength(3)
  })

  it("says so when the server closed a session of this user's that this page did not hold", async () => {
    await watch(
      PATH,
      replayRoutes({ 'POST /api/v1/replays': json({ replay_id: 'r1', grid: GRID, closed_replay_id: 'r0' }, 201) }),
    )
    expect(screen.getByText('An older replay of yours was closed first.')).toBeInTheDocument()
  })
})

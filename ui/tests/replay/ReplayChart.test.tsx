import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../src/charts/chartTime'
import { TOKEN_VALUES, chartColour, chooseTheme, themeSheet } from '../charts/themeSheet'
import { json } from '../pages/admin/serve'
import { SPOT, drawn, lastClose, pane, watched } from './chartPage'
import { ATM, T0, at, fill, state } from './fixtures'
import { chartOf, resetCharts, shownCharts } from './lightweightCharts'
import { dayOf, seriesPath, seriesRead } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

describe('one chart', () => {
  let removeSheet = () => {}

  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  afterEach(() => {
    removeSheet()
    chooseTheme(null)
  })

  it('is the spot in one-minute candles, read once for the whole day', async () => {
    const { sent, send } = await watched()
    send(['state', state(130)])
    const chart = await drawn(SPOT)
    expect(shownCharts()).toHaveLength(1)
    expect(chart.series().kind).toBe('candles')
    expect(within(pane('1').getByRole('group', { name: 'Timeframe' })).getByRole('button', { pressed: true })).toHaveTextContent('1m')
    expect(within(pane('1').getByRole('group', { name: 'Drawn as' })).getByRole('button', { pressed: true })).toHaveAccessibleName('Candles')
    send(['state', state(200)], ['state', state(300)])
    expect(seriesRead(sent)).toEqual([seriesPath('spot')])
  })

  it("draws nothing past the replay's second", async () => {
    const { send } = await watched()
    send(['state', state(130)])
    const chart = await drawn(SPOT)
    expect(chart.data()).toEqual([
      { time: chartTime(at(0)), open: 25_000.01, high: 25_000.6, low: 25_000.01, close: 25_000.6 },
      { time: chartTime(at(60)), open: 25_000.61, high: 25_001.2, low: 25_000.61, close: 25_001.2 },
      { time: chartTime(at(120)), open: 25_001.21, high: 25_001.3, low: 25_001.21, close: 25_001.3 },
    ])
    expect(screen.getByRole('img', { name: SPOT })).toHaveAttribute('data-last', String(at(120)))
    expect(pane('1').getByText(SPOT, { selector: 'strong' }).parentElement).toHaveTextContent('C 25,001.30')
  })

  it('draws no bar at the first second of the day, which is in none', async () => {
    await watched()
    await waitFor(() => expect(screen.queryByText('Reading the day…')).not.toBeInTheDocument())
    expect(chartOf(SPOT).data()).toEqual([])
    expect(screen.getByText('no price yet')).toBeInTheDocument()
  })

  it('grows the forming bar as the clock moves, with no redraw', async () => {
    const { send } = await watched()
    send(['state', state(130)])
    const chart = await drawn(SPOT)
    chart.series().setData.mockClear()
    send(['state', state(150)])
    expect(lastClose(SPOT)).toBe(25_001.5)
    expect(chart.data()).toHaveLength(3)
    send(['state', state(181)])
    expect(chart.data()).toHaveLength(4)
    expect(chart.series().setData).not.toHaveBeenCalled()
  })

  it('redraws on a seek back, with nothing past it', async () => {
    const { send } = await watched()
    send(['state', state(300)])
    const chart = await drawn(SPOT)
    expect(chart.data()).toHaveLength(5)
    chart.series().setData.mockClear()
    send(['state', state(70, { playing: false })])
    expect(chart.series().setData).toHaveBeenCalledOnce()
    expect(chart.data().map((bar) => [bar.time, bar.close])).toEqual([
      [chartTime(at(0)), 25_000.6],
      [chartTime(at(60)), 25_000.7],
    ])
  })

  it('updates at most once a frame however many states arrive', async () => {
    const { send } = await watched()
    send(['state', state(130)])
    const chart = await drawn(SPOT)
    chart.series().update.mockClear()
    send(...Array.from({ length: 20 }, (_, each): [string, unknown] => ['state', state(131 + each)]))
    expect(chart.series().update).toHaveBeenCalledOnce()
    expect(lastClose(SPOT)).toBe(25_001.5)
  })

  it('passes over an unknown second in a candle and breaks a line at it, never drawing a zero', async () => {
    const values = [ATM, ATM + 100, null, null, ATM + 400]
    const { send } = await watched({ [`GET ${seriesPath('spot')}`]: json(dayOf(values)) })
    send(['state', state(4)])
    const chart = await drawn(SPOT)
    expect(chart.data()).toEqual([{ time: chartTime(at(0)), open: 25_001, high: 25_004, low: 25_001, close: 25_004 }])
    await userEvent.click(pane('1').getByRole('button', { name: '1s' }))
    const line = await drawn(SPOT)
    expect(line.series().kind).toBe('line')
    expect(line.data()).toEqual([
      { time: chartTime(at(0)), value: 25_000 },
      { time: chartTime(at(1)), value: 25_001, color: 'transparent' },
      { time: chartTime(at(2)) },
      { time: chartTime(at(3)) },
      { time: chartTime(at(4)), value: 25_004 },
    ])
  })

  it('breaks a line of seconds at a gap in the captured seconds', async () => {
    const reply = { from_ts: T0, after: [0, 1, 41, 42], value: [ATM, ATM, ATM, ATM] }
    const { send } = await watched({ [`GET ${seriesPath('spot')}`]: json(reply) })
    await userEvent.click(pane('1').getByRole('button', { name: '1s' }))
    send(['state', state(1)])
    await drawn(SPOT)
    send(['state', state(42)])
    expect(chartOf(SPOT).data()).toEqual([
      { time: chartTime(at(0)), value: 25_000 },
      { time: chartTime(at(1)), value: 25_000, color: 'transparent' },
      ...Array.from({ length: 39 }, (_, each) => ({ time: chartTime(at(2 + each)) })),
      { time: chartTime(at(41)), value: 25_000 },
      { time: chartTime(at(42)), value: 25_000 },
    ])
  })

  it('keeps the place of the bars with nothing known', async () => {
    const reply = { from_ts: T0, after: [0, 1, 181, 182], value: [ATM, ATM, ATM, ATM] }
    const { send } = await watched({ [`GET ${seriesPath('spot')}`]: json(reply) })
    send(['state', state(182)])
    await drawn(SPOT)
    expect(chartOf(SPOT).data().map(({ time }) => time)).toEqual([0, 60, 120, 180].map((second) => chartTime(at(second))))
    expect(chartOf(SPOT).data()[1]).toEqual({ time: chartTime(at(60)) })
  })

  it('says how much of a closed bar was captured', async () => {
    const after = Array.from({ length: 50 }, (_, second) => second)
    const reply = { from_ts: T0, after: [...after, 61], value: [...after.map(() => ATM), ATM] }
    const { send } = await watched({ [`GET ${seriesPath('spot')}`]: json(reply) })
    send(['state', state(59)])
    await drawn(SPOT)
    expect(screen.queryByText(/seconds captured/, { selector: 'span' })).not.toBeInTheDocument()
    send(['state', state(60)])
    expect(screen.getByText('49 of 60 seconds captured')).toBeInTheDocument()
  })

  it('draws in the timeframe and the way it is asked', async () => {
    const { send } = await watched()
    send(['state', state(310)])
    await drawn(SPOT)
    await userEvent.click(pane('1').getByRole('button', { name: '5m' }))
    expect(chartOf(SPOT).data().map((bar) => bar.time)).toEqual([chartTime(at(0)), chartTime(at(300))])
    await userEvent.click(pane('1').getByRole('button', { name: 'Line' }))
    expect(chartOf(SPOT).series().kind).toBe('line')
    expect(chartOf(SPOT).data()).toEqual([
      { time: chartTime(at(0)), value: 25_003 },
      { time: chartTime(at(300)), value: 25_003.1 },
    ])
    expect(shownCharts()).toHaveLength(1)
  })

  it('draws seconds as a line only', async () => {
    await watched()
    await userEvent.click(pane('1').getByRole('button', { name: '1s' }))
    expect(pane('1').getByRole('button', { name: 'Candles' })).toBeDisabled()
    expect(pane('1').getByRole('button', { name: 'Line' })).toHaveAttribute('aria-pressed', 'true')
    await userEvent.click(pane('1').getByRole('button', { name: '1m' }))
    expect(pane('1').getByRole('button', { name: 'Candles' })).toHaveAttribute('aria-pressed', 'true')
  })

  it("frames the whole day when asked, and goes to the replay's second on Latest", async () => {
    const { send } = await watched()
    send(['state', state(130)])
    const chart = await drawn(SPOT)
    await userEvent.click(pane('1').getByRole('button', { name: 'Fit' }))
    expect(chart.scale.setVisibleLogicalRange).toHaveBeenLastCalledWith({ from: 0, to: chart.times().length - 1 })
    await userEvent.click(pane('1').getByRole('button', { name: 'Latest' }))
    const last = chart.data().at(-1)?.time ?? 0
    expect(chart.scale.setVisibleLogicalRange).toHaveBeenLastCalledWith({ from: 0, to: chart.times().indexOf(last) + 6 })
    expect(chart.times().indexOf(last)).toBe(2)
  })

  it('says a chart that could not be read, and draws nothing for it', async () => {
    const { send } = await watched({ [`GET ${seriesPath('spot')}`]: json({ error: { code: 'internal', message: 'the reader failed' } }, 500) })
    send(['state', state(130)])
    expect(await screen.findByRole('alert')).toHaveTextContent('The chart could not be read: the reader failed')
    expect(chartOf(SPOT).data()).toEqual([])
    expect(screen.getByRole('button', { name: 'Pause' })).toBeEnabled()
  })

  it('removes its chart with the page', async () => {
    const { view } = await watched()
    expect(shownCharts()).toHaveLength(1)
    view.unmount()
    expect(shownCharts()).toEqual([])
  })

  it("draws in the theme's colours, and takes the other theme without drawing its data again", async () => {
    removeSheet = themeSheet()
    chooseTheme('light')
    const { send } = await watched()
    send(['fill', fill(90)], ['state', state(130)])
    const chart = await drawn(SPOT)
    expect(chart.options).toMatchObject({ layout: { textColor: TOKEN_VALUES.light['--color-muted'], fontFamily: TOKEN_VALUES.light['--font-mono'] } })
    const colours = (theme: 'light' | 'dark') =>
      expect.objectContaining({ upColor: chartColour('--chart-gain', theme), downColor: chartColour('--chart-loss', theme) })
    expect(chart.series().applyOptions).toHaveBeenLastCalledWith(colours('light'))
    await waitFor(() => expect(chart.marks().map((mark) => mark.color)).toEqual([chartColour('--chart-loss', 'light')]))
    chart.series().setData.mockClear()
    act(() => chooseTheme('dark'))
    await waitFor(() => expect(chart.series().applyOptions).toHaveBeenLastCalledWith(colours('dark')))
    expect(chart.applyOptions).toHaveBeenCalledWith(
      expect.objectContaining({ layout: expect.objectContaining({ textColor: TOKEN_VALUES.dark['--color-muted'] }) }),
    )
    expect(chart.marks().map((mark) => mark.color)).toEqual([chartColour('--chart-loss', 'dark')])
    expect(chart.series().setData).not.toHaveBeenCalled()
    expect(shownCharts()).toEqual([chart])
  })
})

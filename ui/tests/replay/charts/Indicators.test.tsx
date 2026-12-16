import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { type Route, json } from '../../pages/admin/serve'
import { chartTime } from '../../../src/charts/chartTime'
import { remembered } from '../../../src/replay/charts/layouts'
import { priceText } from '../../../src/replay/charts/paneChart'
import { SPOT, drawn, pane, watched } from '../chartPage'
import { ATM, GRID, T0, at, state } from '../fixtures'
import { chartOf, resetCharts } from '../lightweightCharts'
import { DAY, dayOf, rising, seriesPath } from '../page'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const CE_KEY = 'OPT:NFO:NIFTY:2026-11-03:2500000:CE'
const CE_NAME = 'NIFTY 25,000 CE'
const LAST_OF_A_SECOND = 999
const LAST_SECOND = (GRID.last_ts - T0) / 1000
const VOLUME_PATH = `/api/v1/market/series?key=${encodeURIComponent(CE_KEY)}&date=${DAY}&fields=volume&from_ts=${T0}&to_ts=${GRID.last_ts + LAST_OF_A_SECOND}`
const VOLUME_TO_THE_LAST_SECONDS_START = `/api/v1/market/series?key=${encodeURIComponent(CE_KEY)}&date=${DAY}&fields=volume&from_ts=${T0}&to_ts=${GRID.last_ts}`
const TRADED = {
  [`GET ${seriesPath('ce', ATM)}`]: json({ ...dayOf(rising(400, 10_000)), key: CE_KEY }),
  [`GET ${VOLUME_PATH}`]: json({ rows: rising(400, 0).map((cumulative, second) => ({ ts: at(second), volume: cumulative * 10 })), gaps: [] }),
  [`GET ${seriesPath('atm_iv')}`]: json({ ...dayOf(rising(400, 1_350)), strike: rising(400).map(() => ATM) }),
}

const SERVED = rising(400, 0).map((second) => 30_000 + 7 * second)
const MINUTE_ENDS = [60, 120, 180, 240]

function minuteVwap(minutes: readonly { price: number; weight: number }[]) {
  const weight = minutes.reduce((sum, minute) => sum + minute.weight, 0)
  return minutes.reduce((sum, minute) => sum + minute.price * minute.weight, 0) / weight / 100
}

function risingMinutes(count: number) {
  return Array.from({ length: count }, (_, minute) => ({ price: 10_000 + 60 * (minute + 1) + 59, weight: 600 }))
}

function expectServed(found: readonly (number | undefined)[], served: readonly (number | null)[], seconds: readonly number[]) {
  expect(found).toHaveLength(seconds.length)
  seconds.forEach((second, at) => {
    const value = served[second]
    if (value === null) {
      expect(found[at], `the candle ending ${second}`).toBeUndefined()
    } else {
      expect(found[at], `the candle ending ${second}`).toBeCloseTo(value / 100, 9)
    }
  })
}

async function open(name: string) {
  await userEvent.click(pane(name).getByRole('button', { name: /^Indicators/ }))
  return within(pane(name).getByRole('group', { name: 'Indicators shown' }))
}

async function shownAt(seconds: number, routes: Record<string, Route> = {}) {
  const watching = await watched({ ...TRADED, ...routes })
  watching.send(['state', state(seconds)])
  return { ...watching, chart: await drawn(SPOT) }
}

describe("a chart's indicators", () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('offer EMA 9, EMA 21, VWAP, Bollinger, RSI and the Fibonacci ladder in a dropdown of checkboxes, none ticked at first', async () => {
    await shownAt(1_800)
    const menu = await open('1')
    expect(menu.getAllByRole('checkbox').map((box) => box.getAttribute('aria-label') ?? box.closest('label')?.textContent)).toEqual([
      'EMA 9',
      'EMA 21',
      'VWAP',
      'Bollinger 20, 2',
      'RSI 14',
      'Fibonacci ladder',
    ])
    for (const box of menu.getAllByRole('checkbox')) {
      expect(box).not.toBeChecked()
    }
  })

  it('draw an EMA and the bands on the chart and the RSI in a pane below, each cleared by its checkbox', async () => {
    await shownAt(1_800)
    await userEvent.click(within(pane('1').getByRole('group', { name: 'Timeframe' })).getByRole('button', { name: '5s' }))
    const chart = await drawn(SPOT)
    const menu = await open('1')
    await userEvent.click(menu.getByRole('checkbox', { name: 'EMA 9' }))
    await userEvent.click(menu.getByRole('checkbox', { name: 'Bollinger 20, 2' }))
    await userEvent.click(menu.getByRole('checkbox', { name: 'RSI 14' }))
    await waitFor(() => expect(chart.line('EMA 9')?.data().length).toBeGreaterThan(0))
    const ema = chart.line('EMA 9')?.data() ?? []
    expect(ema.slice(0, 8).every((datum) => datum.value === undefined)).toBe(true)
    expect(ema[8]?.value).toBeTypeOf('number')
    expect(chart.line('EMA 9')?.pane).toBe(0)
    expect(['BB mid', 'BB upper', 'BB lower'].map((title) => chart.line(title)?.pane)).toEqual([0, 0, 0])
    expect(chart.line('RSI 14')?.pane).toBe(1)
    const scale = chart.line('RSI 14')?.options.autoscaleInfoProvider as (() => unknown) | undefined
    expect(scale?.()).toEqual({ priceRange: { minValue: 0, maxValue: 100 } })
    expect(pane('1').getByRole('button', { name: 'Indicators 3' })).toBeInTheDocument()
    await userEvent.click(menu.getByRole('checkbox', { name: 'RSI 14' }))
    expect(chart.line('RSI 14')).toBeUndefined()
    expect(chart.line('EMA 9')).toBeDefined()
    expect(remembered().looks[0]).toMatchObject({ width: 5, indicators: ['ema9', 'bollinger'] })
  })

  it('redraw whole when the timeframe changes under them, never sending an older bar', async () => {
    await shownAt(360)
    const timeframe = within(pane('1').getByRole('group', { name: 'Timeframe' }))
    await userEvent.click(timeframe.getByRole('button', { name: '5s' }))
    const chart = await drawn(SPOT)
    const menu = await open('1')
    await userEvent.click(menu.getByRole('checkbox', { name: 'EMA 9' }))
    await userEvent.click(menu.getByRole('checkbox', { name: 'RSI 14' }))
    await waitFor(() => expect(chart.line('EMA 9')?.data().length).toBeGreaterThan(0))
    const timesOf = (data: readonly { time: number }[] | undefined) => (data ?? []).map((datum) => datum.time)
    const fiveSeconds = chart.data().length
    await userEvent.click(timeframe.getByRole('button', { name: '1s' }))
    await waitFor(() => expect(chartOf(SPOT).data().length).toBeGreaterThan(fiveSeconds))
    const seconds = chartOf(SPOT)
    await waitFor(() => expect(timesOf(seconds.line('EMA 9')?.data())).toEqual(timesOf(seconds.data())))
    expect(screen.queryByText(/Something went wrong|could not be drawn/)).toBeNull()
    await userEvent.click(timeframe.getByRole('button', { name: '5s' }))
    await waitFor(() => expect(chartOf(SPOT).data()).toHaveLength(fiveSeconds))
    const bars = chartOf(SPOT)
    await waitFor(() => expect(timesOf(bars.line('RSI 14')?.data())).toEqual(timesOf(bars.data())))
    expect(screen.queryByText(/Something went wrong|could not be drawn/)).toBeNull()
  })

  it('at one second, leave an unknown second unknown and start again after it', async () => {
    const UNKNOWN = 100
    const prices = rising(400, 10_000).map((price, second) => (second === UNKNOWN ? null : price))
    const watching = await watched({ ...TRADED, [`GET ${seriesPath('ce', ATM)}`]: json({ ...dayOf(prices), key: CE_KEY }) })
    watching.send(['state', state(200)])
    await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), 'ce')
    await userEvent.click(within(pane('1').getByRole('group', { name: 'Timeframe' })).getByRole('button', { name: '1s' }))
    await drawn(CE_NAME)
    const menu = await open('1')
    await userEvent.click(menu.getByRole('checkbox', { name: 'EMA 9' }))
    await waitFor(() => expect(chartOf(CE_NAME).line('EMA 9')?.data().length).toBeGreaterThan(0))
    const ema = chartOf(CE_NAME).line('EMA 9')?.data() ?? []
    const valueAt = (second: number) => ema.find((datum) => datum.time === chartTime(at(second)))
    expect(valueAt(UNKNOWN)).toBeDefined()
    expect(valueAt(UNKNOWN)?.value).toBeUndefined()
    expect(valueAt(UNKNOWN + 8)?.value).toBeUndefined()
    expect(valueAt(UNKNOWN + 9)?.value).toBeCloseTo(100 + (UNKNOWN + 5) / 100, 9)
    expect(valueAt(UNKNOWN - 1)?.value).toBeTypeOf('number')
  })

  it('grey out VWAP on a line with no traded volume, and say why', async () => {
    await shownAt(1_800)
    const menu = await open('1')
    const vwap = menu.getByRole('checkbox', { name: 'VWAP' })
    expect(vwap).toBeDisabled()
    expect(menu.getByText(/VWAP needs traded volume.*chart a CE, a PE, a straddle, a future or a stock/)).toBeInTheDocument()
  })

  it("draw VWAP on an option by Spike's minutes, its own price and volume from 09:15 to the replay time, with no formula in the menu", async () => {
    const { sent } = await shownAt(290)
    await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), 'ce')
    const chart = await drawn(CE_NAME)
    const menu = await open('1')
    expect(menu.queryByText(/one-minute bars/)).not.toBeInTheDocument()
    await userEvent.click(menu.getByRole('checkbox', { name: 'VWAP' }))
    await waitFor(() => expect(chart.line('VWAP')?.data().some((datum) => typeof datum.value === 'number')).toBe(true))
    expect(sent.map((each) => each.path)).toContain(VOLUME_PATH)
    const vwap = (chart.line('VWAP')?.data() ?? []).map((datum) => datum.value)
    const byEnd = [undefined, minuteVwap(risingMinutes(1)), minuteVwap(risingMinutes(2)), minuteVwap(risingMinutes(3)), minuteVwap(risingMinutes(3))]
    expect(vwap).toHaveLength(byEnd.length)
    byEnd.forEach((expected, at) => (expected === undefined ? expect(vwap[at]).toBeUndefined() : expect(vwap[at]).toBeCloseTo(expected, 9)))
  })

  it("draw an option's VWAP to the day's last second, the minute still forming never in it", async () => {
    const volumes = rising(400, 0).map((cumulative, second) => ({ ts: at(second), volume: cumulative * 10 }))
    const prices = { from_ts: T0, after: [...rising(400, 0), LAST_SECOND], value: [...rising(400, 10_000), 10_500], key: CE_KEY }
    const watching = await watched({
      ...TRADED,
      [`GET ${seriesPath('ce', ATM)}`]: json(prices),
      [`GET ${VOLUME_TO_THE_LAST_SECONDS_START}`]: json({ rows: volumes, gaps: [] }),
      [`GET ${VOLUME_PATH}`]: json({ rows: [...volumes, { ts: GRID.last_ts + 500, volume: 5_000 }], gaps: [] }),
    })
    watching.send(['state', state(LAST_SECOND, { spot_paise: ATM })])
    await drawn(SPOT)
    await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), 'ce')
    const chart = await drawn(CE_NAME)
    const menu = await open('1')
    await userEvent.click(menu.getByRole('checkbox', { name: 'VWAP' }))
    const lastCandle = T0 + Math.floor((GRID.last_ts - 1000 - T0) / 60_000) * 60_000
    await waitFor(() => expect(chart.line('VWAP')?.data().at(-1)?.time).toBe(chartTime(lastCandle)))
    const minutes = [...risingMinutes(5), { price: 10_399, weight: 400 }]
    expect(chart.line('VWAP')?.data().at(-1)?.value).toBeCloseTo(minuteVwap(minutes), 9)
  })

  it("draw a straddle's VWAP as served, at each candle's last second so far, with no formula in the menu (UI-9)", async () => {
    const path = seriesPath('straddle_vwap', ATM)
    const { sent, send } = await shownAt(290, { [`GET ${path}`]: json(dayOf(SERVED)) })
    await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), 'straddle')
    const chart = await drawn('NIFTY 25,000 straddle')
    const menu = await open('1')
    expect(menu.queryByText(/one-minute bars/)).not.toBeInTheDocument()
    await userEvent.click(menu.getByRole('checkbox', { name: 'VWAP' }))
    await waitFor(() => expect(chart.line('VWAP')?.data().length).toBe(5))
    expect(sent.map((each) => each.path)).toContain(path)
    expect(sent.filter((each) => each.path.includes('_volume'))).toEqual([])
    const valuesOf = () => (chart.line('VWAP')?.data() ?? []).map((datum) => datum.value)
    expectServed(valuesOf(), SERVED, [...MINUTE_ENDS, 290])
    const sets = chart.line('VWAP')?.setData.mock.calls.length
    send(['state', state(295)])
    await waitFor(() => expect(valuesOf().at(-1)).toBeCloseTo(SERVED[295] / 100, 9))
    expectServed(valuesOf(), SERVED, [...MINUTE_ENDS, 295])
    expect(chart.line('VWAP')?.setData.mock.calls.length, 'a tick steps the line forward').toBe(sets)
  })

  it("read VWAP's value in the legend for the candle the legend reads, and say where it is unknown", async () => {
    const served = SERVED.map((value, second) => (second === 120 ? null : value))
    const { send } = await shownAt(290, { [`GET ${seriesPath('straddle_vwap', ATM)}`]: json(dayOf(served)) })
    await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), 'straddle')
    const chart = await drawn('NIFTY 25,000 straddle')
    const legend = () => pane('1').getByText('NIFTY 25,000 straddle', { selector: 'strong' }).parentElement
    expect(legend()).not.toHaveTextContent('VWAP')
    const menu = await open('1')
    await userEvent.click(menu.getByRole('checkbox', { name: 'VWAP' }))
    await waitFor(() => expect(legend()).toHaveTextContent(`VWAP ${priceText((served[290] ?? 0) / 100)}`))
    act(() => chart.point({ point: { x: 0, y: 30 }, time: chartTime(at(60)), sourceEvent: {} }))
    expect(legend()).toHaveTextContent('VWAP unknown')
    act(() => chart.point({ point: { x: 0, y: 30 }, time: chartTime(at(0)), sourceEvent: {} }))
    expect(legend()).toHaveTextContent(`VWAP ${priceText((served[60] ?? 0) / 100)}`)
    act(() => chart.point({}))
    send(['state', state(295)])
    await waitFor(() => expect(legend()).toHaveTextContent(`VWAP ${priceText((served[295] ?? 0) / 100)}`))
  })

  it("read a straddle's VWAP once, the same one-minute line at every width", async () => {
    const { sent } = await shownAt(290, { [`GET ${seriesPath('straddle_vwap', ATM)}`]: json(dayOf(SERVED)) })
    await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), 'straddle')
    await drawn('NIFTY 25,000 straddle')
    const menu = await open('1')
    await userEvent.click(menu.getByRole('checkbox', { name: 'VWAP' }))
    await waitFor(() => expect(chartOf('NIFTY 25,000 straddle').line('VWAP')?.data().length).toBe(5))
    await userEvent.click(within(pane('1').getByRole('group', { name: 'Timeframe' })).getByRole('button', { name: '5s' }))
    await waitFor(() => expect(chartOf('NIFTY 25,000 straddle').line('VWAP')?.data().length).toBe(58))
    expect(sent.filter((each) => each.path.includes('_vwap')).map((each) => each.path)).toEqual([seriesPath('straddle_vwap', ATM)])
    const values = (chartOf('NIFTY 25,000 straddle').line('VWAP')?.data() ?? []).map((datum) => datum.value)
    expectServed(values, SERVED, Array.from({ length: 58 }, (_, candle) => Math.min(5 * candle + 5, 290)))
  })

  it("draw an IV chart from the day's IV, in percent", async () => {
    await shownAt(300)
    await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), 'atm_iv')
    const chart = await drawn('NIFTY ATM IV')
    expect(chartOf('NIFTY ATM IV')).toBe(chart)
    expect(chart.data().at(-1)?.close ?? chart.data().at(-1)?.value).toBeCloseTo(13.5 + 2.99, 1)
    const menu = await open('1')
    expect(menu.getByRole('checkbox', { name: 'VWAP' })).toBeDisabled()
  })
})

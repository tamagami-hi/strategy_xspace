import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { json } from '../../pages/admin/serve'
import { chartTime } from '../../../src/charts/chartTime'
import { remembered } from '../../../src/replay/charts/layouts'
import { SPOT, drawn, pane, watched } from '../chartPage'
import { ATM, GRID, T0, at, state } from '../fixtures'
import { chartOf, resetCharts } from '../lightweightCharts'
import { DAY, dayOf, rising, seriesPath } from '../page'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const CE_ID = 72
const CE_NAME = 'NIFTY 25,000 CE'
const VOLUME_PATH = `/api/v1/market/series?security_id=${CE_ID}&date=${DAY}&fields=volume&from_ts=${T0}&to_ts=${GRID.last_ts}`
const TRADED = {
  [`GET ${seriesPath('ce', ATM)}`]: json({ ...dayOf(rising(400, 10_000)), security_id: CE_ID }),
  [`GET ${VOLUME_PATH}`]: json({ rows: rising(400, 0).map((cumulative, second) => ({ ts: at(second), volume: cumulative * 10 })), gaps: [] }),
  [`GET ${seriesPath('atm_iv')}`]: json({ ...dayOf(rising(400, 1_350)), strike: rising(400).map(() => ATM) }),
}

async function open(name: string) {
  await userEvent.click(pane(name).getByRole('button', { name: /^Indicators/ }))
  return within(pane(name).getByRole('group', { name: 'Indicators shown' }))
}

async function shownAt(seconds: number) {
  const watching = await watched(TRADED)
  watching.send(['state', state(seconds)])
  return { ...watching, chart: await drawn(SPOT) }
}

describe("a chart's indicators", () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('offer EMA 9, EMA 21, VWAP, Bollinger and RSI in a dropdown of checkboxes, none ticked at first', async () => {
    await shownAt(1_800)
    const menu = await open('1')
    expect(menu.getAllByRole('checkbox').map((box) => box.getAttribute('aria-label') ?? box.closest('label')?.textContent)).toEqual([
      'EMA 9',
      'EMA 21',
      'VWAP',
      'Bollinger 20, 2',
      'RSI 14',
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
    const watching = await watched({ ...TRADED, [`GET ${seriesPath('ce', ATM)}`]: json({ ...dayOf(prices), security_id: CE_ID }) })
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
    expect(menu.getByText(/VWAP needs one traded security's volume.*chart a CE, a PE, a future or a stock/)).toBeInTheDocument()
  })

  it("draw VWAP on an option from its own security's volume, from the 09:15 bar to the replay time", async () => {
    const { sent } = await shownAt(290)
    await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), 'ce')
    const chart = await drawn(CE_NAME)
    const menu = await open('1')
    await userEvent.click(menu.getByRole('checkbox', { name: 'VWAP' }))
    await waitFor(() => expect(chart.line('VWAP')?.data().some((datum) => typeof datum.value === 'number')).toBe(true))
    expect(sent.map((each) => each.path)).toContain(VOLUME_PATH)
    const bars = [0, 60, 120, 180, 240].map((start) => {
      const last = Math.min(start + 60, 290)
      const high = 100 + last / 100
      const low = 100 + (start + 1) / 100
      return { typical: (high + low + high) / 3, volume: 10 * (last - start) }
    })
    const weighed = bars.reduce((sum, bar) => sum + bar.typical * bar.volume, 0)
    const traded = bars.reduce((sum, bar) => sum + bar.volume, 0)
    const vwap = chart.line('VWAP')?.data() ?? []
    expect(vwap[0]?.value).toBeCloseTo(bars[0].typical, 9)
    expect(vwap.at(-1)?.value).toBeCloseTo(weighed / traded, 9)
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

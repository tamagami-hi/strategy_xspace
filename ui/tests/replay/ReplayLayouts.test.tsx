import { act, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../src/charts/chartTime'
import { json } from '../pages/admin/serve'
import { FakeEventSource } from '../support/fakeEventSource'
import { SPOT, drawn, lastClose, layout, pane, watched, watchedWithTheStraddle } from './chartPage'
import { ATM, HIGHER, HIGHER_CE, at, position, state } from './fixtures'
import { chartOf, resetCharts, shownCharts } from './lightweightCharts'
import { dayOf, rising, seriesPath, seriesRead } from './page'
import { forgetKept } from '../../src/pages/shell/kept'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

describe('charts beside each other', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('read no strike until the spot is known, and keep the strikes chosen when a second has no spot', async () => {
    const { sent, send } = await watched()
    await layout('Four charts')
    await waitFor(() => expect(seriesRead(sent)).toContain(seriesPath('spot')))
    expect(seriesRead(sent).some((path) => path.includes('strike_paise'))).toBe(false)
    send(['state', state(130)])
    await drawn('NIFTY 25,000 PE')
    send(['state', state(131, { spot_paise: null })])
    send(['state', state(132, { spot_paise: ATM + 5_000 })])
    await waitFor(() => expect(pane('1').getByRole('img')).toHaveAttribute('data-last', String(at(120))))
    expect(shownCharts().map((chart) => chart.box.getAttribute('aria-label'))).toEqual([
      SPOT,
      'NIFTY ATM straddle',
      'NIFTY 25,000 CE',
      'NIFTY 25,000 PE',
    ])
  })

  it('read four series when there are four: the spot, the ATM straddle and the ATM strike CE and PE', async () => {
    const { sent, send } = await watched()
    send(['state', state(130)])
    await drawn(SPOT)
    await layout('Four charts')
    expect(shownCharts().map((chart) => chart.box.getAttribute('aria-label'))).toEqual([
      SPOT,
      'NIFTY ATM straddle',
      'NIFTY 25,000 CE',
      'NIFTY 25,000 PE',
    ])
    await drawn('NIFTY 25,000 PE')
    expect(seriesRead(sent).toSorted()).toEqual(
      [seriesPath('spot'), seriesPath('atm_straddle'), seriesPath('ce', ATM), seriesPath('pe', ATM)].toSorted(),
    )
    expect(['1', '2', '3', '4'].map((name) => pane(name).getByRole('img').getAttribute('data-last'))).toEqual(Array(4).fill(String(at(120))))
  })

  it.each([
    ['One chart', 1],
    ['Two charts side by side', 2],
    ['Two charts, one above the other', 2],
    ['One large chart and two small', 3],
    ['Four charts', 4],
  ])('are as many as %s says', async (name, count) => {
    await watched()
    await layout('Four charts')
    await layout(name)
    expect(screen.getAllByRole('region', { name: /^Chart \d$/ })).toHaveLength(count)
    expect(shownCharts()).toHaveLength(count)
  })

  it('keep each its own source, timeframe and way of drawing', async () => {
    const { send } = await watched()
    send(['state', state(310)])
    await layout('Four charts')
    await userEvent.selectOptions(pane('2').getByLabelText('Chart of'), 'vix')
    await userEvent.selectOptions(pane('2').getByLabelText('Timeframe'), '300')
    await userEvent.click(pane('3').getByRole('button', { name: 'Line' }))
    await drawn('India VIX')
    expect(chartOf('India VIX').data()).toHaveLength(2)
    expect(chartOf('India VIX').series().kind).toBe('candles')
    expect(chartOf('NIFTY 25,000 CE').series().kind).toBe('line')
    expect(chartOf('NIFTY 25,000 CE').data()).toHaveLength(6)
    expect(chartOf(SPOT).data()).toHaveLength(6)
    expect(chartOf(SPOT).series().kind).toBe('candles')
    expect(pane('1').getByLabelText('Timeframe')).toHaveValue('60')
    expect(pane('4').getByLabelText('Chart of')).toHaveValue('pe')
  })

  it('all move with the clock, and all go back with it', async () => {
    const { send } = await watched()
    send(['state', state(130)])
    await layout('Four charts')
    await drawn('NIFTY 25,000 PE')
    send(['state', state(250)])
    expect(shownCharts().map((chart) => chart.data().length)).toEqual([5, 5, 5, 5])
    send(['state', state(59, { playing: false })])
    expect(shownCharts().map((chart) => chart.data().length)).toEqual([1, 1, 1, 1])
    expect(lastClose('NIFTY 25,000 PE')).toBe(110.59)
  })

  it('show a pressed position in the last of them, leaving the others', async () => {
    const { send } = await watchedWithTheStraddle()
    send(['state', state(130, { positions: [position({ leg: 1, key: HIGHER_CE.key })] })])
    await layout('Two charts side by side')
    await userEvent.click(await screen.findByRole('button', { name: /65 NIFTY 25,050 CE/ }))
    await drawn('NIFTY 25,050 CE')
    expect(shownCharts().map((chart) => chart.box.getAttribute('aria-label'))).toEqual([SPOT, 'NIFTY 25,050 CE'])
  })

  it.each([
    ['Two charts side by side', 2],
    ['Two charts, one above the other', 2],
    ['One large chart and two small', 3],
    ['Four charts', 4],
  ])('in %s, leave every crosshair to the chart under the pointer, drawing none on another', async (name, count) => {
    const { send } = await watched()
    send(['state', state(130)])
    await layout('Four charts')
    await layout(name)
    await waitFor(() => expect(shownCharts().map((chart) => chart.data().length > 0)).toEqual(Array(count).fill(true)))
    const charts = shownCharts()
    for (const pointed of charts) {
      act(() => pointed.point({ point: { x: 10, y: 30 }, time: chartTime(at(60)), sourceEvent: {} }))
      act(() => pointed.point({}))
    }
    for (const chart of charts) {
      expect(chart.setCrosshairPosition, chart.box.getAttribute('aria-label') ?? '').not.toHaveBeenCalled()
      expect(chart.clearCrosshairPosition, chart.box.getAttribute('aria-label') ?? '').not.toHaveBeenCalled()
    }
  })

  it("read the bar under the pointer, and the latest once it leaves", async () => {
    const { send } = await watched()
    send(['state', state(130)])
    const chart = await drawn(SPOT)
    const legend = () => pane('1').getByText(SPOT, { selector: 'strong' }).parentElement
    expect(legend()).toHaveTextContent('C 25,001.30')
    act(() => chart.point({ point: { x: 0, y: 30 }, time: chartTime(at(0)), sourceEvent: {} }))
    expect(legend()).toHaveTextContent('C 25,000.60')
    expect(legend()).not.toHaveTextContent('%')
    act(() => chart.point({}))
    expect(legend()).toHaveTextContent('C 25,001.30+0.10 (+0.00%)')
  })

  it('name the strike the ATM straddle followed at the bar read', async () => {
    const strike = Array.from({ length: 400 }, (_, second) => (second <= 60 ? ATM : HIGHER))
    const { send } = await watched({ [`GET ${seriesPath('atm_straddle')}`]: json({ ...dayOf(rising(400, 20_000)), strike }) })
    send(['state', state(120, { playing: false })])
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'atm_straddle')
    const chart = await drawn('NIFTY ATM straddle')
    expect(screen.getByText('strike 25,050')).toBeInTheDocument()
    act(() => chart.point({ point: { x: 0, y: 30 }, time: chartTime(at(0)), sourceEvent: {} }))
    expect(screen.getByText('strike 25,000')).toBeInTheDocument()
  })
})

describe('the charts a user left', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('come back as they were, the layout and how each was drawn', async () => {
    const first = await watched()
    await layout('Two charts side by side')
    await userEvent.selectOptions(pane('2').getByLabelText('Timeframe'), '300')
    await userEvent.click(pane('2').getByRole('button', { name: 'Line' }))
    first.view.unmount()
    forgetKept()
    resetCharts()
    FakeEventSource.opened = []
    await watched()
    expect(screen.getAllByRole('region', { name: /^Chart \d$/ })).toHaveLength(2)
    expect(pane('2').getByLabelText('Timeframe')).toHaveValue('300')
    expect(pane('2').getByRole('button', { name: 'Line' })).toHaveAttribute('aria-pressed', 'true')
    expect(pane('1').getByLabelText('Timeframe')).toHaveValue('60')
  })

  it('are one chart of the spot when what was kept cannot be read', async () => {
    localStorage.setItem('strategyspace.replay.charts', '{"layout":"nine","looks":[{"width":7}]}')
    await watched()
    expect(shownCharts().map((chart) => chart.box.getAttribute('aria-label'))).toEqual([SPOT])
  })
})

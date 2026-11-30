import { waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ATM_VWAP_TITLE } from '../../../src/replay/charts/usePaneIndicators'
import { priceText } from '../../../src/replay/charts/paneChart'
import { type Route, json } from '../../pages/admin/serve'
import { SPOT, drawn, pane, watched } from '../chartPage'
import { ATM, HIGHER, state } from '../fixtures'
import { chartOf, resetCharts } from '../lightweightCharts'
import { dayOf, rising, seriesPath } from '../page'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const ATM_CHART = 'NIFTY ATM straddle'
const MOVED_AT = 150
const SERVED = rising(400, 0).map((second) => 30_000 + 7 * second)
const REFUSED = { error: { code: 'internal', message: 'the day could not be read' } }
const ATM_VWAP = seriesPath('atm_straddle_vwap')

function atmSeries() {
  const strike = rising(400, 0).map((second) => (second < MOVED_AT ? ATM : HIGHER))
  return { ...dayOf(rising(400, 20_000)), strike }
}

function drawnValues() {
  return (chartOf(ATM_CHART).line('VWAP')?.data() ?? []).map((datum) => datum.value)
}

function expectServed(seconds: readonly number[]) {
  const found = drawnValues()
  expect(found).toHaveLength(seconds.length)
  seconds.forEach((second, at) => expect(found[at], `the candle ending ${second}`).toBeCloseTo((SERVED[second] ?? 0) / 100, 9))
}

function legend() {
  return pane('1').getByText(ATM_CHART, { selector: 'strong' }).parentElement
}

async function atmWithVwap(seconds: number, routes: Record<string, Route>) {
  const watching = await watched({ [`GET ${seriesPath('atm_straddle')}`]: json(atmSeries()), ...routes })
  watching.send(['state', state(seconds, { spot_paise: ATM })])
  await drawn(SPOT)
  await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), 'atm_straddle')
  await drawn(ATM_CHART)
  await userEvent.click(pane('1').getByRole('button', { name: /^Indicators/ }))
  const menu = within(pane('1').getByRole('group', { name: 'Indicators shown' }))
  await userEvent.click(menu.getByRole('checkbox', { name: 'VWAP' }))
  return { ...watching, menu }
}

describe("the ATM straddle's VWAP", () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('is the served ATM straddle VWAP, one line for the day read once, its legend naming no strike', async () => {
    const { sent, menu } = await atmWithVwap(120, { [`GET ${ATM_VWAP}`]: json(dayOf(SERVED)) })
    expect(menu.queryByText(/one-minute bars|one total carries on/)).not.toBeInTheDocument()
    await waitFor(() => expect(drawnValues()).toHaveLength(2))
    expectServed([60, 120])
    expect(legend()).toHaveTextContent(`VWAP ${priceText((SERVED[120] ?? 0) / 100)}`)
    expect(legend()).not.toHaveTextContent(/VWAP [\d,.]+ at /)
    const slot = within(legend() as HTMLElement).getByText(/^VWAP /)
    expect(slot).toHaveAttribute('title', ATM_VWAP_TITLE)
    expect(sent.map((each) => each.path).filter((path) => path.includes('_vwap'))).toEqual([ATM_VWAP])
  })

  it('steps forward across a change of the ATM strike and is never drawn again for it', async () => {
    const { send, sent } = await atmWithVwap(120, { [`GET ${ATM_VWAP}`]: json(dayOf(SERVED)) })
    await waitFor(() => expect(drawnValues()).toHaveLength(2))
    const line = chartOf(ATM_CHART).line('VWAP')
    const sets = line?.setData.mock.calls.length ?? 0
    send(['state', state(200, { spot_paise: HIGHER })])
    await waitFor(() => expect(drawnValues()).toHaveLength(4))
    expectServed([60, 120, 180, 200])
    expect(chartOf(ATM_CHART).line('VWAP')).toBe(line)
    expect(line?.setData.mock.calls.length, 'stepped, not drawn again').toBe(sets)
    expect(sent.filter((each) => each.path.includes('_vwap'))).toHaveLength(1)
  })

  it('draws only what the clock has reached after a seek back', async () => {
    const { send } = await atmWithVwap(290, { [`GET ${ATM_VWAP}`]: json(dayOf(SERVED)) })
    await waitFor(() => expect(drawnValues()).toHaveLength(5))
    send(['state', state(100, { spot_paise: ATM })])
    await waitFor(() => expect(drawnValues()).toHaveLength(2))
    expectServed([60, 100])
  })

  it('names a refused read of its series', async () => {
    await atmWithVwap(120, { [`GET ${ATM_VWAP}`]: json(REFUSED, 500) })
    await waitFor(() => expect(legend()).toHaveTextContent('VWAP could not be read: the day could not be read'))
  })
})

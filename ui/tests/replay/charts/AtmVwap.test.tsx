import { act, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../../src/charts/chartTime'
import { atmVwapNote } from '../../../src/replay/charts/usePaneIndicators'
import { priceText } from '../../../src/replay/charts/paneChart'
import { type Route, json } from '../../pages/admin/serve'
import { SPOT, drawn, pane, watched } from '../chartPage'
import { ATM, HIGHER, at, state } from '../fixtures'
import { chartOf, resetCharts } from '../lightweightCharts'
import { dayOf, rising, seriesPath } from '../page'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const ATM_CHART = 'NIFTY ATM straddle'
const MOVED_AT = 150
const DARK_FROM = 125
const DARK_TO = 135
const AT_ATM = rising(400, 0).map((second) => 30_000 + 7 * second)
const AT_HIGHER = rising(400, 0).map((second) => 50_000 + 11 * second)
const REFUSED = { error: { code: 'internal', message: 'the day could not be read' } }

function vwapPath(strike: number, width = 60) {
  return `${seriesPath('straddle_vwap', strike)}&width_seconds=${width}`
}

function atmSeries(dark = false) {
  const strike = rising(400, 0).map((second) => {
    if (dark && second >= DARK_FROM && second <= DARK_TO) {
      return null
    }
    return second < MOVED_AT ? ATM : HIGHER
  })
  return { ...dayOf(rising(400, 20_000)), strike }
}

function drawnValues() {
  return (chartOf(ATM_CHART).line('VWAP')?.data() ?? []).map((datum) => datum.value)
}

function expectServed(served: readonly number[], seconds: readonly number[]) {
  const found = drawnValues()
  expect(found).toHaveLength(seconds.length)
  seconds.forEach((second, at) => expect(found[at], `the candle ending ${second}`).toBeCloseTo((served[second] ?? 0) / 100, 9))
}

function lastSet() {
  return chartOf(ATM_CHART).line('VWAP')?.setData.mock.lastCall?.[0]
}

function legend() {
  return pane('1').getByText(ATM_CHART, { selector: 'strong' }).parentElement
}

async function atmWithVwap(seconds: number, routes: Record<string, Route>) {
  const watching = await watched(routes)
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

  it('is the served straddle VWAP of the strike ATM at the clock, at every candle, its strike named', async () => {
    const { sent, menu } = await atmWithVwap(120, {
      [`GET ${seriesPath('atm_straddle')}`]: json(atmSeries()),
      [`GET ${vwapPath(ATM)}`]: json(dayOf(AT_ATM)),
      [`GET ${vwapPath(HIGHER)}`]: json(dayOf(AT_HIGHER)),
    })
    expect(menu.getByText(atmVwapNote())).toBeInTheDocument()
    await waitFor(() => expect(drawnValues()).toHaveLength(2))
    expectServed(AT_ATM, [60, 120])
    expect(legend()).toHaveTextContent(`VWAP ${priceText((AT_ATM[120] ?? 0) / 100)} at 25,000 now`)
    const vwapReads = sent.map((each) => each.path).filter((path) => path.includes('_vwap'))
    expect(vwapReads.length).toBeGreaterThan(0)
    expect(vwapReads.filter((path) => !path.includes('?of=straddle_vwap&strike_paise='))).toEqual([])
  })

  it('is drawn again, whole, for the new strike when the ATM strike at the clock changes, and back on a seek', async () => {
    const { send } = await atmWithVwap(120, {
      [`GET ${seriesPath('atm_straddle')}`]: json(atmSeries()),
      [`GET ${vwapPath(ATM)}`]: json(dayOf(AT_ATM)),
      [`GET ${vwapPath(HIGHER)}`]: json(dayOf(AT_HIGHER)),
    })
    await waitFor(() => expect(drawnValues()).toHaveLength(2))
    const line = () => chartOf(ATM_CHART).line('VWAP')
    const lastSent = () => line()?.setData.mock.lastCall?.[0] ?? []
    send(['state', state(121, { spot_paise: ATM })])
    await waitFor(() => expect(drawnValues().at(-1)).toBeCloseTo((AT_ATM[121] ?? 0) / 100, 9))
    expect(lastSent(), 'a tick steps the line forward').toHaveLength(2)
    expect(line()?.update).toHaveBeenCalled()
    send(['state', state(200, { spot_paise: ATM })])
    await waitFor(() => expect(legend()).toHaveTextContent('at 25,050'))
    await waitFor(() => expect(drawnValues()).toHaveLength(4))
    expectServed(AT_HIGHER, [60, 120, 180, 200])
    expect(lastSent(), 'the new strike is drawn whole').toHaveLength(4)
    const kept = line()
    const sets = kept?.setData.mock.calls.length ?? 0
    send(['state', state(100, { spot_paise: ATM })])
    await waitFor(() => expect(legend()).toHaveTextContent('at 25,000'))
    await waitFor(() => expect(drawnValues()).toHaveLength(2))
    expectServed(AT_ATM, [60, 100])
    expect(line(), "the strike read before is drawn on the same line").toBe(kept)
    expect(kept?.setData.mock.calls.length, 'drawn whole again').toBeGreaterThan(sets)
  })

  it('never mixes two strikes when the day plays across a change onto a strike read before', async () => {
    const { send } = await atmWithVwap(200, {
      [`GET ${seriesPath('atm_straddle')}`]: json(atmSeries()),
      [`GET ${vwapPath(ATM)}`]: json(dayOf(AT_ATM)),
      [`GET ${vwapPath(HIGHER)}`]: json(dayOf(AT_HIGHER)),
    })
    await waitFor(() => expect(drawnValues()).toHaveLength(4))
    send(['state', state(140, { spot_paise: ATM })])
    await waitFor(() => expect(legend()).toHaveTextContent('at 25,000'))
    await waitFor(() => expect(drawnValues()).toHaveLength(3))
    expectServed(AT_ATM, [60, 120, 140])
    send(['state', state(160, { spot_paise: ATM })])
    await waitFor(() => expect(legend()).toHaveTextContent('at 25,050'))
    await waitFor(() => expect(drawnValues().at(-1)).toBeCloseTo((AT_HIGHER[160] ?? 0) / 100, 9))
    expectServed(AT_HIGHER, [60, 120, 160])
  })

  it("draws nothing of the old strike's while the new strike's series is read", async () => {
    let release = () => {}
    const pending = new Promise<Response>((done) => {
      release = () => done(Response.json(dayOf(AT_HIGHER)))
    })
    const { send } = await atmWithVwap(120, {
      [`GET ${seriesPath('atm_straddle')}`]: json(atmSeries()),
      [`GET ${vwapPath(ATM)}`]: json(dayOf(AT_ATM)),
      [`GET ${vwapPath(HIGHER)}`]: (() => pending) as unknown as Route,
    })
    await waitFor(() => expect(drawnValues()).toHaveLength(2))
    send(['state', state(200, { spot_paise: ATM })])
    await waitFor(() => expect(lastSet(), 'the line is kept and set empty').toEqual([]))
    expect(chartOf(ATM_CHART).line('VWAP')?.data()).toEqual([])
    expect(legend()).not.toHaveTextContent(/VWAP \d/)
    release()
    await waitFor(() => expect(drawnValues()).toHaveLength(4))
    expectServed(AT_HIGHER, [60, 120, 180, 200])
  })

  it('is unknown, and says why, where no strike is ATM at the clock', async () => {
    const { send } = await atmWithVwap(120, {
      [`GET ${seriesPath('atm_straddle')}`]: json(atmSeries(true)),
      [`GET ${vwapPath(ATM)}`]: json(dayOf(AT_ATM)),
    })
    await waitFor(() => expect(drawnValues()).toHaveLength(2))
    send(['state', state(130, { spot_paise: ATM })])
    await waitFor(() => expect(legend()).toHaveTextContent('VWAP unknown: no ATM strike now'))
    await waitFor(() => expect(lastSet(), 'the line is kept and set empty').toEqual([]))
    expect(chartOf(ATM_CHART).line('VWAP')?.data()).toEqual([])
  })

  it("says the VWAP's strike is the one ATM at the replay's second when the crosshair reads a candle of another", async () => {
    await atmWithVwap(200, {
      [`GET ${seriesPath('atm_straddle')}`]: json(atmSeries()),
      [`GET ${vwapPath(HIGHER)}`]: json(dayOf(AT_HIGHER)),
    })
    await waitFor(() => expect(drawnValues()).toHaveLength(4))
    act(() => chartOf(ATM_CHART).point({ point: { x: 0, y: 30 }, time: chartTime(at(60)), sourceEvent: {} }))
    expect(legend()).toHaveTextContent('strike 25,000')
    expect(legend()).toHaveTextContent(`VWAP ${priceText((AT_HIGHER[120] ?? 0) / 100)} at 25,050 now`)
    const slot = within(legend() as HTMLElement).getByText(/^VWAP .* at 25,050 now$/)
    expect(slot).toHaveAttribute('title', "The VWAP of the straddle at 25,050, the strike ATM at the replay's second")
  })

  it("names a refused read of the ATM strike's series", async () => {
    await atmWithVwap(120, {
      [`GET ${seriesPath('atm_straddle')}`]: json(atmSeries()),
      [`GET ${vwapPath(ATM)}`]: json(REFUSED, 500),
    })
    await waitFor(() => expect(legend()).toHaveTextContent('VWAP could not be read: the day could not be read'))
  })
})

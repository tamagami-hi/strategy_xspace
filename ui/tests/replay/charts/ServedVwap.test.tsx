import { waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { type Route, json } from '../../pages/admin/serve'
import { SPOT, drawn, pane, watched } from '../chartPage'
import { ATM, GRID, HIGHER, T0, state } from '../fixtures'
import { chartOf, resetCharts } from '../lightweightCharts'
import { DAY, dayOf, rising, seriesPath } from '../page'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const SERVED = rising(400, 0).map((second) => 30_000 + 7 * second)
const HIGHER_SERVED = rising(400, 0).map((second) => 50_000 + 11 * second)
const HUGE = 9_999_999_999
const STRADDLE = 'NIFTY 25,000 straddle'
const HIGHER_STRADDLE = 'NIFTY 25,050 straddle'
const CE_ID = 72
const LAST_OF_A_SECOND = 999
const VOLUME_PATH = `/api/v1/market/series?security_id=${CE_ID}&date=${DAY}&fields=volume&from_ts=${T0}&to_ts=${GRID.last_ts + LAST_OF_A_SECOND}`
const REFUSED = { error: { code: 'internal', message: 'the day could not be read' } }

function vwapPath(width: number, strike: number) {
  return `${seriesPath('straddle_vwap', strike)}&width_seconds=${width}`
}

function rupees(values: readonly (number | null)[], seconds: readonly number[]) {
  return seconds.map((second) => (values[second] ?? Number.NaN) / 100)
}

function drawnValues(label: string) {
  return (chartOf(label).line('VWAP')?.data() ?? []).map((datum) => datum.value)
}

function expectClose(found: readonly (number | undefined)[], expected: readonly number[]) {
  expect(found).toHaveLength(expected.length)
  expected.forEach((value, at) => expect(found[at]).toBeCloseTo(value, 9))
}

function legend(label: string) {
  return pane('1').getByText(label, { selector: 'strong' }).parentElement
}

async function straddleWithVwap(seconds: number, routes: Record<string, Route>) {
  const watching = await watched(routes)
  watching.send(['state', state(seconds)])
  await drawn(SPOT)
  await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), 'straddle')
  await drawn(STRADDLE)
  await userEvent.click(pane('1').getByRole('button', { name: /^Indicators/ }))
  await userEvent.click(within(pane('1').getByRole('group', { name: 'Indicators shown' })).getByRole('checkbox', { name: 'VWAP' }))
  return watching
}

describe("a straddle's served VWAP", () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('draws only what the clock has reached after a seek back', async () => {
    const { send } = await straddleWithVwap(290, { [`GET ${vwapPath(60, ATM)}`]: json(dayOf(SERVED)) })
    await waitFor(() => expect(drawnValues(STRADDLE)).toHaveLength(5))
    send(['state', state(130)])
    await waitFor(() => expect(drawnValues(STRADDLE)).toHaveLength(3))
    expectClose(drawnValues(STRADDLE), rupees(SERVED, [60, 120, 130]))
  })

  it('never draws a large value served after the clock', async () => {
    const served = SERVED.map((value, second) => (second > 295 ? HUGE : value))
    const { send } = await straddleWithVwap(290, { [`GET ${vwapPath(60, ATM)}`]: json(dayOf(served)) })
    await waitFor(() => expect(drawnValues(STRADDLE)).toHaveLength(5))
    expectClose(drawnValues(STRADDLE), rupees(served, [60, 120, 180, 240, 290]))
    send(['state', state(295)])
    await waitFor(() => expect(drawnValues(STRADDLE).at(-1)).toBeCloseTo((served[295] ?? 0) / 100, 9))
    expect(Math.max(...drawnValues(STRADDLE).map((value) => value ?? 0))).toBeLessThan(HUGE / 100)
    expect(legend(STRADDLE)).not.toHaveTextContent('99,99,99,999')
  })

  it("draws nothing of the old strike's while the new strike's series is still read", async () => {
    let release = () => {}
    const pending = new Promise<Response>((done) => {
      release = () => done(Response.json(dayOf(HIGHER_SERVED)))
    })
    await straddleWithVwap(290, {
      [`GET ${vwapPath(60, ATM)}`]: json(dayOf(SERVED)),
      [`GET ${vwapPath(60, HIGHER)}`]: (() => pending) as unknown as Route,
    })
    await waitFor(() => expect(drawnValues(STRADDLE)).toHaveLength(5))
    await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Strike' }), String(HIGHER))
    await drawn(HIGHER_STRADDLE)
    expect(drawnValues(HIGHER_STRADDLE).filter((value) => value !== undefined)).toEqual([])
    expect(legend(HIGHER_STRADDLE)).not.toHaveTextContent(/VWAP \d/)
    release()
    await waitFor(() => expect(drawnValues(HIGHER_STRADDLE)).toHaveLength(5))
    expectClose(drawnValues(HIGHER_STRADDLE), rupees(HIGHER_SERVED, [60, 120, 180, 240, 290]))
  })

  it('names a refused read of the served series where the VWAP would show', async () => {
    await straddleWithVwap(290, { [`GET ${vwapPath(60, ATM)}`]: json(REFUSED, 500) })
    await waitFor(() => expect(legend(STRADDLE)).toHaveTextContent('VWAP could not be read: the day could not be read'))
    expect(drawnValues(STRADDLE).filter((value) => value !== undefined)).toEqual([])
  })

  it("names a refused read of a leg's volume where the VWAP would show", async () => {
    const watching = await watched({
      [`GET ${seriesPath('ce', ATM)}`]: json({ ...dayOf(rising(400, 10_000)), security_id: CE_ID }),
      [`GET ${VOLUME_PATH}`]: json(REFUSED, 500),
    })
    watching.send(['state', state(290)])
    await drawn(SPOT)
    await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), 'ce')
    await drawn('NIFTY 25,000 CE')
    await userEvent.click(pane('1').getByRole('button', { name: /^Indicators/ }))
    await userEvent.click(within(pane('1').getByRole('group', { name: 'Indicators shown' })).getByRole('checkbox', { name: 'VWAP' }))
    await waitFor(() => expect(legend('NIFTY 25,000 CE')).toHaveTextContent('VWAP could not be read: the day could not be read'))
  })
})

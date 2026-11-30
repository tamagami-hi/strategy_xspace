import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../src/charts/chartTime'
import { json } from '../pages/admin/serve'
import { ATM, CE, HIGHER, at, fill, position, state, stubFrames } from './fixtures'
import { chartOf, resetCharts, shownCharts } from './lightweightCharts'
import { PATH, controls, dayOf, replayRoutes, rising, sender, seriesPath, seriesRead, watch, watchWithTheStraddle } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())
const SPOT = 'NIFTY spot'
const FOUR = {
  [`GET ${seriesPath('vix')}`]: json(dayOf(rising(400, 1_400))),
  [`GET ${seriesPath('atm_straddle')}`]: json({ ...dayOf(rising(400, 20_000)), strike: Array.from({ length: 400 }, () => ATM) }),
  [`GET ${seriesPath('straddle', ATM)}`]: json(dayOf(rising(400, 21_000))),
  [`GET ${seriesPath('ce', ATM)}`]: json(dayOf(rising(400, 10_000))),
  [`GET ${seriesPath('ce', HIGHER)}`]: json(dayOf(rising(400, 8_000))),
  [`GET ${seriesPath('pe', ATM)}`]: json(dayOf(rising(400, 11_000))),
  [`GET ${seriesPath('pe', HIGHER)}`]: json(dayOf(rising(400, 11_000))),
}
function pane(name: string) {
  return within(screen.getByRole('region', { name: `Chart ${name}` }))
}
async function layout(name: string) {
  await userEvent.click(within(screen.getByRole('group', { name: 'Charts shown' })).getByRole('button', { name }))
}
async function drawn(label: string) {
  await waitFor(() => expect(chartOf(label).data()).not.toEqual([]))
  return chartOf(label)
}
async function watched(routes: Record<string, () => Response> = FOUR as never) {
  const frames = stubFrames()
  const { sent, stream, view } = await watch(PATH, replayRoutes(routes as never))
  return { sent, view, send: sender(stream, frames) }
}
async function watchedWithTheStraddle(more = {}) {
  const frames = stubFrames()
  const { sent, stream } = await watchWithTheStraddle({ ...FOUR, ...more })
  return { sent, send: sender(stream, frames) }
}
describe('the edges of a replay', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })
  it('offers other strikes of the CE though a leg sits at the ATM', async () => {
    const { send } = await watchedWithTheStraddle()
    send(['state', state(130, { positions: [position()] })])
    await screen.findByRole('option', { name: '\u25bc Sell \u00b7 Leg 1: NIFTY 25,000 CE' })
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'ce')
    expect(screen.getByLabelText('Strike')).toBeInTheDocument()
  })
  it('leaves the search for a pressed position', async () => {
    const { send } = await watchedWithTheStraddle()
    send(['state', state(130, { positions: [position()] })])
    await screen.findByRole('option', { name: '\u25bc Sell \u00b7 Leg 1: NIFTY 25,000 CE' })
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'security')
    await userEvent.click(screen.getByRole('button', { name: /65 NIFTY 25,000 CE/ }))
    await drawn('NIFTY 25,000 CE')
    expect(screen.getByLabelText<HTMLSelectElement>('Chart of').selectedOptions[0]).toHaveTextContent('CE at a strike')
  })
  it('names no strike the replay has not reached', async () => {
    const strike = Array.from({ length: 400 }, (_, second) => (second <= 130 ? ATM : HIGHER))
    const { send } = await watched({ ...FOUR, [`GET ${seriesPath('atm_straddle')}`]: json({ ...dayOf(rising(400, 20_000)), strike }) } as never)
    send(['state', state(125, { playing: false })])
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'atm_straddle')
    await drawn('NIFTY ATM straddle')
    expect(screen.getByText(/^strike/)).toHaveTextContent('strike 25,000')
  })
  it('leaves no line of the last source under the name of one that failed', async () => {
    const { send } = await watched({ ...FOUR, [`GET ${seriesPath('vix')}`]: json({ error: { code: 'internal', message: 'failed' } }, 500) } as never)
    send(['state', state(130)])
    await drawn(SPOT)
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'vix')
    expect(await screen.findByRole('alert')).toHaveTextContent('failed')
    expect(chartOf('India VIX').data()).toEqual([])
  })
  it('keeps the looks of panes not shown', async () => {
    await watched()
    await layout('Four charts')
    await userEvent.selectOptions(pane('3').getByLabelText('Timeframe'), '300')
    await layout('One chart')
    await userEvent.click(pane('1').getByRole('button', { name: '5s' }))
    await layout('Four charts')
    expect(pane('3').getByLabelText('Timeframe')).toHaveValue('300')
  })
  it('moves one second for each press of the arrow', async () => {
    const { sent, send } = await watched()
    send(['state', state(100, { playing: false })])
    for (const _ of [1, 2, 3]) {
      fireEvent.keyDown(document.body, { key: 'ArrowRight' })
      await act(async () => new Promise((done) => setTimeout(done, 20)))
    }
    await waitFor(() => expect(controls(sent).length).toBeGreaterThan(2))
    expect(controls(sent).at(-1)).toEqual({ action: 'seek', ts: at(103) })
  })
  it('moves one second for each press at once', async () => {
    const { sent, send } = await watched()
    send(['state', state(100, { playing: false })])
    for (const _ of [1, 2, 3]) {
      fireEvent.keyDown(document.body, { key: 'ArrowRight' })
    }
    await waitFor(() => expect(controls(sent).length).toBeGreaterThan(1))
    await act(async () => new Promise((done) => setTimeout(done, 50)))
    expect(controls(sent).at(-1)).toEqual({ action: 'seek', ts: at(103) })
  })
  it('reads only four series when four charts were kept', async () => {
    localStorage.setItem('strategyspace.replay.charts', JSON.stringify({ layout: 'four', looks: [] }))
    const { sent, send } = await watched()
    send(['state', state(0, { spot_paise: 2_504_500, playing: false })])
    send(['state', state(130, { spot_paise: 2_504_500 })])
    await drawn('NIFTY 25,050 PE')
    expect(seriesRead(sent)).toHaveLength(4)
  })
  it('keeps the strikes it began with through a second with no spot', async () => {
    const { send } = await watched()
    send(['state', state(130)])
    await layout('Four charts')
    await drawn('NIFTY 25,000 CE')
    send(['state', state(131, { spot_paise: null })])
    send(['state', state(132, { spot_paise: 2_504_500 })])
    expect(shownCharts().map((chart) => chart.box.getAttribute('aria-label'))).toContain('NIFTY 25,000 CE')
  })
  it('says an instrument that could not be read is unknown', async () => {
    const { send } = await watchedWithTheStraddle({ 'GET /api/v1/market/instruments/72': json({ error: { code: 'not_found', message: 'no' } }, 404) })
    send(['fill', fill(60)], ['state', state(130, { positions: [position()] })])
    await act(async () => new Promise((done) => setTimeout(done, 50)))
    expect(screen.getByRole('list', { name: 'Open positions' })).toHaveTextContent('unknown')
  })
  it('marks a fill on the point of a minute line that holds its second', async () => {
    const { send } = await watchedWithTheStraddle()
    send(['fill', fill(90)], ['state', state(190)])
    await drawn(SPOT)
    await userEvent.click(pane('1').getByRole('button', { name: 'Line' }))
    const line = await drawn(SPOT)
    expect(line.marks().map((mark) => mark.time)).toEqual([chartTime(at(60))])
  })
  it('crosses no chart that shows nothing', async () => {
    const { send } = await watched()
    send(['state', state(130)])
    await layout('Two charts side by side')
    const straddle = await drawn('NIFTY ATM straddle')
    await userEvent.selectOptions(pane('1').getByLabelText('Timeframe'), '1')
    send(['state', state(0, { playing: false })])
    expect(straddle.data()).toEqual([])
    straddle.setCrosshairPosition.mockClear()
    const spot = chartOf(SPOT)
    act(() => spot.point({ point: { x: 0, y: 1 }, time: chartTime(at(0)), sourceEvent: {} }))
    expect(straddle.setCrosshairPosition).not.toHaveBeenCalled()
  })
  it('names no strike as ATM while the spot is unknown', async () => {
    const { send } = await watched()
    send(['state', state(130, { spot_paise: null })])
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'ce')
    expect(screen.queryByRole('option', { name: /ATM$/ })).not.toBeInTheDocument()
  })
  it('a kept bad look does not move the looks after it', async () => {
    localStorage.setItem('strategyspace.replay.charts', JSON.stringify({ layout: 'columns', looks: [{ width: 7 }, { width: 300, style: 'line' }] }))
    await watched()
    expect(pane('2').getByLabelText('Timeframe')).toHaveValue('300')
  })
  it('redraws when the spot is chosen as a security of the same name', async () => {
    const idx = { ...CE, security_id: 1, key: 'IDX:NSE:NIFTY', kind: 'IDX', expiry: null, strike_paise: null, option_type: null }
    const { send } = await watched({
      ...FOUR,
      'GET /api/v1/market/instruments?q=NIFTY&date=2026-10-29&limit=20': json({ items: [idx], next_cursor: null, total: 1 }),
      'GET /api/v1/market/series?security_id=1&date=2026-10-29&fields=spot_price&from_ts=1793245500000&to_ts=1793268000999': json({ rows: [1, 2, 3, 4, 5].map((s) => ({ ts: at(s * 20), spot_price: 2_400_000 })), gaps: [] }),
    } as never)
    send(['state', state(130)])
    await drawn(SPOT)
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'security')
    await userEvent.type(screen.getByLabelText('Find a security'), 'NIFTY')
    await waitFor(() => expect(within(screen.getByLabelText('Security')).getAllByRole('option')).toHaveLength(2))
    await userEvent.selectOptions(screen.getByLabelText('Security'), '1')
    await act(async () => new Promise((done) => setTimeout(done, 50)))
    expect(chartOf(SPOT).data().map((each) => each.close)).toEqual([24_000, 24_000])
  })
})

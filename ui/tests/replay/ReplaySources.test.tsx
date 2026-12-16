import { act, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../src/charts/chartTime'
import { json } from '../pages/admin/serve'
import { SPOT, drawn, pane, watched, watchedWithTheStraddle } from './chartPage'
import { ATM, FUTURE, GRID, HIGHER, PE, T0, at, fill, position, state, trade } from './fixtures'
import { chartOf, resetCharts, shownCharts } from './lightweightCharts'
import { CATALOGUE, DAY, OPTIONS, controls, futuresPath, replayRoutes, seriesPath, seriesRead, watch } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const SEARCHED = `/api/v1/market/instruments?underlying=NIFTY&date=${DAY}&q=NIFTY%20fut&limit=20`
const LAST_OF_A_SECOND = 999
const FUTURE_KEY = encodeURIComponent(FUTURE.key)
const FUTURE_SERIES = `/api/v1/market/series?key=${FUTURE_KEY}&date=${DAY}&fields=ltp&from_ts=${T0}&to_ts=${GRID.last_ts + LAST_OF_A_SECOND}`
const TO_THE_LAST_SECONDS_START = `/api/v1/market/series?key=${FUTURE_KEY}&date=${DAY}&fields=ltp&from_ts=${T0}&to_ts=${GRID.last_ts}`

describe('what a chart is of', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('asks for the CE at the ATM strike first, then at the strike chosen, reading each once', async () => {
    const { sent, send } = await watched()
    send(['state', state(130)])
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'ce')
    expect((await drawn('NIFTY 25,000 CE')).data().at(-1)?.close).toBe(101.3)
    await userEvent.selectOptions(screen.getByLabelText('Strike'), String(HIGHER))
    expect((await drawn('NIFTY 25,050 CE')).data().at(-1)?.close).toBe(81.3)
    await userEvent.selectOptions(screen.getByLabelText('Strike'), String(ATM))
    await drawn('NIFTY 25,000 CE')
    expect(seriesRead(sent)).toEqual([seriesPath('spot'), seriesPath('ce', ATM), seriesPath('ce', HIGHER)])
  })

  it('changes while the day plays without pausing it', async () => {
    const { sent, send } = await watched()
    send(['state', state(130)])
    await drawn(SPOT)
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'vix')
    await drawn('India VIX')
    await userEvent.click(pane('1').getByRole('button', { name: '5m' }))
    await userEvent.click(pane('1').getByRole('button', { name: 'Line' }))
    expect(controls(sent)).toEqual([])
  })

  it("draws a chosen security, revealing only what has happened", async () => {
    const rows = [
      { ts: at(0) + 437, ltp: 10_000 },
      { ts: at(1) + 12, ltp: 10_100 },
      { ts: at(2), ltp: 10_200 },
      { ts: at(3), ltp: 10_300 },
    ]
    const { sent, send } = await watched({
      [`GET ${SEARCHED}`]: json({ items: [FUTURE], next_cursor: null, total: 1 }),
      [`GET ${FUTURE_SERIES}`]: json({ rows, gaps: [] }),
    })
    send(['state', state(1)])
    await userEvent.click(pane('1').getByRole('button', { name: '1s' }))
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'security')
    expect(screen.getByLabelText('Underlying to search')).toHaveValue('NIFTY')
    await userEvent.type(screen.getByLabelText('Find a security'), 'NIFTY fut')
    await screen.findByRole('option', { name: 'NIFTY future 2026-11-24' })
    expect(screen.getByRole('option', { name: 'NIFTY future 2026-11-24' })).toHaveValue(FUTURE.key)
    await userEvent.selectOptions(screen.getByLabelText('Security'), FUTURE.key)
    const chart = await drawn('NIFTY future 2026-11-24')
    expect(chart.data().map((each) => each.value)).toEqual([100, 101])
    send(['state', state(2)])
    expect(chart.data().map((each) => each.value)).toEqual([100, 101, 102])
    expect(seriesRead(sent)).toEqual([seriesPath('spot'), FUTURE_SERIES])
  })

  it("draws a chosen security through the day's last second, its last frame stamped inside it", async () => {
    const rows = [
      { ts: at(1), ltp: 10_000 },
      { ts: at(2), ltp: 10_100 },
    ]
    const last = { ts: GRID.last_ts + 500, ltp: 10_900 }
    const { send } = await watched({
      [`GET ${SEARCHED}`]: json({ items: [FUTURE], next_cursor: null, total: 1 }),
      [`GET ${TO_THE_LAST_SECONDS_START}`]: json({ rows, gaps: [] }),
      [`GET ${FUTURE_SERIES}`]: json({ rows: [...rows, last], gaps: [] }),
    })
    send(['state', state((GRID.last_ts - T0) / 1000)])
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'security')
    await userEvent.type(screen.getByLabelText('Find a security'), 'NIFTY fut')
    await screen.findByRole('option', { name: 'NIFTY future 2026-11-24' })
    await userEvent.selectOptions(screen.getByLabelText('Security'), FUTURE.key)
    const chart = await drawn('NIFTY future 2026-11-24')
    await waitFor(() => expect(chart.data().at(-1)?.close).toBe(109))
  })

  it('shows the chart of a position that is pressed, and of one closed', async () => {
    const { send } = await watchedWithTheStraddle()
    send(['state', state(130, { positions: [position()], closed: [trade({ leg: 1, key: PE.key })] })])
    await userEvent.click(await screen.findByRole('button', { name: /65 NIFTY 25,000 CE/ }))
    await drawn('NIFTY 25,000 CE')
    expect(screen.getByLabelText<HTMLSelectElement>('Chart of').selectedOptions[0]).toHaveTextContent('CE at a strike')
    expect(screen.getByLabelText('Strike')).toHaveValue(String(ATM))
    await userEvent.click(screen.getByRole('button', { name: /65 NIFTY 25,000 PE/ }))
    await drawn('NIFTY 25,000 PE')
    expect(shownCharts()).toHaveLength(1)
  })

  it('asks a stock day for its stock futures, as an index day asks for its index futures', async () => {
    const stockFuture = { ...FUTURE, key: 'SFUT:NFO:RELIANCE:2026-11-24', kind: 'SFUT' as const, underlying: 'RELIANCE' }
    const [nifty] = CATALOGUE.underlyings
    const stocks = { ...CATALOGUE, underlyings: [{ ...nifty, name: 'RELIANCE', kind: 'stock' as const, instruments: [{ ...OPTIONS, instrument: 'equity' as const, source: 'STOCKS' }] }] }
    const stockDay = { date: DAY, in_store: true, seconds: 22_460, expiry: null, schema_version: null, axis_trusted: true }
    const { sent } = await watch(
      `/replay?date=${DAY}&underlying=RELIANCE`,
      replayRoutes({
        'GET /api/v1/market/underlyings': json(stocks),
        'GET /api/v1/market/days?source=stocks': json({ days: [stockDay] }),
        [`GET ${futuresPath('RELIANCE', DAY, 'SFUT')}`]: json({ items: [stockFuture], next_cursor: null, total: 1 }),
        'POST /api/v1/replays': json({ replay_id: 'r1', grid: GRID, chain: null }, 201),
      }),
    )
    await screen.findByRole('option', { name: 'RELIANCE future 2026-11-24' })
    const futures = sent.filter((each) => each.path.includes('&kind=')).map((each) => each.path)
    expect(futures).toEqual([futuresPath('RELIANCE', DAY, 'SFUT')])
    expect(screen.getByRole('option', { name: 'RELIANCE future 2026-11-24' })).toHaveValue(`future ${stockFuture.key}`)
  })

  it("draws a strategy's leg from the list, whether it is open or closed", async () => {
    const { send } = await watchedWithTheStraddle()
    send(['state', state(130, { positions: [position()], closed: [trade({ leg: 1, key: PE.key })] })])
    await screen.findByRole('option', { name: '\u25bc Sell \u00b7 Leg 1: NIFTY 25,000 CE' })
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), '\u25bc Sell \u00b7 Leg 2: NIFTY 25,000 PE')
    await drawn('NIFTY 25,000 PE')
  })
})

describe('fills on the charts', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
    document.documentElement.style.fontSize = '1rem'
  })

  afterEach(() => {
    document.documentElement.style.fontSize = ''
  })

  it('are marked on the bar that holds them, on the spot and on their own instrument only', async () => {
    const { send } = await watchedWithTheStraddle()
    send(
      ['fill', fill(60)],
      ['fill', fill(61, { leg: 1, key: PE.key, side: 'buy' })],
      ['state', state(130)],
    )
    const spot = await drawn(SPOT)
    const marks = () => chartOf(SPOT).marks().map(({ time, shape, position: where }) => [time, shape, where])
    await waitFor(() => expect(marks()).toHaveLength(2))
    expect(marks()).toEqual([
      [chartTime(at(0)), 'arrowDown', 'aboveBar'],
      [chartTime(at(60)), 'arrowUp', 'belowBar'],
    ])
    expect(spot.marks().every((mark) => mark.text === undefined)).toBe(true)
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'ce')
    await drawn('NIFTY 25,000 CE')
    await waitFor(() => expect(chartOf('NIFTY 25,000 CE').marks().map((mark) => mark.shape)).toEqual(['arrowDown']))
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'straddle')
    await drawn('NIFTY 25,000 straddle')
    expect(chartOf('NIFTY 25,000 straddle').marks()).toHaveLength(2)
    await userEvent.selectOptions(screen.getByLabelText('Strike'), String(HIGHER))
    expect(chartOf('NIFTY 25,050 straddle').marks()).toEqual([])
  })

  it('are listed when the pointer is at their mark, and not away from it', async () => {
    const { send } = await watchedWithTheStraddle()
    send(['fill', fill(90)], ['fill', fill(95, { leg: 1, key: PE.key, reason: 're_entry' })], ['state', state(190)])
    const chart = await drawn(SPOT)
    const [, bar] = chart.data()
    const x = chart.scale.timeToCoordinate(bar.time) ?? 0
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument()
    act(() => chart.point({ point: { x, y: 30 }, time: bar.time, sourceEvent: {} }))
    expect([...screen.getByRole('tooltip').children].map((line) => line.textContent)).toEqual([
      '09:16:30 sold 65 at ₹101.70, leg 1, entry',
      '09:16:35 sold 65 at ₹101.70, leg 2, re-entry',
    ])
    act(() => chart.point({ point: { x: x + 400, y: 30 }, time: bar.time, sourceEvent: {} }))
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument()
    act(() => chart.point({}))
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument()
  })

  it("draw an open position's average price on its own instrument's chart, until it closes", async () => {
    const { send } = await watchedWithTheStraddle()
    send(['state', state(130, { positions: [position(), position({ leg: 1, key: PE.key, qty: 65, avg_paise: 11_050 })] })])
    await drawn(SPOT)
    expect(chartOf(SPOT).lines()).toEqual([])
    await screen.findByRole('option', { name: '\u25b2 Buy \u00b7 Leg 2: NIFTY 25,000 PE' })
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), '\u25bc Sell \u00b7 Leg 1: NIFTY 25,000 CE')
    expect(chartOf('NIFTY 25,000 CE').lines()).toMatchObject([{ price: 101.7, title: 'leg 1 sold' }])
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), '\u25b2 Buy \u00b7 Leg 2: NIFTY 25,000 PE')
    expect(chartOf('NIFTY 25,000 PE').lines()).toMatchObject([{ price: 110.5, title: 'leg 2 bought' }])
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'straddle')
    expect(chartOf('NIFTY 25,000 straddle').lines()).toEqual([])
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), '\u25bc Sell \u00b7 Leg 1: NIFTY 25,000 CE')
    send(['state', state(131, { closed: [trade()] })])
    expect(chartOf('NIFTY 25,000 CE').lines()).toEqual([])
  })

  it('draw no average price that is unknown', async () => {
    const { send } = await watchedWithTheStraddle()
    send(['state', state(130, { positions: [position({ avg_paise: null })] })])
    await screen.findByRole('option', { name: '\u25bc Sell \u00b7 Leg 1: NIFTY 25,000 CE' })
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), '\u25bc Sell \u00b7 Leg 1: NIFTY 25,000 CE')
    expect(chartOf('NIFTY 25,000 CE').lines()).toEqual([])
  })
})

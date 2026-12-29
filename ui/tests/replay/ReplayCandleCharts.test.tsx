import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../src/charts/chartTime'
import { type Route, type Sent, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { drawn, layout, pane } from './chartPage'
import { ATM, HIGHER, SECOND, T0, at, state, stubFrames } from './fixtures'
import { chartOf, resetCharts } from './lightweightCharts'
import { controls, pressWatch, replayRoutes, sender, seriesPath, streamOf } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const OLD = '2019-03-28'
const MINUTE = 60
const STRIKES = [ATM, HIGHER]
const GRID = { first_ts: at(MINUTE), last_ts: at(375 * MINUTE), seconds: 375, gaps: [], step_seconds: MINUTE }
const FILES = { files: [`1MIN/CHAIN/NSE/NIFTY/2019/${OLD}.bin.zst`], refused_frames: {}, no_chain: null }
const NO_CHAIN = 'no chain file for this day'

function candleAnswer(count: number, from: number) {
  const after = Array.from({ length: count }, (_, minute) => (minute + 1) * MINUTE)
  return {
    from_ts: T0,
    after,
    value: after.map((_, minute) => from + minute * 100),
    open: after.map((_, minute) => from + minute * 100 - 50),
    high: after.map((_, minute) => from + minute * 100 + 400),
    low: after.map((_, minute) => from + minute * 100 - 500),
    volume: after.map((_, minute) => 1_000 + minute),
    oi: after.map(() => null),
    symbol: null,
    source: 'candles',
    step_seconds: MINUTE,
  }
}

function candleDays(chain: boolean) {
  return {
    source: 'index:NIFTY',
    timeframe: '1MIN',
    step_seconds: MINUTE,
    days: [{ date: OLD, spot: true, chain, vix: true }],
    skipped: { partial: 0, misnamed: 0, wrong_year: 0 },
    unreadable: [],
    reason: null,
  }
}

function candleRoutes(chain: boolean, overrides: Record<string, Route> = {}) {
  const opened = {
    replay_id: 'r1',
    source: 'candles',
    grid: GRID,
    chain: chain ? { expiry: OLD, strikes: STRIKES } : null,
    candles: { ...FILES, no_chain: chain ? null : NO_CHAIN },
  }
  return replayRoutes({
    'GET /api/v1/market/candle-days?source=index:NIFTY': json(candleDays(chain)),
    'POST /api/v1/replays': json(opened, 201),
    [`GET ${seriesPath('spot')}`]: json(candleAnswer(375, 2_500_000)),
    [`GET ${seriesPath('vix')}`]: json(candleAnswer(375, 1_400)),
    [`GET ${seriesPath('atm_straddle')}`]: json({ ...candleAnswer(375, 20_000), strike: Array.from({ length: 375 }, () => ATM) }),
    ...overrides,
  })
}

async function watchCandles(chain = true, overrides: Record<string, Route> = {}) {
  const frames = stubFrames()
  const rendered = renderAt(`/replay?date=${OLD}&underlying=NIFTY`, candleRoutes(chain, overrides))
  await screen.findByRole('option', { name: new RegExp(`^${OLD}`) })
  await pressWatch()
  await screen.findByRole('timer', { name: 'Replay clock' })
  return { ...rendered, send: sender(streamOf(), frames) }
}

function reads(sent: Sent[], part: string) {
  return sent.filter((each) => each.method === 'GET' && each.path.includes(part)).map((each) => each.path)
}

describe('a candle day on the charts', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it("draws the answer's own one-minute candles, each only once the clock reaches its close", async () => {
    const { send } = await watchCandles()
    send(['state', state(119)])
    const chart = await drawn('NIFTY spot')
    expect(chart.data()).toEqual([{ time: chartTime(at(0)), open: 24_999.5, high: 25_004, low: 24_995, close: 25_000 }])
    send(['state', state(120)])
    await waitFor(() => expect(chart.data()).toHaveLength(2))
    expect(chart.data()[1]).toEqual({ time: chartTime(at(MINUTE)), open: 25_000.5, high: 25_005, low: 24_996, close: 25_001 })
  })

  it('merges minutes into wider bars and says so, with the finer widths off', async () => {
    const { send } = await watchCandles()
    send(['state', state(5 * MINUTE)])
    await drawn('NIFTY spot')
    const widths = within(pane('1').getByRole('group', { name: 'Timeframe' }))
    for (const name of ['1s', '5s', '15s']) {
      expect(widths.getByRole('button', { name })).toBeDisabled()
      expect(widths.getByRole('button', { name })).toHaveAttribute('title', expect.stringMatching(/one-minute candles/))
    }
    expect(widths.getByRole('button', { name: '5m' })).toHaveAttribute('title', '5 minutes, merged from one-minute candles')
    await userEvent.click(widths.getByRole('button', { name: '5m' }))
    await waitFor(() => expect(chartOf('NIFTY spot').data()).toHaveLength(1))
    expect(chartOf('NIFTY spot').data()[0]).toMatchObject({ open: 24_999.5, high: 25_008, low: 24_995, close: 25_004 })
    const legend = pane('1').getByText('NIFTY spot', { selector: 'strong' }).parentElement
    expect(legend).toHaveTextContent('merged from 5 minute candles')
    expect(legend).toHaveTextContent('Vol 5,010')
  })

  it('steps a minute, keeps the speeds, and slides by minutes', async () => {
    const { sent } = await watchCandles()
    const transport = within(screen.getByRole('region', { name: 'Controls' }))
    await userEvent.click(transport.getByRole('button', { name: 'Step one minute' }))
    expect(controls(sent).at(-1)).toEqual({ action: 'step', seconds: MINUTE })
    expect(transport.queryByRole('button', { name: 'Step one second' })).not.toBeInTheDocument()
    expect(within(transport.getByRole('group', { name: 'Speed' })).getAllByRole('button').map((each) => each.textContent)).toEqual([
      '1x',
      '2x',
      '5x',
      '10x',
      '30x',
      '60x',
    ])
    expect(transport.getByRole('slider', { name: 'Seek' })).toHaveAttribute('step', String(MINUTE * SECOND))
    expect(transport.getByText(/375 minutes of candles, 0 gaps/)).toBeInTheDocument()
  })

  it('moves a minute on the arrow keys, and five with Shift', async () => {
    const { sent, send } = await watchCandles()
    send(['state', state(2 * MINUTE, { playing: false })])
    await userEvent.keyboard('{ArrowRight}')
    await waitFor(() => expect(controls(sent).at(-1)).toEqual({ action: 'seek', ts: at(3 * MINUTE) }))
    await userEvent.keyboard('{Shift>}{ArrowRight}{/Shift}')
    await waitFor(() => expect(controls(sent).at(-1)).toEqual({ action: 'seek', ts: at(8 * MINUTE) }))
    expect(screen.getByText(/move a minute, with/)).toHaveTextContent('Shift five minutes')
  })

  it('offers IV worked from minutes, says the index has no volume for VWAP, and no futures or other security, reading none of them', async () => {
    const { sent, send } = await watchCandles()
    send(['state', state(MINUTE)])
    await drawn('NIFTY spot')
    const picker = pane('1').getByLabelText('Chart of')
    expect(within(picker).getByRole('group', { name: 'Implied volatility, worked from minutes' })).toBeInTheDocument()
    expect(within(picker).getByRole('option', { name: 'no future on a candle day' })).toBeDisabled()
    expect(within(picker).getByRole('option', { name: 'Another security, not on a candle day' })).toBeDisabled()
    await userEvent.click(pane('1').getByRole('button', { name: 'Indicators' }))
    const menu = within(pane('1').getByRole('group', { name: 'Indicators shown' }))
    expect(menu.getByRole('checkbox', { name: /VWAP/ })).toBeDisabled()
    expect(menu.getByText(/VWAP needs traded volume, and an index/)).toBeInTheDocument()
    expect(reads(sent, 'kind=FUT')).toEqual([])
    expect(reads(sent, '/market/series')).toEqual([])
  })

  it("draws a CE's VWAP from its own minute volumes, the first minute weighing nothing, worked by hand, titled as worked from minutes and reading no market series", async () => {
    const { sent, send } = await watchCandles(true, { [`GET ${seriesPath('ce', ATM)}`]: json(candleAnswer(375, 10_000)) })
    send(['state', state(3 * MINUTE)])
    await drawn('NIFTY spot')
    await userEvent.selectOptions(pane('1').getByLabelText('Chart of'), 'ce')
    await drawn('NIFTY 25,000 CE')
    await userEvent.click(pane('1').getByRole('button', { name: 'Indicators' }))
    await userEvent.click(within(pane('1').getByRole('group', { name: 'Indicators shown' })).getByRole('checkbox', { name: 'VWAP' }))
    await waitFor(() => expect(chartOf('NIFTY 25,000 CE').line('VWAP')?.data()).toHaveLength(3))
    const found = (chartOf('NIFTY 25,000 CE').line('VWAP')?.data() ?? []).map((datum) => datum.value)
    expect(found[0]).toBeUndefined()
    expect(found[1]).toBeCloseTo(101, 9)
    expect(found[2]).toBeCloseTo((101 * 1_001 + 102 * 1_002) / 2_003, 9)
    const legend = pane('1').getByText('NIFTY 25,000 CE', { selector: 'strong' }).parentElement
    expect(legend?.querySelector('[data-vwap]')).toHaveAttribute('title', expect.stringMatching(/worked from minute bars/))
    expect(reads(sent, '/market/series')).toEqual([])
  })

  it('shows the chain from the candles, its bid and ask a dash and its IV and delta named our own', async () => {
    const chain = {
      ts: at(MINUTE),
      spot_paise: 2_500_000,
      vix_x100: 1_400,
      expiry: OLD,
      forward_paise: 2_501_000,
      risk_free_rate_ppb: 55_000_000,
      source: 'candles',
      greeks_source: 'black76',
      step_seconds: MINUTE,
      strikes: [
        {
          strike_paise: ATM,
          ce: { key: null, ltp_paise: 10_000, bid_paise: null, ask_paise: null, oi: null, volume: 12, iv: 0.12, delta: 0.52, iv_other_side: false, greeks_unknown: null },
          pe: { key: null, ltp_paise: 9_000, bid_paise: null, ask_paise: null, oi: 400, volume: 3, iv: 0.13, delta: -0.48, iv_other_side: false, greeks_unknown: null },
        },
      ],
    }
    const { send } = await watchCandles(true, { [`GET /api/v1/replays/r1/chain?ts=${at(MINUTE)}`]: json(chain) })
    send(['state', state(MINUTE)])
    await userEvent.click(screen.getByRole('button', { name: 'Show the option chain' }))
    const table = await screen.findByRole('table', { name: 'Option chain' })
    expect(within(table).getAllByRole('columnheader', { name: 'IV, our own' })).toHaveLength(2)
    expect(within(table).getAllByRole('columnheader', { name: 'Delta, our own' })).toHaveLength(2)
    expect(within(table).getAllByRole('cell', { name: 'candles hold no bid or ask' })).toHaveLength(4)
    expect(within(table).getByText('12.00%')).toBeInTheDocument()
    expect(within(table).getByText('-0.48')).toBeInTheDocument()
    expect(within(table).getAllByText('unknown')).toHaveLength(1)
    expect(within(table).queryByText('no rate entered')).not.toBeInTheDocument()
  })
})

const NEAR = '2026-11-24'
const FUTURE_SERIES = `/api/v1/replays/r1/series?of=future&expiry=${NEAR}`

function withFutures(futures: { expiry: string; symbol: string }[], noFutures: string | null): Record<string, Route> {
  const candles = { ...FILES, futures, no_futures: noFutures }
  const opened = { replay_id: 'r1', source: 'candles', grid: GRID, chain: { expiry: OLD, strikes: STRIKES }, candles }
  return { 'POST /api/v1/replays': json(opened, 201), [`GET ${FUTURE_SERIES}`]: json(candleAnswer(375, 2_510_000)) }
}

describe("a candle day's futures on the charts", () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it("offers each future of the day's futures file and draws it from the replay's own minutes", async () => {
    const { sent, send } = await watchCandles(true, withFutures([{ expiry: NEAR, symbol: 'NSE:NIFTY26NOVFUT' }], null))
    send(['state', state(2 * MINUTE)])
    await drawn('NIFTY spot')
    const picker = pane('1').getByLabelText('Chart of')
    const offered = within(within(picker).getByRole('group', { name: 'Futures' })).getByRole('option', { name: `NIFTY future ${NEAR}` })
    expect(offered).toBeEnabled()
    await userEvent.selectOptions(picker, offered)
    const chart = await drawn(`NIFTY future ${NEAR}`)
    await waitFor(() => expect(chart.data()).toHaveLength(2))
    expect(chart.data()[0]).toEqual({ time: chartTime(at(0)), open: 25_099.5, high: 25_104, low: 25_095, close: 25_100 })
    expect(reads(sent, FUTURE_SERIES)).toEqual([FUTURE_SERIES])
    expect(reads(sent, '/market/series')).toEqual([])
  })

  it("draws a future's VWAP from its own minute volumes, the first minute weighing nothing, worked by hand", async () => {
    const { send } = await watchCandles(true, withFutures([{ expiry: NEAR, symbol: 'NSE:NIFTY26NOVFUT' }], null))
    send(['state', state(3 * MINUTE)])
    await drawn('NIFTY spot')
    await userEvent.selectOptions(pane('1').getByLabelText('Chart of'), `candle_future ${NEAR}`)
    await drawn(`NIFTY future ${NEAR}`)
    await userEvent.click(pane('1').getByRole('button', { name: 'Indicators' }))
    await userEvent.click(within(pane('1').getByRole('group', { name: 'Indicators shown' })).getByRole('checkbox', { name: 'VWAP' }))
    await waitFor(() => expect(chartOf(`NIFTY future ${NEAR}`).line('VWAP')?.data()).toHaveLength(3))
    const found = (chartOf(`NIFTY future ${NEAR}`).line('VWAP')?.data() ?? []).map((datum) => datum.value)
    expect(found[0]).toBeUndefined()
    expect(found[1]).toBeCloseTo(25_101, 9)
    expect(found[2]).toBeCloseTo((25_101 * 1_001 + 25_102 * 1_002) / 2_003, 9)
  })

  it('names why a day without a futures file has no future, offering none', async () => {
    const why = 'no futures file for this day: 1MIN/FUTURES/NSE/NIFTY/2019/2019-03-28.bin.zst'
    const { sent, send } = await watchCandles(true, withFutures([], why))
    send(['state', state(MINUTE)])
    await drawn('NIFTY spot')
    expect(within(pane('1').getByLabelText('Chart of')).getByRole('option', { name: why })).toBeDisabled()
    expect(reads(sent, 'of=future')).toEqual([])
  })
})

describe('a spot-only candle day', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('opens on the spot and India VIX, read from the replay, its chain choices saying there is no chain file', async () => {
    const { sent, send } = await watchCandles(false)
    await layout('Two charts side by side')
    send(['state', state(MINUTE)])
    await drawn('NIFTY spot')
    await drawn('India VIX')
    expect(reads(sent, '/series?of=vix')).toEqual([seriesPath('vix')])
    expect(reads(sent, '/market/series')).toEqual([])
    const picker = pane('1').getByLabelText('Chart of')
    expect(within(picker).getByRole('group', { name: `Straddle, ${NO_CHAIN}` })).toBeInTheDocument()
    expect(within(picker).getByRole('option', { name: 'ATM straddle' })).toBeDisabled()
    expect(within(picker).getByRole('option', { name: 'CE at a strike' })).toBeDisabled()
  })

  it('says on the chain panel that the day has no chain file, and reads no chain', async () => {
    const { sent } = await watchCandles(false)
    await userEvent.click(screen.getByRole('button', { name: 'Show the option chain' }))
    expect(await screen.findByText('No chain file for this day.')).toBeInTheDocument()
    expect(reads(sent, '/chain')).toEqual([])
  })
})

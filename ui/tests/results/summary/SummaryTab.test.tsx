import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { appQueryClient } from '../../../src/api/queryClient'
import { chartTime } from '../../../src/charts/chartTime'
import { json } from '../../pages/admin/serve'
import { renderAt } from '../../support/routed'
import { DAY, DETAIL, TRADE } from '../fixtures'
import { chart, resetCharts } from '../plotting'
import { RUN, runRoutes, tradesPage } from '../serveRun'
import { CAPITAL, RANGE, keyed, straddle } from './made'

vi.mock('lightweight-charts', async () => (await import('../plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../plotting')).fakeFigure())

const ANALYSIS = '/api/v1/analyses/an1'
const MONTHS = { '2026-01': -320_000, '2026-02': 910_500, '2026-03': null }
const WEEKS = { '2026-W02': -725_183, '2026-W03': 410_000 }
const NANO = 1_000_000_000
const START = Date.parse('2026-01-05T09:20:00+05:30')
const DAY_MS = 86_400_000

function row(key: string, trades: number, net: number, won: number) {
  return { key, trades, legs: trades * 4, gross_pnl_paise: net, net_pnl_paise: net, win_rate: won, wins: trades }
}

function position(id: number, date: string, net: number, dte: number) {
  return {
    position: id,
    underlying: 'NIFTY',
    entry_ts: 1_792_381_801_000,
    exit_ts: 1_792_403_101_000,
    entry_date: date,
    weekday: 'tue',
    dte,
    vix_entry_x100: 1400,
    exit_reasons: ['time_exit'],
    holding_seconds: 21_300,
    gross_pnl_paise: net,
    spread_slippage_paise: 0,
    charges_nano_paise: '0',
    pct_slippage_nano_paise: null,
    net_pnl_nano_paise: String(BigInt(net) * BigInt(NANO)),
    legs: [{ ...TRADE, trade_id: id, position: id }],
  }
}

function page(items: object[]) {
  return json({ view: 'base', items, next_cursor: null, total: 56, metrics: straddle() })
}

const FIRST = position(31, '2026-07-14', 3_282_228, 0)
const SECOND = position(12, '2026-03-10', 911_000, 0)
const LOST = position(1, '2026-01-05', -725_183, 1)
const UNPRICED = { ...position(3, '2026-01-12', 0, 1), net_pnl_nano_paise: null }
const EVERY = `GET ${RUN}/positions?adjustment=base&limit=500`
const BEST_TWO = `GET ${RUN}/positions?adjustment=base&sort=net_pnl&order=desc&limit=2`
const WORST_ONE = `GET ${RUN}/positions?adjustment=base&sort=net_pnl&order=asc&limit=1`
const FOUND = [
  ['Date', 'Traded on', 'Net profit'],
  ['14 July 2026', 'Expiry day', '₹32,822'],
  ['10 March 2026', 'Expiry day', '₹9,110'],
  ['5 January 2026', 'Day before expiry', '-₹7,252'],
]

const POINTS = Array.from({ length: 6 }, (_, at) => ({
  ts: START + at * DAY_MS,
  date: new Date(START + at * DAY_MS).toISOString().slice(0, 10),
  equity_paise: at * 100,
}))

function routes(extra = {}, made: Record<string, unknown> = {}) {
  return runRoutes({
    [`GET ${RUN}`]: json({ ...DETAIL, capital_paise: CAPITAL, date_from: RANGE.from, date_to: RANGE.to }),
    [`GET ${RUN}/metrics?adjustment=base`]: json({
      view: 'base',
      metrics: straddle({
        pnl_by_month: keyed(MONTHS),
        pnl_by_week: keyed(WEEKS),
        max_drawdown: { value: 1_231_711, n: 141, unit: 'paise', episode: { start: '2026-01-06', trough: '2026-01-07', recovery: '2026-01-08' } },
        ...made,
      }),
    }),
    [`GET ${RUN}/equity?adjustment=base`]: json({ view: 'base', resolution: 'downsampled', points: POINTS }),
    [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: json({
      by: 'dte',
      trades_counted: 'positions',
      dte_basis: 'calendar',
      rows: [row('0', 28, 3_920_000, 0.75), row('1', 28, 1_533_213, 17 / 28)],
    }),
    [EVERY]: page([LOST, position(2, '2026-01-06', 120_000, 0), UNPRICED, SECOND, FIRST]),
    [BEST_TWO]: page([FIRST, SECOND]),
    [WORST_ONE]: page([LOST]),
    ...extra,
  })
}

async function opened(extra = {}, made = {}) {
  const rendered = renderAt('/runs/r1', routes(extra, made), appQueryClient())
  return { ...rendered, panel: within(await screen.findByRole('tabpanel', { name: 'Summary' })) }
}

function readsOf(sent: { method: string; path: string }[], part: string) {
  return sent.filter(({ path }) => path.includes(part)).map(({ method, path }) => `${method} ${path}`)
}

function texts(table: HTMLElement) {
  return within(table)
    .getAllByRole('row')
    .map((each) => [...each.children].map((cell) => cell.textContent))
}

describe('the first page of a run, in plain words', () => {
  beforeEach(resetCharts)

  it('opens on one sentence and eight figures, with nothing about slippage or margin', async () => {
    const { panel } = await opened()
    const result = panel.getByRole('region', { name: 'The result' })
    expect(result).toHaveTextContent('It made ₹54,532 after all costs, which is 18.2% on ₹3,00,000 in 7 months.')
    const facts = within(panel.getByRole('group', { name: 'The result in figures' })).getAllByRole('group')
    expect(facts.map((each) => each.getAttribute('aria-label'))).toEqual([
      'Net profit',
      'Win rate',
      'Average win and loss',
      'Profit factor',
      'Biggest fall',
      'Sharpe ratio',
      'Calmar ratio',
      'Winning and losing runs',
    ])
    expect(facts[5]).toHaveTextContent('1.45')
    expect(facts[5]).not.toHaveTextContent('anywhere')
    for (const region of panel.getAllByRole('region')) {
      expect(region.getAttribute('aria-label') ?? '').not.toMatch(/margin|slippage/i)
      expect(region).not.toHaveTextContent(/margin|slippage/i)
    }
  })

  it("puts the full analysis's likely range beside the Sharpe ratio once that analysis is done", async () => {
    const suite = { analysis_id: 'an1', adjustment_id: null, kind: 'full', status: 'done' }
    const { panel, sent } = await opened({
      [`GET ${RUN}`]: json({ ...DETAIL, capital_paise: CAPITAL, analyses: [suite] }),
      [`GET ${ANALYSIS}`]: json({ id: 'an1', status: 'done', kind: 'full', figures: [], tables: [], parameters: {} }),
      [`GET ${ANALYSIS}/report`]: json({
        status: 'complete',
        failed: [],
        missing: {},
        items: { 'scorecard.sharpe': { value: 1.45, n: 141, ci: [-1.21, 3.94], method: 'block bootstrap', seed: '1', unit: 'ratio' } },
      }),
    })
    const sharpe = panel.getByRole('group', { name: 'Sharpe ratio' })
    await waitFor(() => expect(sharpe).toHaveTextContent('Could really be anywhere from -1.2 to 3.9'))
    expect(readsOf(sent, '/analyses/')).toEqual([`GET ${ANALYSIS}/report`])
  })

  it('draws each month and each week as a bar named by its dates, and says how many made money', async () => {
    const { panel } = await opened()
    const months = panel.getByRole('region', { name: 'Profit by month' })
    expect(months).toHaveTextContent('1 of 2 months made money, 1 month is unknown.')
    expect(within(months).getAllByRole('button').map((bar) => bar.getAttribute('aria-label'))).toEqual([
      'January 2026: -₹3,200. Open its trades',
      'February 2026: ₹9,105. Open its trades',
      'March 2026: unknown. Open its trades',
    ])
    const weeks = panel.getByRole('region', { name: 'Profit by week' })
    expect(weeks).toHaveTextContent('1 of 2 weeks made money. Each bar is one week, named by its Monday.')
    expect(within(weeks).getAllByRole('button').map((bar) => bar.textContent)).toEqual(['-₹7,2525 Jan', '₹4,10012 Jan'])
  })

  it('opens the trades of a bar that is pressed', async () => {
    const { panel, sent } = await opened({
      [`GET ${RUN}/trades?adjustment=base&date_from=2026-02-01&date_to=2026-02-28&limit=500`]: tradesPage('base', 1),
    })
    await userEvent.click(panel.getByRole('button', { name: /^February 2026/ }))
    const trades = await screen.findByRole('tabpanel', { name: 'Trades' })
    const chips = within(within(trades).getByRole('group', { name: 'Filters set' }))
    expect(chips.getByText('From 2026-02-01')).toBeInTheDocument()
    expect(chips.getByText('To 2026-02-28')).toBeInTheDocument()
    await waitFor(() => expect(sent.some((each) => JSON.stringify(each).includes('2026-02-28'))).toBe(true))
  })

  it('sets the expiry day against the day before, by whole trades, with both together', async () => {
    const { panel } = await opened()
    const table = await panel.findByRole('table', { name: 'Expiry day against the day before' })
    await waitFor(() => expect(within(table).getAllByRole('row')).toHaveLength(4))
    expect(texts(table)).toEqual([
      ['Traded on', 'Trades', 'Won', 'Average trade', 'Net profit'],
      ['Expiry day', '28', '75%', '₹1,400', '₹39,200'],
      ['Day before expiry', '28', '61%', '₹548', '₹15,332'],
      ['Both', '56', '68%', '₹974', '₹54,532'],
    ])
  })

  it('opens the trades of an expiry row and of a best trade that is pressed', async () => {
    const { panel } = await opened()
    await userEvent.click(await panel.findByRole('button', { name: 'Expiry day' }))
    const chips = async () =>
      within(within(await screen.findByRole('tabpanel', { name: 'Trades' })).getByRole('group', { name: 'Filters set' }))
    expect((await chips()).getByText('DTE 0')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('tab', { name: 'Summary' }))
    await userEvent.click(await screen.findByRole('button', { name: '14 July 2026' }))
    const dated = await chips()
    expect(dated.getByText('From 2026-07-14')).toBeInTheDocument()
    expect(dated.queryByText('DTE 0')).not.toBeInTheDocument()
  })

  it('leaves out the expiry table when no trade has an expiry', async () => {
    const { panel } = await opened({
      [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: json({ by: 'dte', rows: [row('unknown', 56, 1, 0.5)] }),
    })
    await panel.findByRole('table', { name: 'Best and worst trades' })
    await waitFor(() => expect(panel.queryByRole('region', { name: /expiry/i })).not.toBeInTheDocument())
  })

  it('names the two best trades and the worst one from the one list that the Trades tab reads', async () => {
    const { panel, sent } = await opened()
    const table = panel.getByRole('table', { name: 'Best and worst trades' })
    await waitFor(() => expect(texts(table)).toEqual(FOUND))
    await userEvent.click(screen.getByRole('tab', { name: 'Trades' }))
    await screen.findByRole('tabpanel', { name: 'Trades' })
    expect(readsOf(sent, '/positions?')).toEqual([EVERY])
  })

  it('asks for the three alone in a run with more trades than one list holds', async () => {
    const { panel, sent } = await opened({}, { trades: { value: 501, n: 501, unit: 'count' } })
    const table = panel.getByRole('table', { name: 'Best and worst trades' })
    await waitFor(() => expect(texts(table)).toEqual(FOUND))
    expect(readsOf(sent, '/positions?')).toEqual([BEST_TWO, WORST_ONE])
  })

  it('shades the biggest fall and its climb back behind the equity line', async () => {
    const { panel } = await opened()
    expect(panel.getByRole('region', { name: 'Profit so far, day by day' })).toHaveTextContent(
      'The shaded part is the biggest fall and the climb back.',
    )
    await waitFor(() =>
      expect(chart.shade.setData).toHaveBeenLastCalledWith(
        POINTS.slice(1, 4).map(({ ts }) => ({ time: chartTime(ts), value: 1 })),
      ),
    )
  })

  it('shades to the last day when the fall is not won back, and nothing when there was none', async () => {
    const days = POINTS.map(({ date }) => ({ ...DAY, date }))
    await opened(
      { [`GET ${RUN}/daily?adjustment=base`]: json({ view: 'base', days }) },
      { max_drawdown: { value: 5, n: 6, unit: 'paise', episode: { start: '2026-01-08', trough: '2026-01-09', recovery: null } } },
    )
    await waitFor(() => expect(chart.shade.setData.mock.lastCall?.[0]).toHaveLength(3))
  })
})

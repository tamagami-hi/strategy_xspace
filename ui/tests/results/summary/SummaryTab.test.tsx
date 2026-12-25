import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../../src/charts/chartTime'
import { json } from '../../pages/admin/serve'
import { DAY, DETAIL } from '../fixtures'
import { chart, resetCharts } from '../plotting'
import { RUN, tradesPage } from '../serveRun'
import { ANALYSIS } from '../suite'
import { CAPITAL } from './made'
import { BEST_TWO, EVERY, POINTS, WORST_ONE, opened, readsOf, row, texts } from './serveSummary'

vi.mock('lightweight-charts', async () => (await import('../plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../plotting')).fakeFigure())

const FOUND = [
  ['Date', 'Traded on', 'Net profit'],
  ['14 July 2026', 'Expiry day', '₹32,822'],
  ['10 March 2026', 'Expiry day', '₹9,110'],
  ['5 January 2026', 'Day before expiry', '-₹7,252'],
]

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

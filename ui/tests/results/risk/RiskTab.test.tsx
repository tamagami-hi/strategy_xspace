import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { json } from '../../pages/admin/serve'
import { renderAt } from '../../support/routed'
import { DAY } from '../fixtures'
import { resetCharts } from '../plotting'
import { RUN, runRoutes } from '../serveRun'
import { item, suiteRoutes } from '../suite'
import { straddle } from '../summary/made'

vi.mock('lightweight-charts', async () => (await import('../plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../plotting')).fakeFigure())

const FALLS = [
  { depth: 1_231_711, start: '2026-01-23', trough: '2026-02-24', recovery: '2026-03-23', trading_days: 38 },
  { depth: 800_000, start: '2026-06-02', trough: '2026-06-09', recovery: null, trading_days: 12 },
  { depth: 725_183, start: null, trough: '2026-01-05', recovery: '2026-01-19', trading_days: 11 },
]
const NETS = [500, -300, 0, -900, -100, -700, -200, null]
const DAYS = NETS.map((net, at) => ({
  ...DAY,
  date: `2026-01-${String(at + 5).padStart(2, '0')}`,
  net_pnl_paise: net === null ? null : net * 100,
  max_open_loss_paise: net === null ? null : net * 100 - 5_000,
}))
const ITEMS = {
  'bootstrap.net_pnl': item(5_453_213, { ci: [-900_000, 12_000_000] }),
  'scorecard.sharpe': item(1.4483, { ci: [-1.2, 3.9], unit: 'annualised' }),
  'scorecard.calmar': item(7.77, { unit: 'annualised', params: { reason: 'fewer than 11 days: 7' } }),
  'scorecard.max_drawdown': item(1_231_711),
  'montecarlo.days.max_drawdown': item(1_500_000, { ci: [700_000, 3_100_000] }),
  'montecarlo.days.final_pnl': item(5_300_000, { ci: [-500_000, 11_000_000] }),
  'montecarlo.days.loss_streak': item(3, { ci: [2, 6], unit: 'days' }),
  'montecarlo.days.ruin': item(0.02, { ci: [0.01, 0.03], unit: 'probability' }),
  'dependence.loss_after_loss': item(0.45, { unit: 'fraction' }),
  'dependence.loss_after_win': item(0.3, { unit: 'fraction' }),
}

async function opened(extra = {}, made = {}) {
  const shown = renderAt(
    '/runs/r1',
    runRoutes({
      [`GET ${RUN}/metrics?adjustment=base`]: json({
        view: 'base',
        metrics: straddle({
          drawdowns_top5: { value: FALLS, n: 141, unit: 'paise' },
          psr_0: { value: 0.823, n: 141, unit: 'ratio' },
          ...made,
        }),
      }),
      [`GET ${RUN}/daily?adjustment=base`]: json({ view: 'base', days: DAYS }),
      ...extra,
    }),
  )
  await userEvent.click(await screen.findByRole('tab', { name: 'Risk and confidence' }))
  return { ...shown, tab: within(await screen.findByRole('region', { name: 'Risk and confidence' })) }
}

function texts(table: HTMLElement) {
  return within(table)
    .getAllByRole('row')
    .map((each) => [...each.children].map((cell) => cell.textContent))
}

describe('how bad it can get, and how sure the figures are', () => {
  beforeEach(resetCharts)

  it('lists the deepest falls as a table with their dates, and says which one is not won back', async () => {
    const { tab } = await opened()
    expect(texts(tab.getByRole('table', { name: 'Five deepest falls' }))).toEqual([
      ['Fall', 'Began', 'Lowest on', 'Won back by', 'Trading days, start to end'],
      ['-₹12,317', '23 January 2026', '24 February 2026', '23 March 2026', '38'],
      ['-₹8,000', '2 June 2026', '9 June 2026', 'not yet', '12'],
      ['-₹7,252', 'the first day', '5 January 2026', '19 January 2026', '11'],
    ])
  })

  it('lists the worst five days, worst first, and never an unknown one', async () => {
    const { tab } = await opened()
    expect(texts(tab.getByRole('table', { name: 'Worst five days' })).map((row) => row.slice(0, 3))).toEqual([
      ['Worst five days', 'Net profit', 'Worst open loss that day'],
      ['8 January 2026', '-₹900', '-₹950'],
      ['10 January 2026', '-₹700', '-₹750'],
      ['6 January 2026', '-₹300', '-₹350'],
      ['11 January 2026', '-₹200', '-₹250'],
      ['9 January 2026', '-₹100', '-₹150'],
    ])
    expect(tab.getByText('1 day with no known profit is not in this list, and could be worse.')).toBeInTheDocument()
  })

  it('gives one likely range for each figure, how sure it is, and why when there is none', async () => {
    const { tab } = await opened(suiteRoutes({ items: ITEMS }))
    const table = await tab.findByRole('table', { name: 'Likely ranges' })
    expect(texts(table)).toEqual([
      ['Figure', 'This run', 'Likely range', 'How sure', 'Days counted'],
      ['Net profit', '₹54,532', '-₹9,000 to ₹1,20,000', '95%', '141'],
      ['Sharpe ratio', '1.45', '-1.20 to 3.90', '95%', '141'],
      ['Calmar ratio', '7.77', 'fewer than 11 days: 7', '', '141'],
      ['Biggest fall', '₹12,317', '₹7,000 to ₹31,000', '90%', '141'],
    ])
  })

  it("gives the run's own fall beside the simulated range, never the simulated middle case", async () => {
    const { 'scorecard.max_drawdown': _, ...bare } = ITEMS
    const { tab } = await opened(suiteRoutes({ items: bare }))
    const table = await tab.findByRole('table', { name: 'Likely ranges' })
    expect(texts(table).at(-1)).toEqual(['Biggest fall', '₹12,317', '₹7,000 to ₹31,000', '90%', '141'])
  })

  it("says how sure an older report's range of the fall is by the way it was made", async () => {
    const older = { 'bootstrap.max_drawdown': item(1_231_711, { ci: [700_000, 3_100_000] }) }
    const { tab } = await opened(suiteRoutes({ items: older }))
    const table = await tab.findByRole('table', { name: 'Likely ranges' })
    expect(texts(table).at(-1)).toEqual(['Biggest fall', '₹12,317', '₹7,000 to ₹31,000', '95%', '141'])
  })

  it.each([
    [0.996, 'over 99%'],
    [0.994, '99%'],
    [0.004, 'under 1%'],
    [0.006, '1%'],
  ])('never rounds a chance of %f to certain', async (chance, said) => {
    const { tab } = await opened({}, { psr_0: { value: chance, n: 141, unit: 'ratio' } })
    expect(tab.getByText(`The chance that its true Sharpe ratio is above zero is ${said}.`)).toBeInTheDocument()
  })

  it('says why a simulated figure has no value', async () => {
    const short = (extra: object) => item(null, { params: { reason: 'fewer than 11 days: 5' }, ...extra })
    const items = {
      'montecarlo.days.final_pnl': short({}),
      'montecarlo.days.max_drawdown': item(null, { error: 'over its memory limit' }),
      'montecarlo.days.loss_streak': item(null, { unit: 'days' }),
      'montecarlo.days.ruin': item(null, { unit: 'probability', needs: 'capital' }),
    }
    const { tab } = await opened(suiteRoutes({ items }))
    const card = within(await tab.findByRole('region', { name: 'What a bad stretch could look like' }))
    const said = (name: string) => within(card.getByRole('group', { name })).getAllByText(/./).slice(1).map((each) => each.textContent)
    expect(said('Net profit, the middle case')).toEqual(['unknown', 'fewer than 11 days: 5'])
    expect(said('Biggest fall, the middle case')).toEqual(['unknown', 'over its memory limit'])
    expect(said('Losing days in a row, the middle case')).toEqual(['unknown'])
    expect(said('Chance of losing all the capital')).toEqual(['needs capital'])
    const row = texts(await tab.findByRole('table', { name: 'Likely ranges' })).at(-1)
    expect(row?.slice(0, 3)).toEqual(['Biggest fall', '₹12,317', 'over its memory limit'])
  })

  it('says in words how many days are needed and the chance that it truly makes money', async () => {
    const { tab } = await opened()
    const sure = within(tab.getByRole('region', { name: 'How sure are the figures' }))
    expect(sure.getByText('Too early to be sure: 141 days tested, about 199 are needed.')).toBeInTheDocument()
    expect(sure.getByText('The chance that its true Sharpe ratio is above zero is 82%.')).toBeInTheDocument()
  })

  it('keeps to one simulation, of whole days, and calls it one', async () => {
    const { tab } = await opened(suiteRoutes({ items: ITEMS, figures: ['montecarlo_fan'] }))
    const card = within(await tab.findByRole('region', { name: 'What a bad stretch could look like' }))
    expect(card.getByText(/^A simulation: this run's own days drawn again/)).toBeInTheDocument()
    const fall = card.getByRole('group', { name: 'Biggest fall, the middle case' })
    expect(fall).toHaveTextContent('₹15,000')
    expect(fall).toHaveTextContent('9 times in 10, ₹7,000 to ₹31,000')
    expect(card.getAllByRole('region')).toHaveLength(1)
  })

  it('gives net profit one likely range, though an older report gives the simulated profit one too', async () => {
    const { tab } = await opened(suiteRoutes({ items: ITEMS }))
    const table = await tab.findByRole('table', { name: 'Likely ranges' })
    expect(texts(table)).toContainEqual(['Net profit', '₹54,532', '-₹9,000 to ₹1,20,000', '95%', '141'])
    const profit = tab.getByRole('group', { name: 'Net profit, the middle case' })
    expect(profit).toHaveTextContent('₹53,000')
    expect(profit).not.toHaveTextContent(' to ')
  })

  it('says whether a loss follows a loss, and leaves the card out when nothing is known of it', async () => {
    const { tab } = await opened(suiteRoutes({ items: ITEMS }))
    expect(
      await tab.findByText('After a losing day the next traded day lost 45% of the time. After a winning day it lost 30% of the time.'),
    ).toBeInTheDocument()
    const card = within(tab.getByRole('region', { name: 'Is it getting weaker' }))
    expect(card.getByText('The average trade over each 20 days beside the average of every trade so far.')).toBeInTheDocument()
  })

  it('leaves out the cards the analysis has no answer for, and says once that the ranges are to come', async () => {
    const { tab } = await opened()
    await waitFor(() => expect(tab.getByText(/^The likely ranges come from the full analysis/)).toBeInTheDocument())
    expect(tab.queryByRole('region', { name: 'Is it getting weaker' })).not.toBeInTheDocument()
    expect(tab.queryByRole('region', { name: 'What a bad stretch could look like' })).not.toBeInTheDocument()
  })
})

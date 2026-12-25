import { waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../../src/charts/chartTime'
import { json } from '../../pages/admin/serve'
import { DAY, DETAIL } from '../fixtures'
import { chart, resetCharts } from '../plotting'
import { RUN, VERSION, version } from '../serveRun'
import { ANALYSIS, item, suiteRoutes } from '../suite'
import { CAPITAL, keyed, paise } from './made'
import { EVERY, FIRST, LOST, POINTS, SECOND, UNPRICED, opened, page, row, texts } from './serveSummary'

vi.mock('lightweight-charts', async () => (await import('../plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../plotting')).fakeFigure())

const RUN_DAYS = POINTS.map(({ date }) => ({ ...DAY, date }))
const DAILY = `GET ${RUN}/daily?adjustment=base`
const HELD = /A trade held overnight counts on each day it was held; the bar opens the trades entered in it\./

describe('what the first page says of the days run', () => {
  beforeEach(resetCharts)

  it('counts from the first day run to the last, not the dates asked for', async () => {
    const asked = { ...DETAIL, capital_paise: CAPITAL, date_from: '2019-01-01', date_to: '2026-12-31' }
    const { panel } = await opened({ [`GET ${RUN}`]: json(asked) })
    expect(panel.getByRole('region', { name: 'The result' })).toHaveTextContent('on ₹3,00,000 in 7 months.')
  })

  it('names each date with its year when the days run are of more than one', async () => {
    const days = ['2024-06-03', '2026-07-31'].map((date) => ({ ...DAY, date }))
    const { panel } = await opened({ [DAILY]: json({ view: 'base', days }) })
    expect(panel.getByRole('region', { name: 'The result' })).toHaveTextContent('The best day, 14 July 2026, made')
    expect(panel.getByRole('group', { name: 'Biggest fall' })).toHaveTextContent('6 Jan 2026 to 7 Jan 2026')
  })

  it('shades a fall that began with the first trade from the first day', async () => {
    const episode = { start: null, trough: '2026-01-06', recovery: '2026-01-07' }
    const { panel } = await opened(
      { [DAILY]: json({ view: 'base', days: RUN_DAYS }) },
      { max_drawdown: paise(5, 6, { episode }) },
    )
    expect(panel.getByRole('region', { name: 'Profit so far, day by day' })).toHaveTextContent('The shaded part is the biggest fall')
    const shaded = POINTS.slice(0, 3).map(({ ts }) => ({ time: chartTime(ts), value: 1 }))
    await waitFor(() => expect(chart.shade.setData).toHaveBeenLastCalledWith(shaded))
  })
})

describe('the names under the weeks', () => {
  const WEEKS = Object.fromEntries(Array.from({ length: 17 }, (_, at) => [`2026-W${String(at + 10)}`, 100_000]))
  const named = (card: HTMLElement) => within(card).getAllByRole('button').filter((bar) => bar.lastElementChild?.textContent).length
  afterEach(() => vi.unstubAllGlobals())

  it('are fewer on a narrow screen, where the card has the width of the months', async () => {
    const wide = await opened({}, { pnl_by_week: keyed(WEEKS) })
    expect(named(wide.panel.getByRole('region', { name: 'Profit by week' }))).toBe(9)
    wide.view.unmount()
    const listeners = { addEventListener: () => undefined, removeEventListener: () => undefined }
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: query === '(max-width: 48rem)', media: query, ...listeners }))
    const narrow = await opened({}, { pnl_by_week: keyed(WEEKS) })
    expect(named(narrow.panel.getByRole('region', { name: 'Profit by week' }))).toBe(5)
  })
})

describe('the bars of a strategy that holds overnight', () => {
  it('say that a bar counts each day held and opens the trades entered in it', async () => {
    const { panel } = await opened({ [VERSION]: json(version('btst')) })
    for (const name of ['Profit by month', 'Profit by week']) {
      await waitFor(() => expect(panel.getByRole('region', { name })).toHaveTextContent(HELD))
    }
  })

  it('say so to a grantee, who cannot see how the strategy holds, and never of an intraday one', async () => {
    const shared = await opened({ [`GET ${RUN}`]: json({ ...DETAIL, shared_by: 'ben' }) })
    expect(shared.panel.getByRole('region', { name: 'Profit by month' })).toHaveTextContent(HELD)
    shared.view.unmount()
    const own = await opened()
    await waitFor(() => expect(own.sent.map(({ path }) => path)).toContain('/api/v1/strategies/s1/versions/1'))
    expect(own.panel.getByRole('region', { name: 'Profit by month' })).not.toHaveTextContent(HELD)
  })
})

describe('the best and the worst trades when some are unknown', () => {
  it('ranks the known ones and says how many are left out and why', async () => {
    const unknown = { parts: ['brokerage'], trades: 1 }
    const { panel } = await opened({ [EVERY]: page([LOST, UNPRICED, SECOND, FIRST], { unknown }) })
    const card = within(panel.getByRole('region', { name: 'Best and worst trades' }))
    expect(await card.findByText('1 trade is left out, its net profit unknown: brokerage unknown.')).toBeInTheDocument()
    expect(card.getAllByRole('row')).toHaveLength(4)
  })

  it('says no expiry of a share beside options', async () => {
    const share = { ...SECOND, dte: null, legs: [{ ...SECOND.legs[0], expiry: null }] }
    const { panel } = await opened({ [EVERY]: page([LOST, share, { ...FIRST, dte: null }]) })
    const table = panel.getByRole('table', { name: 'Best and worst trades' })
    await waitFor(() => expect(texts(table).map(([, traded]) => traded)).toEqual(['Traded on', 'unknown', 'no expiry', 'Day before expiry']))
  })

  it('says that there is no trade, with no table', async () => {
    const { panel } = await opened({ [EVERY]: page([]) }, { trades: { value: 0, n: 0, unit: 'count' } })
    const card = within(panel.getByRole('region', { name: 'Best and worst trades' }))
    expect(await card.findByText('This view has no trade.')).toBeInTheDocument()
    expect(card.queryByRole('table')).not.toBeInTheDocument()
  })
})

describe('the days to expiry beyond the first rows', () => {
  it.each([
    [8, 'The other row is in When it works.'],
    [10, 'The other 3 are in When it works.'],
  ])('of %i rows says %s', async (count, said) => {
    const rows = Array.from({ length: count }, (_, at) => row(String(at), 5, 100, 0.5))
    const { panel } = await opened({
      [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: json({ by: 'dte', trades_counted: 'positions', rows }),
    })
    expect(await panel.findByText(said)).toBeInTheDocument()
  })
})

describe('the likely range of the Sharpe ratio on the first page', () => {
  const sharpe = (items: object, failed: string[] = []) => suiteRoutes({ items: items as Record<string, object>, failed })

  it('names the part of the analysis that failed', async () => {
    const { panel } = await opened(sharpe({}, ['scorecard', 'exits']))
    expect(
      await panel.findByText('The full analysis of this view is partial. These parts failed, so nothing from them is shown: Scorecard (scorecard).'),
    ).toBeInTheDocument()
  })

  it('says when it could not be read', async () => {
    const { panel } = await opened({ ...sharpe({}), [`GET ${ANALYSIS}/report`]: json({ error: { code: 'refused', message: 'no' } }, 403) })
    expect(await panel.findByText(/^The likely range of the Sharpe ratio could not be read/)).toBeInTheDocument()
  })

  it('gives a range open at one end', async () => {
    const open = item(1.45, { unit: 'annualised', params: { bounds: [-1.21, null] } })
    const { panel } = await opened(sharpe({ 'scorecard.sharpe': open }))
    await waitFor(() => expect(panel.getByRole('group', { name: 'Sharpe ratio' })).toHaveTextContent('Could really be anything from -1.2 up'))
  })
})

describe('the weeks of a run of several years', () => {
  it('are named with their year', async () => {
    const weeks = { '2025-W02': 10_000, '2026-W02': 20_000 }
    const { panel } = await opened({}, { pnl_by_week: keyed(weeks) })
    expect(panel.getByRole('region', { name: 'Profit by week' })).toHaveTextContent('6 Jan 25')
  })
})

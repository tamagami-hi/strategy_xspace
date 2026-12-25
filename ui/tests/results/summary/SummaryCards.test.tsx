import { waitFor, within } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../../src/charts/chartTime'
import { json } from '../../pages/admin/serve'
import { DAY, DETAIL } from '../fixtures'
import { chart, resetCharts } from '../plotting'
import { RUN } from '../serveRun'
import { CAPITAL, keyed, paise } from './made'
import { EVERY, FIRST, LOST, POINTS, SECOND, UNPRICED, opened, page, row, texts } from './serveSummary'

vi.mock('lightweight-charts', async () => (await import('../plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../plotting')).fakeFigure())

const RUN_DAYS = POINTS.map(({ date }) => ({ ...DAY, date }))
const DAILY = `GET ${RUN}/daily?adjustment=base`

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

describe('the weeks of a run of several years', () => {
  it('are named with their year', async () => {
    const weeks = { '2025-W02': 10_000, '2026-W02': 20_000 }
    const { panel } = await opened({}, { pnl_by_week: keyed(weeks) })
    expect(panel.getByRole('region', { name: 'Profit by week' })).toHaveTextContent('6 Jan 25')
  })
})

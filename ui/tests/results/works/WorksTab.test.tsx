import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { json } from '../../pages/admin/serve'
import { renderAt } from '../../support/routed'
import { resetCharts } from '../plotting'
import { RUN, runRoutes } from '../serveRun'
import { suiteRoutes } from '../suite'
import { openTab } from '../tabs'

vi.mock('lightweight-charts', async () => (await import('../plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../plotting')).fakeFigure())

function row(key: string, trades: number, net: number | null, won: number | null, extra = {}) {
  return {
    key,
    trades,
    win_rate: won,
    net_pnl_paise: net,
    avg_win_paise: 200_000,
    avg_loss_paise: -100_000,
    max_profit_paise: 900_000,
    max_loss_paise: -300_000,
    ...extra,
  }
}

function broken(by: string, rows: object[], counted: string) {
  return json({ by, trades_counted: counted, dte_basis: 'calendar', rows })
}

const BY_DTE = {
  [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: broken('dte', [row('0', 28, 2_800_000, 0.6), row('1', 27, null, null, { unknown: ['charges'] })], 'positions'),
  [`GET ${RUN}/breakdown?adjustment=base&by=dte`]: broken('dte', [row('0', 110, 2_800_000, 0.2), row('1', 54, null, null, { unknown: ['charges'] })], 'legs'),
}

async function opened(extra = {}) {
  const shown = renderAt('/runs/r1', runRoutes({ ...BY_DTE, ...extra }))
  await userEvent.click(await screen.findByRole('tab', { name: 'When it works' }))
  return { ...shown, tab: within(await screen.findByRole('region', { name: 'When it works' })) }
}

function texts(table: HTMLElement) {
  return within(table)
    .getAllByRole('row')
    .map((each) => [...each.children].map((cell) => cell.textContent))
}

function chosen(tab: ReturnType<typeof within>) {
  return tab.getAllByRole('button', { pressed: true }).map((each: HTMLElement) => each.textContent)
}

describe('on which days and conditions the strategy earns', () => {
  beforeEach(resetCharts)

  it('opens on the days to expiry, counted by whole trade, with the average of a trade', async () => {
    const { tab } = await opened()
    const table = await tab.findByRole('table', { name: 'Days to expiry' })
    expect(texts(table)[0].slice(0, 5)).toEqual(['Days to expiry', 'Trades', 'Won', 'Average trade', 'Net profit'])
    expect(texts(table)[1].slice(0, 5)).toEqual(['Expiry day', '28', '60.0%', '₹1,000', '₹28,000'])
    expect(chosen(tab)).toEqual(['Days to expiry', 'Whole trades'])
  })

  it('counts each leg one step down, when asked', async () => {
    const { tab } = await opened()
    await userEvent.click(await tab.findByRole('button', { name: 'Each leg' }))
    await waitFor(() => expect(texts(tab.getByRole('table', { name: 'Days to expiry' }))[1].slice(0, 3)).toEqual(['Expiry day', '110', '20.0%']))
    expect(texts(tab.getByRole('table', { name: 'Days to expiry' }))[0].slice(1, 4)).toEqual(['Legs', 'Won', 'Average leg'])
    expect(tab.queryByText(/on its trades/)).not.toBeInTheDocument()
    expect(tab.getByText('No bar for Day before expiry, whose net profit is unknown: charges unknown on its legs')).toBeInTheDocument()
  })

  it('counts legs under the name of legs when an older report split the legs', async () => {
    const held = { breakdown: 'holding', bucket: '4 h or more', count: 3, counted: 'legs', mean_net_pnl: 100000, net_pnl: 300000 }
    const { tab } = await opened(suiteRoutes({ figures: ['charts_holding_mean'], tables: { charts_breakdowns: [held] } }))
    await userEvent.click(await tab.findByRole('button', { name: 'Time held' }))
    const table = await tab.findByRole('table', { name: 'Time held' })
    expect(texts(table)[0].slice(0, 3)).toEqual(['Time held', 'Legs', 'Average'])
  })

  it.each([
    ['weekday', 'Weekday', 'tue', 'Tuesday'],
    ['month', 'Month', '2026-10', 'October 2026'],
    ['hour', 'Time of entry', '9', '9:00 to 10:00'],
    ['exit_reason', 'How it closed', 'overall_sl', 'Overall stop loss'],
    ['vix_band', 'India VIX', '12 to 16', '12 to 16'],
  ])('asks by %s of whole trades, and names its rows in words', async (by, name, key, said) => {
    const { sent, tab } = await opened({
      [`GET ${RUN}/breakdown?adjustment=base&by=${by}&count=positions`]: broken(by, [row(key, 5, 100, 0.5)], 'positions'),
    })
    await userEvent.click(tab.getByRole('button', { name }))
    const table = await tab.findByRole('table', { name })
    expect(texts(table)[1][0]).toBe(said)
    expect(sent.map((each) => each.path)).toContain(`${RUN}/breakdown?adjustment=base&by=${by}&count=positions`)
  })

  it('counts the legs from one, as the trades do, and offers no whole trades for a leg', async () => {
    const { tab } = await opened({
      [`GET ${RUN}/breakdown?adjustment=base&by=leg`]: broken('leg', [row('0', 56, 100, 0.5), row('3', 56, 200, 0.5)], 'legs'),
    })
    await userEvent.click(tab.getByRole('button', { name: 'Leg' }))
    const table = await tab.findByRole('table', { name: 'Leg' })
    expect(texts(table).map((each) => each[0])).toEqual(['Leg', 'Leg 1', 'Leg 4'])
    expect(texts(table)[0][1]).toBe('Legs')
    expect(tab.queryByRole('group', { name: 'Count' })).not.toBeInTheDocument()
  })

  it('says plainly when there is no trade to split, and when nothing is known to split by', async () => {
    const { tab } = await opened({
      [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: broken('dte', [], 'positions'),
      [`GET ${RUN}/breakdown?adjustment=base&by=vix_band&count=positions`]: broken('vix_band', [row('unknown', 5, 100, 0.5)], 'positions'),
    })
    expect(await tab.findByText('This view has no trade.')).toBeInTheDocument()
    await userEvent.click(tab.getByRole('button', { name: 'India VIX' }))
    expect(await tab.findByText('Not known for any trade of this run.')).toBeInTheDocument()
    expect(tab.queryByRole('table', { name: 'India VIX' })).not.toBeInTheDocument()
  })

  it('names a bucket with an unknown profit and why it has no bar', async () => {
    const { tab } = await opened()
    expect(await tab.findByText('No bar for Day before expiry, whose net profit is unknown: charges unknown on its trades')).toBeInTheDocument()
  })

  it('says none, not unknown, for the average loss of a group that lost no trade, and the reverse', async () => {
    const won = row('0', 3, 300, 1, { avg_loss_paise: null })
    const lost = row('1', 1200, -300, 0, { avg_win_paise: null })
    const { tab } = await opened({
      [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: broken('dte', [won, lost], 'positions'),
    })
    const [headers, first, second] = texts(await tab.findByRole('table', { name: 'Days to expiry' }))
    const [win, loss] = [headers.indexOf('Average win'), headers.indexOf('Average loss')]
    expect([first[win], first[loss]]).toEqual(['₹2,000', 'none'])
    expect([second[win], second[loss]]).toEqual(['none', '-₹1,000'])
    expect(second[1]).toBe('1,200')
  })

  it('says how a trade closed in words, in the order its legs closed', async () => {
    const { tab } = await opened({
      [`GET ${RUN}/breakdown?adjustment=base&by=exit_reason&count=positions`]: broken(
        'exit_reason',
        [row('stop_loss+time_exit', 20, 100, 0.5), row('overall_sl', 2, -100, 0)],
        'positions',
      ),
    })
    await userEvent.click(tab.getByRole('button', { name: 'How it closed' }))
    const table = await tab.findByRole('table', { name: 'How it closed' })
    expect(texts(table).slice(1).map(([name]) => name)).toEqual(['Stop loss, then exit time', 'Overall stop loss'])
  })

  it('offers only the questions this run can answer', async () => {
    const { tab } = await opened(
      suiteRoutes({ figures: ['entry_dte', 'filters_gap_size'], tables: { filters: [] } }),
    )
    const market = within(tab.getByRole('group', { name: 'What the market was like' }))
    await waitFor(() => expect(market.getByRole('button', { name: 'Opening gap' })).toBeInTheDocument())
    expect(market.getAllByRole('button').map((each) => each.textContent)).toEqual(['India VIX', 'Opening gap'])
    expect(tab.queryByRole('button', { name: 'Re-entries' })).not.toBeInTheDocument()
  })

  it("answers a question only the analysis asks from its own table, with each average's likely range", async () => {
    const gap = { breakdown: 'gap_size', bucket: 'small', positions: 20, days: 20, mean_net_pnl: 120_000, low: -10_000, high: 250_000, total_net_pnl: 2_400_000, sign_holds_in_halves: true }
    const { tab } = await opened(
      suiteRoutes({
        figures: ['filters_gap_size'],
        tables: { filters: [{ ...gap, breakdown: 'vix_percentile', bucket: '0-25' }, gap, { ...gap, bucket: 'large', positions: 3, low: null, high: null, sign_holds_in_halves: null }] },
      }),
    )
    await userEvent.click(await tab.findByRole('button', { name: 'Opening gap' }))
    const table = await tab.findByRole('table', { name: 'Opening gap' })
    expect(texts(table)).toEqual([
      ['Opening gap', 'Trades', 'Average', 'Likely range of the average', 'Net profit', 'Same sign in both halves of the run'],
      ['Small gap', '20', '₹1,200', '-₹100 to ₹2,500', '₹24,000', 'yes'],
      ['Large gap', '3', '₹1,200', 'too few to say', '₹24,000', 'too few to say'],
    ])
    expect(await tab.findByRole('img', { name: 'By opening gap' })).toBeInTheDocument()
  })

  it('counts the trades of unknown profit in their bucket, and says how many the average leaves out', async () => {
    const gap = { breakdown: 'gap_size', bucket: 'small', positions: 17, unknown: 3, mean_net_pnl: 120_000, low: -10_000, high: 250_000, total_net_pnl: null, sign_holds_in_halves: true }
    const none = { ...gap, bucket: 'large', positions: 0, unknown: 1, mean_net_pnl: null, low: null, high: null, sign_holds_in_halves: null }
    const { tab } = await opened(suiteRoutes({ figures: ['filters_gap_size'], tables: { filters: [gap, none] } }))
    await userEvent.click(await tab.findByRole('button', { name: 'Opening gap' }))
    const table = await tab.findByRole('table', { name: 'Opening gap' })
    expect(texts(table).slice(1)).toEqual([
      ['Small gap', '20', '₹1,200of the 17 with a known profit', '-₹100 to ₹2,500', 'unknown3 of 20 trades have no known profit', 'yes'],
      ['Large gap', '1', 'unknown', 'unknown', 'unknown1 of 1 trade has no known profit', 'unknown'],
    ])
  })

  it('shows no range and no halves for the days split by movement, whose table has neither', async () => {
    const calm = { label: 'low', days: 400, active_days: 380, net_pnl: 1_000_000, mean_net_pnl: 2_500 }
    const { tab } = await opened(suiteRoutes({ figures: ['conditioning_terciles'], tables: { conditioning_terciles: [calm] } }))
    await userEvent.click(await tab.findByRole('button', { name: 'Calm, middle and wild' }))
    const table = await tab.findByRole('table', { name: 'Calm, middle and wild' })
    expect(texts(table)).toEqual([
      ['Calm, middle and wild', 'Days', 'Average', 'Net profit'],
      ['Calm', '400', '₹25', '₹10,000'],
    ])
    const chart = tab.getByRole('region', { name: 'The average day' })
    expect(chart).toHaveTextContent('The average day when the market was calm, in between and wild.')
    expect(chart).not.toHaveTextContent('thin line')
  })

  it("leaves an older report's chart by option volatility to All figures, never under India VIX", async () => {
    const { tab } = await opened(suiteRoutes({ figures: ['filters_iv_percentile', 'filters_gap_size'], tables: { filters: [] } }))
    await tab.findByRole('button', { name: 'Opening gap' })
    expect(tab.queryByRole('button', { name: 'India VIX against its past' })).not.toBeInTheDocument()
    const figures = within(await openTab('All figures'))
    expect(await figures.findByRole('img', { name: 'By option volatility at the open' })).toBeInTheDocument()
  })

  it('says that more questions wait for the full analysis, and shows none of its empty cards', async () => {
    const { tab } = await opened(suiteRoutes({ status: 'running' }))
    expect(await tab.findByText('More questions come from the full analysis of this view: analysis running')).toBeInTheDocument()
    expect(tab.queryByText(/drew no such chart/)).not.toBeInTheDocument()
  })
})

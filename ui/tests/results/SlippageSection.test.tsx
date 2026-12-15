import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { delayText } from '../../src/results/slippage/slippageTiles'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { INSTRUMENT_72, SLIPPAGE } from './fixtures'
import { drawn, resetCharts } from './plotting'
import { RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const ROUTE = `GET ${RUN}/slippage?adjustment=base`
const UNSET = {
  ...SLIPPAGE,
  percentage: { value: null, n: 0, unit: 'paise' },
  percentage_entries: { value: null, n: 0, unit: 'paise' },
  percentage_exits: { value: null, n: 0, unit: 'paise' },
  by_leg: SLIPPAGE.by_leg.map((row) => ({ ...row, percentage_paise: null })),
  by_hour: SLIPPAGE.by_hour.map((row) => ({ ...row, percentage_paise: null })),
  labels: ['slippage % not set'],
}

async function slippage(extra = {}) {
  renderAt('/runs/r1', runRoutes({ 'GET /api/v1/market/instruments/72': json(INSTRUMENT_72), ...extra }))
  await userEvent.click(await screen.findByRole('tab', { name: 'Performance' }))
  const costs = await screen.findByRole('region', { name: 'Costs' })
  return within(costs).getByRole('region', { name: 'Slippage' })
}

function tile(section: HTMLElement, name: string) {
  return within(section).getByRole('group', { name })
}

function cells(row: HTMLElement) {
  return within(row)
    .getAllByRole('cell')
    .map((cell) => cell.textContent)
}

describe('the slippage section of Performance, Costs', () => {
  beforeEach(resetCharts)

  it('shows what the fills met, worked out by hand, beside what the percentage takes', async () => {
    const section = await slippage()
    await within(section).findByText(
      'This run fills each order at the touch 1 s after its decision, and every fill did.',
    )
    expect(tile(section, 'Measured slippage')).toHaveTextContent('₹39.005 fills')
    expect(tile(section, 'Per trade')).toHaveTextContent('₹13.003 trades')
    expect(tile(section, 'Per fill')).toHaveTextContent('₹7.80')
    expect(tile(section, 'On entries')).toHaveTextContent('₹32.503 entry fills')
    expect(tile(section, 'On exits')).toHaveTextContent('₹6.502 exit fills')
    expect(within(section).queryByText(/against the mid/)).not.toBeInTheDocument()
    expect(tile(section, 'Share of premium')).toHaveTextContent('0.143%')
    const taken = tile(section, 'What the percentage takes')
    expect(taken).toHaveTextContent('₹136.635 fills in its scope')
    expect(taken).toHaveTextContent('entries ₹71.47, exits ₹65.17')
  })

  it('shows the spread and the delay beside the measured slippage, each adding up to it', async () => {
    const section = await slippage()
    await within(section).findByRole('group', { name: 'Measured slippage' })
    expect(tile(section, 'The spread')).toHaveTextContent('₹19.505 fills')
    expect(tile(section, 'The delay')).toHaveTextContent('₹19.505 fills')
    expect(tile(section, 'Per trade')).toHaveTextContent('spread ₹6.50, delay ₹6.50')
    expect(tile(section, 'Per fill')).toHaveTextContent('spread ₹3.90, delay ₹3.90')
    expect(tile(section, 'On entries')).toHaveTextContent('spread ₹19.50, delay ₹13.00')
    expect(tile(section, 'On exits')).toHaveTextContent('spread ₹0.00, delay ₹6.50')
    const names = within(section)
      .getAllByRole('group')
      .map((group) => group.getAttribute('aria-label'))
    expect(names.slice(0, 3)).toEqual(['Measured slippage', 'The spread', 'The delay'])
  })

  it('keeps a part unknown when its touch is unknown, and says why', async () => {
    const touchless = {
      ...SLIPPAGE,
      split: { ...SLIPPAGE.split, total: { ...SLIPPAGE.split.total, delay: { value: null, n: 5, unit: 'paise' } } },
      labels: ['1 fill with no touch at its decision second, so its spread and delay are unknown'],
    }
    const section = await slippage({ [ROUTE]: json({ view: 'base', slippage: touchless }) })
    expect(
      await within(section).findByText('1 fill with no touch at its decision second, so its spread and delay are unknown'),
    ).toBeInTheDocument()
    expect(tile(section, 'The delay')).toHaveTextContent('unknown5 fills')
    expect(tile(section, 'The spread')).toHaveTextContent('₹19.50')
  })

  it('shows the share of fills bigger than the size shown at their touch', async () => {
    const section = await slippage()
    const past = await within(section).findByRole('group', { name: 'Past the displayed size' })
    expect(past).toHaveTextContent('20.000%')
    expect(past).toHaveTextContent('5 fills with a size shown')
  })

  it('reads the share past the displayed size unknown when no fill had a size shown', async () => {
    const none = { ...SLIPPAGE, past_displayed: { value: null, n: 0, unit: 'ratio' } }
    const unshown = await slippage({ [ROUTE]: json({ view: 'base', slippage: none }) })
    expect(await within(unshown).findByRole('group', { name: 'Past the displayed size' })).toHaveTextContent('unknown')
  })

  it('names the orders that met a crossed touch and could not fill at it', async () => {
    const line = '2 orders met a crossed touch (ask under bid) and could not fill at it'
    const crossed = { ...SLIPPAGE, crossed_touches: 2, labels: [line] }
    const section = await slippage({ [ROUTE]: json({ view: 'base', slippage: crossed }) })
    expect(await within(section).findByText(line)).toBeInTheDocument()
  })

  it('says how many trades had no seen price beside the per-trade average', async () => {
    const left = { ...SLIPPAGE, unknown_trades: 2, labels: ['2 trades with no seen price, left out of the per-trade average'] }
    const section = await slippage({ [ROUTE]: json({ view: 'base', slippage: left }) })
    const perTrade = await within(section).findByRole('group', { name: 'Per trade' })
    expect(perTrade).toHaveTextContent('2 trades with no seen price left out')
    expect(within(section).getByText('2 trades with no seen price, left out of the per-trade average')).toBeInTheDocument()
  })

  it('names no trade left out when every trade had a seen price', async () => {
    const section = await slippage()
    expect(await within(section).findByRole('group', { name: 'Per trade' })).not.toHaveTextContent('left out')
  })

  it('breaks it down by leg and side, by the hour, and lists the worst fills by their instrument', async () => {
    const section = await slippage()
    const legs = within(section).getByRole('table', { name: 'Slippage by leg and side' })
    expect(within(legs).getAllByRole('columnheader').map((cell) => cell.textContent)).toEqual([
      'Leg',
      'Side',
      'Fills',
      'Measured slippage',
      'Spread',
      'Delay',
      'Share of premium',
      'The percentage takes',
    ])
    expect(cells(within(legs).getAllByRole('row')[1])).toEqual([
      '1',
      'sold',
      '2',
      '₹32.50',
      '₹19.50',
      '₹13.00',
      '0.278%',
      '₹58.54',
    ])
    expect(cells(within(legs).getAllByRole('row')[2])).toEqual([
      '2',
      'bought',
      '2',
      '₹0.00',
      '-₹6.50',
      '₹6.50',
      '0.000%',
      '₹71.63',
    ])
    const hours = within(section).getByRole('table', { name: 'Slippage by time of day' })
    expect(cells(within(hours).getAllByRole('row')[2])).toEqual([
      '10:00',
      '1',
      '-₹13.00',
      '-₹13.00',
      '₹0.00',
      '-0.166%',
      '₹39.07',
    ])
    const worst = within(section).getByRole('table', { name: 'The worst fills' })
    await within(worst).findByText('NIFTY 25,000 CE 2026-10-20')
    expect(cells(within(worst).getAllByRole('row')[1])).toEqual([
      '2026-10-29',
      '15:15:01',
      'NIFTY 25,000 CE 2026-10-20',
      '1',
      'buy to exit',
      '65',
      '₹80.00',
      '₹80.20',
      '₹80.30',
      '₹19.50',
      '₹13.00',
      '₹6.50',
      '0.374%',
    ])
  })

  it("reads a worst fill's instrument by its id only when its trade did not name it", async () => {
    const unnamed = { ...SLIPPAGE, worst: [{ ...SLIPPAGE.worst[0], trade_id: null, instrument: null }] }
    const section = await slippage({ [ROUTE]: json({ view: 'base', slippage: unnamed }) })
    const worst = await within(section).findByRole('table', { name: 'The worst fills' })
    expect(await within(worst).findByText('NIFTY 25,000 CE 2026-10-20')).toBeInTheDocument()
  })

  it('draws the hours beside the percentage and the spread of fills, each in a card', async () => {
    const section = await slippage()
    const byHour = within(section).getByRole('region', { name: 'Slippage by time of day' })
    expect(within(byHour).getByRole('img', { name: 'Slippage by time of day' })).toBeInTheDocument()
    const hours = drawn.find((each) => each.label === 'Slippage by time of day')!.figure
    const series = hours.data as { name: string; x: string[]; y: number[] }[]
    expect(series.map((each) => each.name)).toEqual(['Measured', 'Spread', 'Delay', 'The percentage'])
    expect(series[0].y).toEqual([26, -13, 6.5, 19.5])
    expect(series[1].y).toEqual([13, -13, 6.5, 13])
    expect(series[2].y).toEqual([13, 0, 0, 6.5])
    expect(series[3].x).toEqual(['09:00', '10:00', '14:00', '15:00'])
    const spread = within(section).getByRole('region', { name: 'Distribution of slippage' })
    expect(spread).toHaveTextContent(
      'lowest -₹13.00, quartile ₹6.50, median ₹13.00, upper quartile ₹13.00, 95th percentile ₹18.20, highest ₹19.50',
    )
    const bins = drawn.find((each) => each.label === 'Distribution of slippage')!.figure
    expect((bins.data[0] as { y: number[] }).y).toEqual([1, 1, 2, 1])
  })

  it('says the percentage is unset, never a zero, and draws the fills alone', async () => {
    const section = await slippage({ [ROUTE]: json({ view: 'base', slippage: UNSET }) })
    await within(section).findByRole('group', { name: 'What the percentage takes' })
    expect(tile(section, 'What the percentage takes')).toHaveTextContent('unsetno slippage percentage in this view')
    const legs = within(section).getByRole('table', { name: 'Slippage by leg and side' })
    expect(cells(within(legs).getAllByRole('row')[1]).at(-1)).toBe('unset')
    const alone = drawn.find((each) => each.label === 'Slippage by time of day')!.figure.data as { name: string }[]
    expect(alone.map((each) => each.name)).toEqual(['Measured', 'Spread', 'Delay'])
    expect(within(section).queryByText('slippage % not set')).not.toBeInTheDocument()
  })

  it('names the fills with no seen price, and an unknown total stays unknown', async () => {
    const unknown = {
      ...SLIPPAGE,
      total: { value: null, n: 5, unit: 'paise' },
      by_hour: [{ ...SLIPPAGE.by_hour[0], slippage_paise: null }],
      unknown_fills: 1,
      labels: ['1 fill with no seen price'],
    }
    const section = await slippage({ [ROUTE]: json({ view: 'base', slippage: unknown }) })
    expect(await within(section).findByText('1 fill with no seen price')).toBeInTheDocument()
    expect(tile(section, 'Measured slippage')).toHaveTextContent('unknown5 fills')
    const hours = within(section).getByRole('table', { name: 'Slippage by time of day' })
    expect(cells(within(hours).getAllByRole('row')[1])[2]).toBe('unknown')
  })

  it('says when the view has no fill to measure, and when the analysis cannot be read', async () => {
    const empty = { ...SLIPPAGE, total: { value: 0, n: 0, unit: 'paise' } }
    const section = await slippage({ [ROUTE]: json({ view: 'base', slippage: empty }) })
    expect(await within(section).findByText('No fill in this view to measure')).toBeInTheDocument()
  })

  it('says what could not be read', async () => {
    const failed = json({ error: { code: 'internal', message: 'the fills are unreadable' } }, 500)
    const section = await slippage({ [ROUTE]: failed })
    expect(await within(section).findByRole('alert')).toHaveTextContent('The slippage analysis')
  })
})

describe('delayText', () => {
  it("names the run's fill delay, and how many fills met the touch later", () => {
    expect(delayText([], 0)).toBe('This run fills each order at the touch at its decision second.')
    expect(delayText([{ seconds: 2, fills: 4 }], 2)).toBe(
      'This run fills each order at the touch 2 s after its decision, and every fill did.',
    )
    expect(
      delayText(
        [
          { seconds: 1, fills: 4 },
          { seconds: 7, fills: 1 },
        ],
        1,
      ),
    ).toBe(
      'This run fills each order at the touch 1 s after its decision. Fills met the touch: 4 fills 1 s after the decision; 1 fill 7 s after the decision; a later one waited for a missing second or for OI.',
    )
  })
})

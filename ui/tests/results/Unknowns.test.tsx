import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { renderAt } from '../support/routed'
import { LATE_LINE, lateRoutes } from './late'
import { runRoutes } from './serveRun'
import { openPart, openTab } from './tabs'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const NAMED = 'brokerage, GST'

async function openLate(tab?: string) {
  renderAt('/runs/r1', runRoutes(lateRoutes()))
  if (tab) {
    await userEvent.click(await screen.findByRole('tab', { name: tab }))
  }
}

async function tile(name: string) {
  return within(await screen.findByRole('group', { name }))
}

async function listed(name: string) {
  const table = within(await screen.findByRole('table', { name: 'Every figure' }))
  return cells(table.getByRole('cell', { name }).closest('tr') as HTMLElement)
}

function cells(row: HTMLElement) {
  return within(row)
    .getAllByRole('cell')
    .map((cell) => cell.textContent)
}

describe('an unknown number on the run result', () => {
  it('reads unknown on a headline tile with its cause in one line', async () => {
    await openLate()
    const net = await tile('Net profit')
    expect(net.getByText('unknown').tagName).toBe('STRONG')
    expect(net.getByText(LATE_LINE)).toBeInTheDocument()
    expect((await tile('Win rate')).getByText('unknown wins')).toBeInTheDocument()
  })

  it.each(['month', 'week'])('keeps the card of the profit by %s, unknown with its cause', async (period) => {
    await openLate()
    const card = within(await screen.findByRole('region', { name: `Profit by ${period}` }))
    expect(card.getByText(`Unknown. ${LATE_LINE}`)).toBeInTheDocument()
    expect(card.queryByRole('button')).not.toBeInTheDocument()
  })

  it('says why no trade is named best or worst, in place of an empty table', async () => {
    await openLate()
    const card = within(await screen.findByRole('region', { name: 'Best and worst trades' }))
    expect(await card.findByText(`1 trade is left out, its net profit unknown: ${NAMED} unknown.`)).toBeInTheDocument()
    expect(card.queryByRole('table')).not.toBeInTheDocument()
  })

  it('names what a row of the days to expiry lacks', async () => {
    await openLate()
    const table = await screen.findByRole('table', { name: 'By days to expiry' })
    await within(table).findByText('Day before expiry')
    expect(cells(within(table).getAllByRole('row')[1])).toEqual(['1', ...Array(3).fill(`unknown${NAMED}`)])
  })

  it('counts the wins as unknown, never 0, when the trades P&L is unknown', async () => {
    await openLate('All figures')
    const [, value, , , how] = await listed('Win rate')
    expect(value).toBe('unknown')
    expect(how).toContain('Unknown wins.')
    expect(how).toContain(LATE_LINE)
  })

  it('names each chart day it cannot draw and why', async () => {
    await openLate('Risk and confidence')
    const card = within(await screen.findByRole('region', { name: 'How the days are spread' }))
    expect(card.getByText(`1 day with no net P&L is not drawn: ${LATE_LINE}`)).toBeInTheDocument()
  })

  it('says where the equity curve stops and why, in place of a count of the days not drawn', async () => {
    await openLate()
    const card = within(await screen.findByRole('region', { name: 'Profit so far, day by day' }))
    expect(await card.findByText(`The curve stops on 2026-10-19, the first day with no net P&L: ${LATE_LINE}`)).toBeInTheDocument()
    expect(card.queryByText(/not drawn/)).not.toBeInTheDocument()
  })

  it('says where the curve below the best so far, drawn from the same equity, stops and why', async () => {
    await openLate('Risk and confidence')
    const card = within(await screen.findByRole('region', { name: 'Below the best so far' }))
    expect(await card.findByText(`The curve stops on 2026-10-19, the first day with no net P&L: ${LATE_LINE}`)).toBeInTheDocument()
    expect(card.queryByText(/not drawn/)).not.toBeInTheDocument()
  })

  it('reads the longest drawdown unknown with its cause when a session has no net, never none', async () => {
    await openLate('Risk and confidence')
    const longest = await tile('Longest fall')
    expect(longest.getByText('unknown').tagName).toBe('STRONG')
    expect(longest.getByText('unknown')).toHaveAttribute('data-tone', 'unknown')
    expect(longest.getByText(LATE_LINE)).toBeInTheDocument()
    expect(longest.getByText('2 days')).toBeInTheDocument()
  })

  it('names the unknown parts of the charges, gives no share of a sum that is unknown, and reads a figure with nothing missing as undefined, with why', async () => {
    await openLate('Costs and margin')
    const parts = within(await screen.findByRole('table', { name: 'Charges by part' })).getAllByRole('row').slice(1)
    expect(parts.map((row) => [...row.children].map((cell) => cell.textContent))).toEqual([
      ['Brokerage', 'unknown', ''],
      ['GST', 'unknown', ''],
      ['STT', '₹9.75', ''],
    ])
    expect((await tile('Charges')).getByText(LATE_LINE)).toBeInTheDocument()
    await openTab('All figures')
    const [, value, , , how] = await listed('Calmar ratio')
    expect(value).toBe('undefined')
    expect(how).toContain('No drawdown to divide by.')
  })

  it('names what a day lacks in its unknown cells and leaves its known ones alone', async () => {
    await openLate()
    await openPart('Days')
    const table = await screen.findByRole('table', { name: 'Days' })
    const [early, priced] = within(table).getAllByRole('row').slice(1)
    const shown = cells(early)
    expect(shown[6]).toBe(`unknown${NAMED}`)
    expect(shown[7]).toBe('₹2,000.00')
    expect(shown[8]).toBe(`unknown${NAMED}`)
    expect(cells(priced)[6]).toBe('₹1,734.86')
  })

  it('names the days the calendar leaves out and why', async () => {
    await openLate()
    await openPart('Days')
    const card = within(await screen.findByRole('region', { name: 'Calendar' }))
    expect(card.getByText(`1 day with no net P&L is not drawn: ${LATE_LINE}`)).toBeInTheDocument()
  })

  it('names what a trade lacks in its net and charges, and the filtered tiles how many trades lack it', async () => {
    await openLate('Trades')
    const table = await screen.findByRole('table', { name: 'Trades' })
    const shown = cells(within(table).getAllByRole('row')[1])
    expect(shown[1]).toBe(`unknown${NAMED}`)
    expect(shown.at(-1)).toBe(`unknown${NAMED}`)
    const rate = await tile('Win rate')
    expect(rate.getByText(`${NAMED} unknown on 1 of 1 trade`)).toBeInTheDocument()
    expect((await tile('Average win')).getByText('unknown wins')).toBeInTheDocument()
  })

  it('names what a bucket lacks in its cells and under its bars', async () => {
    await openLate('When it works')
    const table = await screen.findByRole('table', { name: 'Days to expiry' })
    const shown = cells(within(table).getAllByRole('row')[1])
    expect(shown.slice(2)).toEqual(Array(7).fill(`unknown${NAMED}`))
    expect(
      screen.getByText(`No bar for Day before expiry, whose net profit is unknown: ${NAMED} unknown on its trades`),
    ).toBeInTheDocument()
  })
})

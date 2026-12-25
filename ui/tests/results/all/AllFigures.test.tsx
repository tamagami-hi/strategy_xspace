import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { json } from '../../pages/admin/serve'
import { renderAt } from '../../support/routed'
import { resetCharts } from '../plotting'
import { RUN, runRoutes } from '../serveRun'
import { item, suiteRoutes } from '../suite'
import { straddle } from '../summary/made'
import { openTab } from '../tabs'

vi.mock('lightweight-charts', async () => (await import('../plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../plotting')).fakeFigure())

const ITEMS = {
  'scorecard.sharpe': item(1.4483, { unit: 'annualised', ci: [-1.21, 3.94] }),
  'montecarlo.days.final_pnl': item(5_400_000),
  'exits.stop_in_sample': item(null, { params: { reason: 'no trade could be swept' } }),
}

async function opened(extra = {}) {
  const metrics = json({ view: 'base', metrics: straddle() })
  renderAt('/runs/r1', runRoutes({ [`GET ${RUN}/metrics?adjustment=base`]: metrics, ...extra }))
  return within(await openTab('All figures'))
}

function rowNamed(table: HTMLElement, name: string) {
  const row = within(table).getByRole('cell', { name }).closest('tr') as HTMLElement
  return [...row.children].map((cell) => cell.textContent)
}

describe('the list of all figures', () => {
  beforeEach(resetCharts)

  it('gives each figure its value, its likely range, what it was counted over and how it is worked out', async () => {
    const tab = await opened(suiteRoutes({ items: ITEMS }))
    const table = tab.getByRole('table', { name: 'Every figure' })
    expect(within(table).getAllByRole('columnheader').slice(0, 5).map((header) => header.textContent)).toEqual([
      'Figure',
      'This run',
      'Likely range',
      'Counted over',
      'How it is worked out',
    ])
    await waitFor(() => expect(rowNamed(table, 'Sharpe ratio')[2]).toMatch(/^-1\.21 to 3\.94/))
    expect(rowNamed(table, 'Sharpe ratio')[1]).toBe('1.45')
    expect(rowNamed(table, 'Sharpe ratio')[4]).not.toBe('')
  })

  it('narrows as you type, says how many are left, and keeps what was typed', async () => {
    const tab = await opened()
    const count = () => tab.getByRole('status').textContent
    expect(count()).toMatch(/^\d+ figures$/)
    await userEvent.type(tab.getByRole('searchbox', { name: 'Find a figure' }), 'tail ratio')
    expect(count()).toMatch(/^1 of \d+ figures$/)
    expect(rowNamed(tab.getByRole('table', { name: 'Every figure' }), 'Best days over worst days (tail ratio)')).toHaveLength(5)
    await openTab('Summary')
    const again = within(await openTab('All figures'))
    expect(again.getByRole('searchbox', { name: 'Find a figure' })).toHaveValue('tail ratio')
  })

  it('says in one line why an analysis has nothing to show', async () => {
    const tab = await opened(suiteRoutes({ items: ITEMS }))
    const list = await tab.findByRole('list', { name: 'Nothing to show for this run' })
    expect(within(list).getAllByRole('listitem').map((each) => each.textContent)).toEqual([
      'Best extra stop, change in net profit on the same trades: no trade could be swept',
    ])
  })

  it('says where the rest comes from before the full analysis is done, and shows no empty list', async () => {
    const tab = await opened()
    expect(tab.getByText(/^More figures come from the full analysis/)).toBeInTheDocument()
    expect(tab.queryByRole('list', { name: 'Nothing to show for this run' })).not.toBeInTheDocument()
    expect(screen.getByRole('region', { name: 'Analyses' })).toBeInTheDocument()
  })

  it('does not repeat the numbers of the full analysis under its charts', async () => {
    const tab = await opened(suiteRoutes({ items: ITEMS, figures: ['charts_dte_weekday'] }))
    const analyses = within(tab.getByRole('region', { name: 'Analyses' }))
    expect(await analyses.findByRole('img')).toBeInTheDocument()
    expect(analyses.queryByRole('table')).not.toBeInTheDocument()
  })
})

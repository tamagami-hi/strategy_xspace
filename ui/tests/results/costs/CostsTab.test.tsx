import { within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { json } from '../../pages/admin/serve'
import { renderAt } from '../../support/routed'
import { resetCharts } from '../plotting'
import { RUN, runRoutes } from '../serveRun'
import { paise, straddle } from '../summary/made'
import { openTab } from '../tabs'

vi.mock('lightweight-charts', async () => (await import('../plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../plotting')).fakeFigure())

const METRICS = straddle({
  gross_pnl: paise(10_000_000),
  slippage_measured: paise(400_000),
  slippage_pct: paise(1_100_000),
  charges_by_component: { value: { stt: 6_000, gst: 2_000 }, n: 26, unit: 'paise' },
})

async function opened() {
  const shown = renderAt(
    '/runs/r1',
    runRoutes({ [`GET ${RUN}/metrics?adjustment=base`]: json({ view: 'base', metrics: METRICS }) }),
  )
  return { ...shown, tab: within(await openTab('Costs and margin')) }
}

describe('costs and margin, in one light tab', () => {
  beforeEach(resetCharts)

  it('has three cards: what trading cost, slippage and margin', async () => {
    const { tab } = await opened()
    expect(tab.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent)).toEqual([
      'What trading cost',
      'Slippage',
      'Margin used',
    ])
  })

  it('lists the charges by part in a table, in place of a run-on line', async () => {
    const { tab } = await opened()
    const rows = within(tab.getByRole('table', { name: 'Charges by part' })).getAllByRole('row')
    expect(rows.map((row) => [...row.children].map((cell) => cell.textContent))).toEqual([
      ['Charge', 'Paid', 'Share of the charges'],
      ['STT', '₹60.00', '75.0%'],
      ['GST', '₹20.00', '25.0%'],
    ])
  })

  it('gives slippage in three figures, and reads its detail only when it is asked for', async () => {
    const { tab, sent } = await opened()
    const facts = within(tab.getByLabelText('Slippage in short')).getAllByRole('group')
    expect(facts).toHaveLength(3)
    const asked = () => sent.some((each) => each.path === `${RUN}/slippage?adjustment=base`)
    expect(asked()).toBe(false)
    await userEvent.click(tab.getByRole('button', { name: /^Show slippage by leg/ }))
    expect(await tab.findByRole('table', { name: 'The worst fills' })).toBeInTheDocument()
    expect(asked()).toBe(true)
    await userEvent.click(tab.getByRole('button', { name: /^Hide slippage by leg/ }))
    expect(tab.queryByRole('table', { name: 'The worst fills' })).not.toBeInTheDocument()
  })
})

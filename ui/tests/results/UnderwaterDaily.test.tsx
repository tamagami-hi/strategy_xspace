import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { dailyCurve } from '../../src/charts/curve'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DAY } from './fixtures'
import { RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const NETS = [10, -10, 50, -30, 20, 5, 10]
const DAYS = NETS.map((net, at) => ({ ...DAY, date: `2026-10-${12 + at}`, net_pnl_paise: net, kept: true }))
const HIDING = [10, 0, 55].map((equity, at) => ({ ts: Date.UTC(2026, 9, 12 + at), date: `2026-10-${12 + at}`, equity_paise: equity }))

function heights(card: HTMLElement) {
  const line = card.querySelector('polyline')?.getAttribute('points') ?? ''
  return line.split(' ').map((pair) => Number(pair.split(',')[1]))
}

async function risk(days: object[]) {
  const thinned = { points_total: 648_750, days_per_step: 3 }
  renderAt(
    '/runs/r1',
    runRoutes({
      [`GET ${RUN}/daily?adjustment=base`]: json({ view: 'base', days }),
      [`GET ${RUN}/equity?adjustment=base`]: json({ view: 'base', resolution: 'downsampled', points: HIDING, thinned }),
    }),
  )
  await userEvent.click(await screen.findByRole('tab', { name: 'Risk and confidence' }))
  const card = await screen.findByRole('region', { name: 'Below the best so far' })
  await within(card).findByRole('img', { name: 'Below the best so far' })
  return card
}

describe("the curve below the best so far", () => {
  it('shows each day below the peak of the days, whatever points a thinned curve holds', async () => {
    const drawn = heights(await risk(DAYS))
    expect(drawn).toHaveLength(NETS.length)
    const deepest = Math.max(...drawn)
    expect(drawn.indexOf(deepest)).toBe(3)
    expect(drawn.map((height) => Math.round(((height - drawn[0]) / (deepest - drawn[0])) * 30))).toEqual([0, 10, 0, 30, 10, 5, 0])
  })

  it('leaves out a day the filters removed and stops at the first kept day with no net', async () => {
    const days = [
      { date: '2026-10-12', kept: true, net_pnl_paise: 10 },
      { date: '2026-10-13', kept: false, net_pnl_paise: null },
      { date: '2026-10-14', kept: true, net_pnl_paise: -4 },
      { date: '2026-10-15', kept: true, net_pnl_paise: null },
      { date: '2026-10-16', kept: true, net_pnl_paise: 9 },
    ]
    expect(dailyCurve(days)).toEqual([
      { date: '2026-10-12', equity_paise: 10 },
      { date: '2026-10-14', equity_paise: 6 },
      { date: '2026-10-15', equity_paise: null },
      { date: '2026-10-16', equity_paise: null },
    ])
  })
})

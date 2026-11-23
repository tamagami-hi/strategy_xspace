import { screen, within } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { resetCharts } from './plotting'
import { RUN, runRoutes } from './serveRun'
import { ANALYSIS, DONE, FIGURE, LISTED, REPORT, RUN_WITH, openAnalysis } from './statistics'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const item = { value: 72_800, n: 2, ci: null, method: 'a method', params: {}, seed: null, unit: '₹' }
const items = { 'later.first': item, 'later.second': { ...item, value: null, needs: "every held day's margin" } }
const LEFT = { ...DONE, kind: 'a_later_kind', figures: ['later_figure'], tables: ['later_table'] }
const ROUTES = {
  [`GET ${ANALYSIS}`]: json(LEFT),
  [`GET ${ANALYSIS}/report`]: json({ ...REPORT, items }),
  [`GET ${ANALYSIS}/figures/later_figure`]: json(FIGURE),
}

describe('an analysis of a kind a later release added, after a rollback', () => {
  beforeEach(resetCharts)

  it('opens beside its run, in words where there are any', async () => {
    const { region } = await openAnalysis({ [`GET ${RUN}`]: RUN_WITH([{ ...LISTED, kind: 'a_later_kind' }]), ...ROUTES })
    const table = await within(region).findByRole('table', { name: 'The analysis in numbers' })
    expect(within(table).getByText('₹72,800.00')).toBeInTheDocument()
    expect(within(table).getByText("needs every held day's margin")).toBeInTheDocument()
  })

  it('opens on its own page with its figure and its table', async () => {
    renderAt('/analyses/an1', { ...runRoutes({}), ...ROUTES })
    expect(await screen.findByRole('heading', { name: 'Analysis: a_later_kind' })).toBeInTheDocument()
    expect(await screen.findByRole('img', { name: 'later_figure' })).toBeInTheDocument()
    expect(await screen.findByRole('button', { name: 'Later table' })).toBeInTheDocument()
  })
})

import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { figureTitle } from '../../src/results/analysisLabels'
import { changes, held, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { LATE_LINE, lateRoutes } from './late'
import { drawn, resetCharts } from './plotting'
import { runRoutes } from './serveRun'
import { ANALYSIS, item, suiteRoutes } from './suite'
import { openPart, openTab } from './tabs'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const PATHS = ['exits_mtm_path', 'exits_premium_captured']
const COSTS = ['charts_costs', 'cost_sensitivity']
const RISK = ['montecarlo_fan', 'edge_stability_positions']
const ELSEWHERE = ['charts_dte_weekday', 'permutation']
const COPIES = ['charts_equity', 'charts_calendar', 'charts_monthly', 'distribution_histogram']
const FIGURES = [...PATHS, ...COSTS, ...RISK, ...ELSEWHERE, ...COPIES]
const ITEMS = { 'montecarlo.days.final_pnl': item(100), 'permutation.p_value': item(0.03, { unit: 'p-value' }) }
const ASK = 'Request the charts analysis'
const NOT_FOLLOWED = 'No trade of this view could be followed while it was open.'
const PARTIAL =
  'The full analysis of this view is partial. These parts failed, so nothing from them is shown: How far it could be luck (montecarlo); Stops, targets and premium (exits).'
const PLACES = [
  ['Paths and exits', () => openPart('Paths and exits')],
  ['When it works', () => openTab('When it works')],
  ['Risk and confidence', () => openTab('Risk and confidence')],
  ['Costs and margin', () => openTab('Costs and margin')],
  ['All figures', () => openTab('All figures')],
] as const

function regions(panel: HTMLElement) {
  return within(panel)
    .queryAllByRole('img')
    .map((each) => each.getAttribute('aria-label'))
}

describe('the charts of the full analysis, each on the tab that asks its question', () => {
  beforeEach(resetCharts)

  it('draws each chart once, and none that the page draws itself', async () => {
    renderAt('/runs/r1', runRoutes(suiteRoutes({ figures: FIGURES, items: ITEMS })))
    const seen: string[] = []
    const shown = async (panel: Promise<HTMLElement>, names: string[]) => {
      const found = await panel
      for (const name of names) {
        expect(await within(found).findByRole('img', { name: figureTitle(name) })).toBeInTheDocument()
      }
      seen.push(...regions(found).filter((each) => each !== null))
    }
    await shown(openPart('Paths and exits'), PATHS)
    await shown(openTab('Costs and margin'), COSTS)
    await shown(openTab('Risk and confidence'), RISK)
    await shown(openTab('All figures'), ELSEWHERE)
    const titles = FIGURES.map(figureTitle)
    const counted = titles.map((title) => seen.filter((each) => each === title).length)
    expect(counted).toEqual(FIGURES.map((name) => (COPIES.includes(name) ? 0 : 1)))
  })

  it("draws how far trades went as a share of the premium, and an older report's in rupees", async () => {
    renderAt('/runs/r1', runRoutes(suiteRoutes({ figures: ['charts_mae_mfe_credit', 'charts_mae_mfe'] })))
    const panel = await openPart('Paths and exits')
    await waitFor(() => expect(regions(panel)).toEqual([figureTitle('charts_mae_mfe_credit')]))
  })

  it("still draws an older report's only chart of it", async () => {
    renderAt('/runs/r1', runRoutes(suiteRoutes({ figures: ['charts_mae_mfe'] })))
    const panel = await openPart('Paths and exits')
    await waitFor(() => expect(regions(panel)).toEqual([figureTitle('charts_mae_mfe')]))
  })

  it('says once where the charts come from before they are worked out, and lets the owner ask', async () => {
    const { sent } = renderAt(
      '/runs/r1',
      runRoutes({ 'POST /api/v1/analyses': json({ analysis_id: 'an2', job_id: 'j2', starts_after_ts: null }, 202) }),
    )
    const panel = within(await openPart('Paths and exits'))
    expect(panel.getByText(/^How trades moved while they were open comes from the full analysis/)).toBeInTheDocument()
    await userEvent.click(panel.getByRole('button', { name: ASK }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ subject_kind: 'run', subject_ids: ['r1'], kind: 'full', parameters: {} })
    expect(await panel.findByText('analysis requested')).toBeInTheDocument()
  })

  it("draws from the view's newest finished full analysis, not one that failed", async () => {
    const failed = (id: string) => ({ analysis_id: id, adjustment_id: null, kind: 'full', status: 'failed' })
    const done = { analysis_id: 'an1', adjustment_id: null, kind: 'full', status: 'done' }
    renderAt(
      '/runs/r1',
      runRoutes(suiteRoutes({ figures: PATHS, detail: { analyses: [failed('an0'), done, failed('an3')] } })),
    )
    const panel = await openPart('Paths and exits')
    expect(await within(panel).findByRole('img', { name: figureTitle(PATHS[0]) })).toBeInTheDocument()
  })

  it('says a queued analysis will draw them, and offers a grantee no request', async () => {
    renderAt('/runs/r1', runRoutes(suiteRoutes({ status: 'queued', detail: { shared_by: 'ben' } })))
    const panel = within(await openPart('Paths and exits'))
    expect(await panel.findByText(/from the full analysis of this view: analysis queued/)).toBeInTheDocument()
    expect(panel.queryByRole('button', { name: ASK })).not.toBeInTheDocument()
  })

  it("says why no chart was drawn when the view's net profit is unknown", async () => {
    renderAt('/runs/r1', runRoutes({ ...lateRoutes(), ...suiteRoutes({}) }))
    const costs = within(await openTab('Costs and margin'))
    expect(await costs.findByText(`Not drawn: ${LATE_LINE}`)).toBeInTheDocument()
    expect(drawn.map((each) => each.label)).not.toContain(figureTitle('charts_costs'))
  })

  it('says plainly when no trade could be followed', async () => {
    renderAt('/runs/r1', runRoutes(suiteRoutes({})))
    const panel = within(await openPart('Paths and exits'))
    expect(await panel.findByText(NOT_FOLLOWED)).toBeInTheDocument()
  })

  it('says it is reading while the analysis is read, never that no trade could be followed', async () => {
    renderAt('/runs/r1', { ...runRoutes(suiteRoutes({})), [`GET ${ANALYSIS}`]: held().route })
    const panel = within(await openPart('Paths and exits'))
    expect(await panel.findByText('Reading the full analysis of this view…')).toBeInTheDocument()
    expect(panel.queryByText(NOT_FOLLOWED)).not.toBeInTheDocument()
  })

  it.each(PLACES)('shows a failed read of the analysis on %s, and claims nothing from it', async (_, open) => {
    renderAt('/runs/r1', runRoutes({ ...suiteRoutes({}), [`GET ${ANALYSIS}`]: json({ error: { code: 'refused', message: 'no' } }, 403) }))
    const panel = within(await open())
    expect((await panel.findAllByText(/^The full analysis could not be read/)).length).toBe(1)
    expect(panel.queryByText(NOT_FOLLOWED)).not.toBeInTheDocument()
  })

  it.each(PLACES)('names the parts of a partial report that failed on %s', async (_, open) => {
    renderAt('/runs/r1', runRoutes(suiteRoutes({ items: ITEMS, failed: ['montecarlo', 'exits'] })))
    const panel = within(await open())
    expect(await panel.findByText(PARTIAL)).toBeInTheDocument()
  })

  it('does not say that no trade could be followed when that part of the analysis failed', async () => {
    renderAt('/runs/r1', runRoutes(suiteRoutes({ failed: ['exits'] })))
    const panel = within(await openPart('Paths and exits'))
    await panel.findByText(/^The full analysis of this view is partial/)
    expect(panel.queryByText(NOT_FOLLOWED)).not.toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })
})

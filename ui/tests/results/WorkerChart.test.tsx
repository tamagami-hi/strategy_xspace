import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DETAIL } from './fixtures'
import { LATE_LINE, lateRoutes } from './late'
import { drawn, resetCharts } from './plotting'
import { RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const ANALYSIS = '/api/v1/analyses/an1'
const FIGURE = { data: [{ type: 'bar', x: [1] }], layout: {} }
const CHARTS = [
  'charts_equity',
  'charts_underwater',
  'charts_calendar',
  'charts_monthly',
  'charts_mae_mfe',
  'charts_costs',
  'charts_dte_weekday',
  'charts_weekday',
  'charts_time_of_day',
  'charts_leg',
]
const DONE = {
  id: 'an1',
  status: 'done',
  kind: 'full',
  subject_kind: 'run',
  subject_ids: ['r1'],
  adjustment_id: null,
  parameters: {},
  seed: '1',
  starts_after_ts: null,
  summary: { status: 'complete' },
  figures: [...CHARTS, 'permutation'],
  tables: [],
}
const REPORT = {
  status: 'complete',
  items: {
    'charts.days': { value: 7, n: 7, ci: null, method: 'days', seed: null, unit: 'days' },
    'permutation.p_value': { value: 0.03, n: 7, ci: null, method: 'sign flip', seed: null, unit: 'p-value' },
  },
  failed: [],
  missing: {},
}

function figures() {
  return Object.fromEntries([...CHARTS, 'permutation'].map((name) => [`GET ${ANALYSIS}/figures/${name}`, json(FIGURE)]))
}

function drawnRun(extra = {}) {
  return runRoutes({
    [`GET ${RUN}`]: json({
      ...DETAIL,
      analyses: [{ analysis_id: 'an1', adjustment_id: null, kind: 'full', status: 'done' }],
    }),
    [`GET ${ANALYSIS}`]: json(DONE),
    [`GET ${ANALYSIS}/report`]: json(REPORT),
    ...figures(),
    ...extra,
  })
}

async function tab(name: string) {
  await userEvent.click(await screen.findByRole('tab', { name }))
  return screen.findByRole('tabpanel', { name })
}

describe("the worker's charts, each in its category", () => {
  beforeEach(resetCharts)

  it('puts each worker chart in the section whose numbers it illustrates, once, in a card with a line', async () => {
    renderAt('/runs/r1', drawnRun())
    const performance = await tab('Performance')
    const returns = within(performance).getByRole('region', { name: 'Returns' })
    for (const name of ['Calendar', 'Return histogram', 'Monthly P&L']) {
      expect(within(returns).getByRole('region', { name })).toBeInTheDocument()
    }
    expect(
      within(within(returns).getByRole('region', { name: 'Monthly P&L' })).getByText('The net P&L of each month.'),
    ).toBeInTheDocument()
    expect(await within(returns).findByRole('img', { name: 'Monthly P&L' })).toBeInTheDocument()
    expect(within(performance).getByRole('region', { name: 'Trade statistics' })).toContainElement(
      within(performance).getByRole('region', { name: 'MAE against MFE' }),
    )
    expect(within(performance).getByRole('region', { name: 'Costs' })).toContainElement(
      within(performance).getByRole('region', { name: 'From gross to net' }),
    )
    const risk = await tab('Risk')
    const underwater = within(within(risk).getByRole('region', { name: 'Drawdowns' })).getByRole('region', {
      name: 'Underwater',
    })
    await waitFor(() => expect(drawn.map((each) => each.label)).toContain('Underwater'))
    expect(within(underwater).getAllByRole('img', { name: 'Underwater' })).toHaveLength(1)
    const breakdowns = await tab('Breakdowns')
    expect(within(breakdowns).getByRole('region', { name: 'DTE by weekday' })).toBeInTheDocument()
  })

  it("draws a newer report's MAE and MFE as a share of the credit, and an older report's in rupees", async () => {
    const newer = [...CHARTS.filter((name) => name !== 'charts_mae_mfe'), 'charts_mae_mfe_credit']
    renderAt(
      '/runs/r1',
      drawnRun({
        [`GET ${ANALYSIS}`]: json({ ...DONE, figures: newer }),
        [`GET ${ANALYSIS}/figures/charts_mae_mfe_credit`]: json(FIGURE),
      }),
    )
    const performance = await tab('Performance')
    const statistics = within(performance).getByRole('region', { name: 'Trade statistics' })
    const card = await within(statistics).findByRole('region', { name: 'MAE and MFE, % of credit' })
    expect(await within(card).findByRole('img', { name: 'MAE and MFE, % of credit' })).toBeInTheDocument()
    expect(within(statistics).queryByRole('region', { name: 'MAE against MFE' })).not.toBeInTheDocument()
  })

  it('keeps the time-of-entry and by-leg charts, which the app does not draw, in Breakdowns', async () => {
    renderAt('/runs/r1', drawnRun())
    const breakdowns = await tab('Breakdowns')
    for (const name of ['By time of entry', 'By leg']) {
      const card = within(breakdowns).getByRole('region', { name })
      expect(await within(card).findByRole('img', { name })).toBeInTheDocument()
    }
  })

  it("draws a newer report's breakdowns as means with intervals, and an older report's as sums", async () => {
    const means = ['charts_time_of_day_mean', 'charts_leg_mean']
    const newer = [...CHARTS.filter((name) => name !== 'charts_time_of_day' && name !== 'charts_leg'), ...means]
    renderAt(
      '/runs/r1',
      drawnRun({
        [`GET ${ANALYSIS}`]: json({ ...DONE, figures: newer }),
        ...Object.fromEntries(means.map((name) => [`GET ${ANALYSIS}/figures/${name}`, json(FIGURE)])),
      }),
    )
    const breakdowns = await tab('Breakdowns')
    for (const name of ['By time of entry, mean', 'By leg, mean']) {
      const card = within(breakdowns).getByRole('region', { name })
      expect(await within(card).findByRole('img', { name })).toBeInTheDocument()
    }
    expect(within(breakdowns).queryByRole('region', { name: 'By leg' })).not.toBeInTheDocument()
  })

  it("shows no time-of-entry card for a report that holds neither of its charts, the entry analysis's taking its place", async () => {
    const newer = [...CHARTS.filter((name) => name !== 'charts_time_of_day' && name !== 'charts_leg'), 'charts_leg_mean']
    renderAt(
      '/runs/r1',
      drawnRun({
        [`GET ${ANALYSIS}`]: json({ ...DONE, figures: newer }),
        [`GET ${ANALYSIS}/figures/charts_leg_mean`]: json(FIGURE),
      }),
    )
    const breakdowns = await tab('Breakdowns')
    const card = within(breakdowns).getByRole('region', { name: 'By leg, mean' })
    expect(await within(card).findByRole('img', { name: 'By leg, mean' })).toBeInTheDocument()
    for (const name of ['By time of entry', 'By time of entry, mean']) {
      expect(within(breakdowns).queryByRole('region', { name })).not.toBeInTheDocument()
    }
  })

  it('leaves the Statistics tab its statistical groups and no Charts group, and the app its own equity and calendar', async () => {
    renderAt('/runs/r1', drawnRun())
    const statistics = await tab('Statistics')
    expect(await within(statistics).findAllByRole('region', { name: 'Is the edge real' })).toHaveLength(2)
    await within(statistics).findByRole('img', { name: 'Permutation test' })
    expect(within(statistics).queryByRole('region', { name: 'Charts' })).not.toBeInTheDocument()
    expect(within(statistics).queryByText('Days drawn')).not.toBeInTheDocument()
    expect(drawn.map((each) => each.label)).not.toContain('Equity')
    expect(drawn.map((each) => each.label)).not.toContain('Calendar')
  })

  it('says a chart not yet drawn, and lets the owner ask for the analysis that draws it', async () => {
    const { sent } = renderAt(
      '/runs/r1',
      runRoutes({ 'POST /api/v1/analyses': json({ analysis_id: 'an2', job_id: 'j2', starts_after_ts: null }, 202) }),
    )
    const performance = await tab('Performance')
    const monthly = within(performance).getByRole('region', { name: 'Monthly P&L' })
    expect(within(monthly).getByText('Not drawn yet: the full analysis of this view draws it.')).toBeInTheDocument()
    await userEvent.click(within(monthly).getByRole('button', { name: 'Request the charts analysis' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ subject_kind: 'run', subject_ids: ['r1'], kind: 'full', parameters: {} })
    expect(await within(monthly).findByText('analysis requested')).toBeInTheDocument()
    const risk = await tab('Risk')
    expect(within(risk).getByRole('img', { name: 'Underwater' })).toBeInTheDocument()
  })

  it("draws from the view's newest finished full analysis, not an older one that failed", async () => {
    renderAt(
      '/runs/r1',
      drawnRun({
        [`GET ${RUN}`]: json({
          ...DETAIL,
          analyses: [
            { analysis_id: 'an0', adjustment_id: null, kind: 'full', status: 'failed' },
            { analysis_id: 'an1', adjustment_id: null, kind: 'full', status: 'done' },
            { analysis_id: 'an3', adjustment_id: null, kind: 'full', status: 'failed' },
          ],
        }),
        'GET /api/v1/analyses/an0': json({ ...DONE, id: 'an0', status: 'failed', figures: [] }),
        'GET /api/v1/analyses/an3': json({ ...DONE, id: 'an3', status: 'failed', figures: [] }),
      }),
    )
    const performance = await tab('Performance')
    const monthly = within(performance).getByRole('region', { name: 'Monthly P&L' })
    expect(await within(monthly).findByRole('img', { name: 'Monthly P&L' })).toBeInTheDocument()
    expect(within(monthly).queryByText(/Not drawn yet/)).not.toBeInTheDocument()
  })

  it('follows the newest full analysis while none has finished', async () => {
    renderAt(
      '/runs/r1',
      runRoutes({
        [`GET ${RUN}`]: json({
          ...DETAIL,
          analyses: [
            { analysis_id: 'an0', adjustment_id: null, kind: 'full', status: 'failed' },
            { analysis_id: 'an1', adjustment_id: null, kind: 'full', status: 'queued' },
          ],
        }),
        'GET /api/v1/analyses/an0': json({ ...DONE, id: 'an0', status: 'failed', figures: [] }),
        [`GET ${ANALYSIS}`]: json({ ...DONE, status: 'queued', figures: [] }),
      }),
    )
    const performance = await tab('Performance')
    const monthly = within(performance).getByRole('region', { name: 'Monthly P&L' })
    expect(await within(monthly).findByText('Drawn by the analysis of this view: analysis queued')).toBeInTheDocument()
  })

  it('says a queued analysis will draw it, and offers a grantee no request', async () => {
    renderAt(
      '/runs/r1',
      runRoutes({
        [`GET ${RUN}`]: json({
          ...DETAIL,
          shared_by: 'ben',
          analyses: [{ analysis_id: 'an1', adjustment_id: null, kind: 'full', status: 'queued' }],
        }),
        [`GET ${ANALYSIS}`]: json({ ...DONE, status: 'queued', figures: [] }),
      }),
    )
    const performance = await tab('Performance')
    const monthly = within(performance).getByRole('region', { name: 'Monthly P&L' })
    expect(await within(monthly).findByText('Drawn by the analysis of this view: analysis queued')).toBeInTheDocument()
    expect(within(performance).queryByRole('button', { name: 'Request the charts analysis' })).not.toBeInTheDocument()
  })

  it("says why a chart was not drawn when the view's net P&L is unknown", async () => {
    renderAt(
      '/runs/r1',
      drawnRun({
        ...lateRoutes(),
        [`GET ${ANALYSIS}`]: json({ ...DONE, figures: ['permutation'] }),
      }),
    )
    const performance = await tab('Performance')
    const monthly = within(performance).getByRole('region', { name: 'Monthly P&L' })
    expect(await within(monthly).findByText(`Not drawn: ${LATE_LINE}`)).toBeInTheDocument()
    expect(within(performance).queryByText('The analysis of this view drew no such chart.')).not.toBeInTheDocument()
  })

  it('says the analysis drew no such chart when it ended without it, and shows equity as % of capital only with capital', async () => {
    renderAt(
      '/runs/r1',
      drawnRun({
        [`GET ${RUN}`]: json({
          ...DETAIL,
          capital_paise: 50000000,
          analyses: [{ analysis_id: 'an1', adjustment_id: null, kind: 'full', status: 'done' }],
        }),
      }),
    )
    const overview = await screen.findByRole('tabpanel', { name: 'Overview' })
    const percent = await within(overview).findByRole('region', { name: 'Equity, % of capital' })
    expect(await within(percent).findByText('The analysis of this view drew no such chart.')).toBeInTheDocument()
  })
})

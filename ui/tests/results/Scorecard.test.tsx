import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DETAIL } from './fixtures'
import { resetCharts } from './plotting'
import { RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const FULL = '/api/v1/analyses/f1'
const MARGIN = '/api/v1/analyses/m1'
const RULE = 'enough once the days run reach the minimum track record length'
const FULL_ROW = { analysis_id: 'f1', adjustment_id: null, kind: 'full', status: 'done' }
const MARGIN_ROW = { analysis_id: 'm1', adjustment_id: null, kind: 'margin', status: 'done' }

function detail(kind: string) {
  return {
    id: kind === 'full' ? 'f1' : 'm1',
    status: 'done',
    kind,
    subject_kind: 'run',
    subject_ids: ['r1'],
    adjustment_id: null,
    parameters: {},
    seed: '1',
    starts_after_ts: null,
    summary: null,
    figures: [],
    tables: [],
  }
}

function item(patch: object) {
  return { value: null, n: 60, ci: null, method: 'a method', params: {}, seed: null, unit: 'paise', ...patch }
}

function report(items: object) {
  return { status: 'complete', failed: [], missing: {}, items }
}

const SCORED = report({
  'scorecard.net_pnl': item({ value: 1_234_500 }),
  'scorecard.sharpe': item({ value: 1.75, ci: [0.4, 3.1], unit: 'annualised', seed: '1' }),
  'scorecard.calmar': item({ value: 3.25, ci: [1.1, 9.5], unit: 'annualised', params: { sessions: 60 } }),
  'scorecard.max_drawdown': item({ value: 456_700 }),
  'scorecard.psr_0': item({ value: 0.91, unit: 'probability' }),
  'scorecard.min_trl': item({ value: 40, unit: 'days', params: { days_run: 60 } }),
  'scorecard.sessions': item({ value: 60, unit: 'days' }),
  'scorecard.enough_data': item({ value: 1, unit: 'flag', params: { rule: RULE, days_run: 60 } }),
})

function opened(routes: Record<string, unknown>, analyses: object[] = [FULL_ROW, MARGIN_ROW]) {
  renderAt('/runs/r1', runRoutes({ [`GET ${RUN}`]: json({ ...DETAIL, analyses }), ...routes } as never))
  return async () => {
    await userEvent.click(await screen.findByRole('tab', { name: 'Performance' }))
    return screen.findByRole('region', { name: 'Scorecard' })
  }
}

async function cellsOf(region: HTMLElement) {
  const table = await within(region).findByRole('table', { name: 'Scorecard in numbers' })
  return (label: string) => {
    const row = within(table).getByRole('cell', { name: label }).closest('tr') as HTMLElement
    return within(row)
      .getAllByRole('cell')
      .map((cell) => cell.textContent)
  }
}

describe("the performance tab's scorecard", () => {
  beforeEach(resetCharts)

  it('comes first, with Sharpe and Calmar in their intervals, the enough-data flag and its rule, and no Calmar on margin', async () => {
    const region = await opened({
      [`GET ${FULL}`]: json(detail('full')),
      [`GET ${FULL}/report`]: json(SCORED),
      [`GET ${MARGIN}/report`]: json(
        report({
          'margin.return_on_peak_margin': item({ value: 0.0412, unit: 'ratio' }),
          'margin.sharpe_on_peak_margin': item({ value: 1.5, unit: 'annualised', params: { rate_deducted: true } }),
          'margin.calmar_on_peak_margin': item({ value: 3.25, unit: 'annualised' }),
        }),
      ),
    })()
    const cells = await cellsOf(region)
    expect(cells('Sharpe on the peak margin')[1]).toBe('1.5 annualised')
    const table = within(region).getByRole('table', { name: 'Scorecard in numbers' })
    expect(within(table).queryByRole('cell', { name: /calmar_on_peak_margin|Calmar on the peak margin/ })).toBeNull()
    expect(cells('Sharpe, block bootstrap 95% interval')[1]).toBe('1.75 annualised')
    expect(cells('Sharpe, block bootstrap 95% interval')[3]).toContain('0.4')
    expect(cells('Calmar, block bootstrap 95% interval')[1]).toBe('3.25 annualised')
    expect(cells('Enough data')[1]).toBe('yes')
    expect(cells('Return on the peak margin')[1]).toBe('4.12%')
    expect(within(region).getByText(`Enough data: ${RULE}.`)).toBeInTheDocument()
    const headings = screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent)
    expect(headings[0]).toBe('Scorecard')
  })

  it("reads the known days' return on margin when the whole one is unknown", async () => {
    const margin = report({
      'margin.return_on_peak_margin': item({ needs: "every held day's margin", unit: 'ratio' }),
      'margin.return_on_peak_margin_known_days': item({ value: 0.0175, unit: 'ratio' }),
    })
    const region = await opened({
      [`GET ${FULL}`]: json(detail('full')),
      [`GET ${FULL}/report`]: json(SCORED),
      [`GET ${MARGIN}/report`]: json(margin),
    })()
    const cells = await cellsOf(region)
    expect(cells("Whole net P&L over the known days' peak margin")[1]).toBe('1.75%')
  })

  it('says where the return on margin comes from when no margin was worked out', async () => {
    const region = await opened(
      { [`GET ${FULL}`]: json(detail('full')), [`GET ${FULL}/report`]: json(SCORED) },
      [FULL_ROW],
    )()
    await cellsOf(region)
    expect(within(region).getByText(/no margin has been worked out for this view/)).toBeInTheDocument()
  })

  it('says an older report has none, and that the full analysis gives it when there is none', async () => {
    const older = await opened({
      [`GET ${FULL}`]: json(detail('full')),
      [`GET ${FULL}/report`]: json(report({ 'bootstrap.net_pnl': item({ value: 1 }) })),
    })()
    expect(await within(older).findByText(/older than the scorecard/)).toBeInTheDocument()
  })

  it('says the full analysis gives it when the view has none', async () => {
    const region = await opened({}, [])()
    expect(within(region).getByText(/Given by the full analysis of this view/)).toBeInTheDocument()
  })
})

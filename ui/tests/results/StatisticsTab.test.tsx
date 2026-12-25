import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { CLOSED, renderAt } from '../support/routed'
import { DETAIL, metrics } from './fixtures'
import { drawn, resetCharts } from './plotting'
import { RUN, runRoutes, viewRoutes } from './serveRun'
import { ANALYSIS, CLOSE, DONE, FIGURE, LISTED, REPORT, RUN_WITH, openAnalysis } from './statistics'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const OTHER = { ...LISTED, kind: 'monte_carlo' }

function rowOf(table: HTMLElement, label: string) {
  return within(table).getByRole('cell', { name: label }).closest('tr') as HTMLElement
}

describe('the analyses of a view', () => {
  beforeEach(resetCharts)

  it('says "analysis queued" with when it starts, until it is done', async () => {
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([{ ...LISTED, status: 'queued' }]),
      [`GET ${ANALYSIS}`]: json({ ...DONE, status: 'queued', starts_after_ts: CLOSE, figures: [], tables: [] }),
    })
    expect(await within(region).findByText('analysis queued, starts after 15:40')).toBeInTheDocument()
    expect(within(region).queryByRole('img')).not.toBeInTheDocument()
  })

  it('takes when it starts from the market while the analysis says nothing', async () => {
    const { region } = await openAnalysis({
      'GET /api/v1/market/status': json({ ...CLOSED, queued_work_starts_ts: CLOSE }),
      [`GET ${RUN}`]: RUN_WITH([{ ...LISTED, status: 'queued' }]),
      [`GET ${ANALYSIS}`]: json({ ...DONE, status: 'queued', figures: [], tables: [] }),
    })
    expect(await within(region).findByText('analysis queued, starts after 15:40')).toBeInTheDocument()
  })

  it('says a read that failed, not the status the run listed', async () => {
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([{ ...LISTED, status: 'queued' }]),
      [`GET ${ANALYSIS}`]: json({ error: { code: 'internal', message: 'the read failed' } }, 500),
    })
    expect(await within(region).findByRole('alert')).toHaveTextContent(
      'The analysis could not be read: the read failed',
    )
    expect(region).not.toHaveTextContent('analysis queued')
  })

  it('says a cancelled analysis was cancelled, offers it again, and draws nothing', async () => {
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([{ ...LISTED, status: 'cancelled' }]),
      [`GET ${ANALYSIS}`]: json({ ...DONE, status: 'cancelled', figures: [], tables: [] }),
    })
    expect(await within(region).findByRole('alert')).toHaveTextContent('The analysis was cancelled')
    expect(within(region).getByRole('button', { name: 'Analyse again' })).toBeEnabled()
    expect(within(region).queryByRole('table')).not.toBeInTheDocument()
  })

  it('writes an item in rupees to the paisa, the unit after it kept', async () => {
    const items = {
      'attribution.vega': { value: -6300.27, n: 1, ci: null, method: 'vega', seed: null, unit: '₹' },
      'attribution.daily': { value: 55.33, n: 1, ci: [-1.5, 60.1], method: 'daily', seed: null, unit: '₹ per day' },
    }
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([OTHER]),
      [`GET ${ANALYSIS}`]: json({ ...DONE, figures: [] }),
      [`GET ${ANALYSIS}/report`]: json({ ...REPORT, items }),
    })
    const table = await within(region).findByRole('table', { name: 'Volatility and where profit came from in numbers' })
    const cells = (name: string) =>
      within(rowOf(table, name))
        .getAllByRole('cell')
        .map((cell) => cell.textContent)
    expect(cells('From volatility (vega)')[1]).toBe('-₹6,300.27')
    expect(rowOf(table, 'From volatility (vega)').querySelector('td')).toHaveAttribute('title', 'attribution.vega')
    expect(cells('attribution.daily').slice(1, 4)).toEqual(['₹55.33 per day', '1', '-₹1.50 to ₹60.10 per day'])
  })

  describe('the risk of ruin (ANA-8)', () => {
    const RUIN = 'monte_carlo.ruin'
    const METHOD = 'share of resampled paths'
    const report = (item: object) => ({
      ...REPORT,
      items: { [RUIN]: { value: 0.1, n: 61, ci: null, method: METHOD, seed: null, unit: 'probability', ...item } },
    })
    const cells = async (item: object) => {
      const { region } = await openAnalysis({
        [`GET ${RUN}`]: RUN_WITH([OTHER]),
        [`GET ${ANALYSIS}`]: json({ ...DONE, figures: [] }),
        [`GET ${ANALYSIS}/report`]: json(report(item)),
      })
      const table = await within(region).findByRole('table', { name: 'The analysis in numbers' })
      return within(rowOf(table, RUIN))
        .getAllByRole('cell')
        .map((cell) => cell.textContent)
    }

    it('names the level the strategy set', async () => {
      expect((await cells({ params: { paths: 1000, ruin_level: 0.25 } }))[4]).toBe(
        `${METHOD}; ruin at a loss of 25% of capital`,
      )
    })

    it('names equity reaching zero when the strategy set none', async () => {
      expect((await cells({ params: { paths: 1000, ruin_level: 1 } }))[4]).toBe(
        `${METHOD}; ruin at equity reaching zero`,
      )
    })

    it('says a number is unknown, with its reason, not a blank', async () => {
      expect((await cells({ value: null, params: { reason: 'a day of unknown P&L' } }))[1]).toBe(
        'unknown: a day of unknown P&L',
      )
    })

    it('says a number is unknown when no reason came with it', async () => {
      expect((await cells({ value: null, params: {} }))[1]).toBe('unknown')
    })

    it('says "needs capital" when the run has none, not a blank', async () => {
      expect((await cells({ value: null, needs: 'capital', params: { ruin_level: 1 } }))[1]).toBe('needs capital')
    })
  })

  it('says it is running while a worker has it', async () => {
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([{ ...LISTED, status: 'running' }]),
      [`GET ${ANALYSIS}`]: json({ ...DONE, status: 'running', figures: [], tables: [] }),
    })
    expect(await within(region).findByText('analysis running')).toBeInTheDocument()
  })

  it("draws each figure the worker returned and lists report.json's numbers with their intervals", async () => {
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([OTHER]),
      [`GET ${ANALYSIS}`]: json(DONE),
      [`GET ${ANALYSIS}/report`]: json(REPORT),
      [`GET ${ANALYSIS}/figures/permutation`]: json(FIGURE),
    })
    const table = await within(region).findByRole('table', { name: 'Is it more than luck? in numbers' })
    expect(
      within(table)
        .getAllByRole('columnheader')
        .map((header) => header.textContent),
    ).toEqual(['Figure', 'Value', 'Counted over', 'Likely range', 'How it is worked out', 'Seed'])
    const row = rowOf(table, 'Average day')
    expect(
      within(row)
        .getAllByRole('cell')
        .map((cell) => cell.textContent),
    ).toEqual([
      'Average day',
      '₹1,234.56 per day',
      '61',
      '₹1,000.00 to ₹1,500.00 per day',
      'mean of the daily net P&L',
      '',
    ])
    const pValue = rowOf(table, 'Chance that luck alone does this well')
    expect(
      within(pValue)
        .getAllByRole('cell')
        .map((cell) => cell.textContent),
    ).toEqual([
      'Chance that luck alone does this well',
      'p-value 0.0312',
      '61',
      '',
      'sign-flip permutation test',
      '123',
    ])
    expect(await within(region).findByRole('img', { name: 'Could luck alone do this?' })).toBeInTheDocument()
    expect(within(region).getByRole('heading', { name: 'Could luck alone do this?' })).toBeInTheDocument()
    expect(drawn.at(-1)?.figure).toEqual(FIGURE)
    expect(within(region).getByRole('link', { name: 'Open this analysis' })).toHaveAttribute('href', '/analyses/an1')
  })

  it('names what a partial report could not do', async () => {
    const report = {
      ...REPORT,
      status: 'partial',
      items: { ...REPORT.items, 'regimes.hmm': { value: null, error: 'ConvergenceError: no fit' } },
      failed: ['regimes'],
      missing: { figures: ['regimes'] },
    }
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([OTHER]),
      [`GET ${ANALYSIS}`]: json({ ...DONE, figures: [] }),
      [`GET ${ANALYSIS}/report`]: json(report),
    })
    expect(
      await within(region).findByText('This report is partial: regimes failed; figures not drawn: regimes'),
    ).toBeInTheDocument()
    const row = rowOf(within(region).getByRole('table', { name: 'By kind of market in numbers' }), 'Kinds of market (hidden Markov model)')
    expect(within(row).getAllByRole('cell')[1]).toHaveTextContent('ConvergenceError: no fit')
  })

  it('shows the reason an analysis failed and analyses it again', async () => {
    const failed = {
      ...DONE,
      status: 'failed',
      summary: { error: 'the child passed its memory limit' },
      parameters: { reps: 99 },
      figures: [],
      tables: [],
    }
    const { region, sent } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([{ ...LISTED, status: 'failed' }]),
      [`GET ${ANALYSIS}`]: json(failed),
      'POST /api/v1/analyses': json({ analysis_id: 'an2', job_id: 'j2', starts_after_ts: null }, 202),
    })
    expect(await within(region).findByRole('alert')).toHaveTextContent('the child passed its memory limit')
    await userEvent.click(within(region).getByRole('button', { name: 'Analyse again' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({
      subject_kind: 'run',
      subject_ids: ['r1'],
      kind: 'full',
      parameters: { reps: 99 },
      seed: '123',
    })
  })

  it("shows the adjustment's own analysis, and the base view's only under the base view", async () => {
    const { region } = await openAnalysis({
      ...viewRoutes('a1', 500, 2),
      [`GET ${RUN}`]: json({
        ...DETAIL,
        current_adjustment_id: 'a1',
        analyses: [LISTED, { analysis_id: 'an2', adjustment_id: 'a1', kind: 'full', status: 'queued' }],
      }),
      [`GET ${ANALYSIS}`]: json(DONE),
      'GET /api/v1/analyses/an2': json({
        ...DONE,
        id: 'an2',
        status: 'queued',
        adjustment_id: 'a1',
        figures: [],
        tables: [],
      }),
    })
    expect(await within(region).findByText('analysis queued')).toBeInTheDocument()
  })

  it("opens on the view's newest finished analysis, not an older one that failed", async () => {
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: json({
        ...DETAIL,
        analyses: [{ analysis_id: 'an0', adjustment_id: null, kind: 'full', status: 'failed' }, LISTED],
      }),
      'GET /api/v1/analyses/an0': json({ ...DONE, id: 'an0', status: 'failed', figures: [], tables: [] }),
      [`GET ${ANALYSIS}`]: json(DONE),
    })
    expect(await within(region).findByRole('link', { name: 'Open this analysis' })).toHaveAttribute('href', '/analyses/an1')
  })

  it('opens on the full analysis, not the margin worked out after it, and lists both', async () => {
    const margin = { analysis_id: 'an3', adjustment_id: null, kind: 'margin', status: 'done' }
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([LISTED, margin]),
      [`GET ${ANALYSIS}`]: json(DONE),
      'GET /api/v1/analyses/an3': json({ ...DONE, id: 'an3', kind: 'margin', figures: [], tables: [] }),
    })
    expect(await within(region).findByRole('link', { name: 'Open this analysis' })).toHaveAttribute('href', '/analyses/an1')
    const options = within(within(region).getByLabelText('Analysis')).getAllByRole('option')
    expect(options.map((option) => option.textContent)).toEqual(['full, done', 'margin, done'])
  })

  it('opens on the full analysis, not the attribution every run now works out after it', async () => {
    const attribution = { analysis_id: 'an4', adjustment_id: null, kind: 'attribution', status: 'done' }
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([LISTED, attribution]),
      [`GET ${ANALYSIS}`]: json(DONE),
      'GET /api/v1/analyses/an4': json({ ...DONE, id: 'an4', kind: 'attribution', figures: [], tables: [] }),
    })
    expect(await within(region).findByRole('link', { name: 'Open this analysis' })).toHaveAttribute('href', '/analyses/an1')
    const options = within(within(region).getByLabelText('Analysis')).getAllByRole('option')
    expect(options.map((option) => option.textContent)).toEqual(['full, done', 'attribution, done'])
  })

  it('opens on the margin when the view has no other analysis', async () => {
    const margin = { analysis_id: 'an3', adjustment_id: null, kind: 'margin', status: 'done' }
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([margin]),
      'GET /api/v1/analyses/an3': json({ ...DONE, id: 'an3', kind: 'margin', figures: [], tables: [] }),
    })
    expect(await within(region).findByRole('link', { name: 'Open this analysis' })).toHaveAttribute('href', '/analyses/an3')
  })

  it('says analysis queued, with its start, for an adjustment just applied', async () => {
    const applied = {
      adjustment_id: 'a1',
      settings: {
        slippage_pct_ppb: 15000000,
        slippage_scope: 'every_fill',
        vix: null,
        dte: null,
        weekdays: null,
        excluded_dates: null,
        regimes: null,
      },
      metrics: { ...metrics(0, 1), family_trials: 2 },
      trial_recorded: true,
      analysis_id: 'an9',
      analysis_starts_after_ts: CLOSE,
    }
    renderAt(
      '/runs/r1',
      runRoutes({
        ...viewRoutes('a1', 500, 2),
        [`POST ${RUN}/adjustments`]: json(applied, 201),
        'GET /api/v1/analyses/an9': json({
          ...DONE,
          id: 'an9',
          status: 'queued',
          adjustment_id: 'a1',
          figures: [],
          tables: [],
        }),
      }),
    )
    await userEvent.click(await screen.findByRole('button', { name: 'Adjust' }))
    await userEvent.type(await screen.findByLabelText('Slippage %'), '1.5')
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
    await screen.findByText("Recorded one more trial of the strategy's family: 2 trials")
    await userEvent.click(screen.getByRole('tab', { name: 'All figures' }))
    expect(await screen.findByText('analysis queued, starts after 15:40')).toBeInTheDocument()
  })

  it('offers a grantee the analysis but no request', async () => {
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: json({ ...DETAIL, shared_by: 'ben', analyses: [{ ...LISTED, status: 'queued' }] }),
      [`GET ${ANALYSIS}`]: json({ ...DONE, status: 'queued', figures: [], tables: [] }),
    })
    expect(await within(region).findByText('analysis queued')).toBeInTheDocument()
    expect(within(region).queryByRole('button', { name: 'Another analysis' })).not.toBeInTheDocument()
  })

  it('says a view with no analysis has none, never that one is queued, as a trial of a sweep has', async () => {
    const { region } = await openAnalysis({
      'GET /api/v1/market/status': json({ ...CLOSED, queued_work_starts_ts: CLOSE }),
    })
    expect(within(region).getByText('This view has no analysis.')).toBeInTheDocument()
    expect(region).not.toHaveTextContent('analysis queued')
    expect(within(region).getByRole('button', { name: 'Another analysis' })).toBeInTheDocument()
  })

  it('says the same of an adjustment that queued none', async () => {
    const applied = {
      adjustment_id: 'a1',
      settings: {
        slippage_pct_ppb: 15000000,
        slippage_scope: 'every_fill',
        vix: null,
        dte: null,
        weekdays: null,
        excluded_dates: null,
        regimes: null,
      },
      metrics: { ...metrics(0, 1), family_trials: 2 },
      trial_recorded: true,
      analysis_id: null,
      analysis_starts_after_ts: CLOSE,
    }
    renderAt('/runs/r1', runRoutes({ ...viewRoutes('a1', 500, 2), [`POST ${RUN}/adjustments`]: json(applied, 201) }))
    await userEvent.click(await screen.findByRole('button', { name: 'Adjust' }))
    await userEvent.type(await screen.findByLabelText('Slippage %'), '1.5')
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
    await screen.findByText("Recorded one more trial of the strategy's family: 2 trials")
    await userEvent.click(screen.getByRole('tab', { name: 'All figures' }))
    expect(await screen.findByText('This view has no analysis.')).toBeInTheDocument()
    expect(screen.queryByText(/analysis queued/)).not.toBeInTheDocument()
  })

  it('chooses between the analyses of a view', async () => {
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([
        OTHER,
        { analysis_id: 'an2', adjustment_id: null, kind: 'smile', status: 'queued' },
      ]),
      [`GET ${ANALYSIS}`]: json(DONE),
      [`GET ${ANALYSIS}/report`]: json(REPORT),
      [`GET ${ANALYSIS}/figures/permutation`]: json(FIGURE),
      'GET /api/v1/analyses/an2': json({ ...DONE, id: 'an2', status: 'queued', figures: [], tables: [] }),
    })
    await within(region).findByRole('table', { name: 'Is it more than luck? in numbers' })
    await userEvent.selectOptions(within(region).getByLabelText('Analysis'), 'an2')
    expect(await within(region).findByText('analysis queued')).toBeInTheDocument()
  })

  it('says a finished analysis could not be read when its route refuses it', async () => {
    const { region } = await openAnalysis({ [`GET ${RUN}`]: RUN_WITH([LISTED]) })
    expect(await within(region).findByRole('alert')).toHaveTextContent('The analysis could not be read: not found')
  })
})

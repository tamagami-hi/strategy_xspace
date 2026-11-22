import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { CLOSED, renderAt } from '../support/routed'
import { DETAIL, metrics } from './fixtures'
import { drawn, resetCharts } from './plotting'
import { RUN, runRoutes, viewRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const ANALYSIS = '/api/v1/analyses/an1'
const FIGURE = { data: [{ type: 'histogram', x: [1] }], layout: { title: { text: 'Null' } } }
const CLOSE = Date.parse('2026-10-19T15:40:00+05:30')
const REPORT = {
  status: 'complete',
  items: {
    'permutation.p_value': {
      value: 0.0312,
      n: 61,
      ci: null,
      method: 'sign-flip permutation test',
      seed: '123',
      unit: 'p-value',
    },
    'permutation.mean_daily_net_pnl': {
      value: 123456,
      n: 61,
      ci: [100000, 150000],
      method: 'mean of the daily net P&L',
      seed: null,
      unit: 'paise per day',
    },
  },
  failed: [],
  missing: {},
}
const DONE = {
  id: 'an1',
  status: 'done',
  kind: 'full',
  subject_kind: 'run',
  subject_ids: ['r1'],
  adjustment_id: null,
  parameters: {},
  seed: '123',
  starts_after_ts: null,
  summary: { status: 'complete' },
  figures: ['permutation'],
  tables: ['permutation'],
}
const LISTED = { analysis_id: 'an1', adjustment_id: null, kind: 'full', status: 'done' }
const RUN_WITH = (analyses: unknown[]) => json({ ...DETAIL, analyses })

async function openAnalysis(extra = {}) {
  const shown = renderAt('/runs/r1', runRoutes(extra))
  await userEvent.click(await screen.findByRole('tab', { name: 'Statistics' }))
  return { ...shown, region: await screen.findByRole('region', { name: 'Statistics' }) }
}

function rowOf(table: HTMLElement, label: string) {
  return within(table).getByRole('cell', { name: label }).closest('tr') as HTMLElement
}

async function requestForm(region: HTMLElement) {
  await userEvent.click(within(region).getByRole('button', { name: 'Another analysis' }))
  return within(await screen.findByRole('dialog', { name: 'Another analysis' })).getByRole('group', {
    name: 'Another analysis',
  })
}

describe('the statistics tab', () => {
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
      [`GET ${RUN}`]: RUN_WITH([LISTED]),
      [`GET ${ANALYSIS}`]: json({ ...DONE, figures: [] }),
      [`GET ${ANALYSIS}/report`]: json({ ...REPORT, items }),
    })
    const table = await within(region).findByRole('table', { name: 'Options in numbers' })
    const cells = (name: string) =>
      within(rowOf(table, name))
        .getAllByRole('cell')
        .map((cell) => cell.textContent)
    expect(cells('Vega P&L')[1]).toBe('-₹6,300.27')
    expect(rowOf(table, 'Vega P&L').querySelector('td')).toHaveAttribute('title', 'attribution.vega')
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
        [`GET ${RUN}`]: RUN_WITH([LISTED]),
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
      [`GET ${RUN}`]: RUN_WITH([LISTED]),
      [`GET ${ANALYSIS}`]: json(DONE),
      [`GET ${ANALYSIS}/report`]: json(REPORT),
      [`GET ${ANALYSIS}/figures/permutation`]: json(FIGURE),
    })
    const table = await within(region).findByRole('table', { name: 'Is the edge real in numbers' })
    expect(
      within(table)
        .getAllByRole('columnheader')
        .map((header) => header.textContent),
    ).toEqual(['Number', 'Value', 'Basis', 'Interval', 'Method', 'Seed'])
    const row = rowOf(table, 'Mean daily net P&L')
    expect(
      within(row)
        .getAllByRole('cell')
        .map((cell) => cell.textContent),
    ).toEqual([
      'Mean daily net P&L',
      '₹1,234.56 per day',
      '61',
      '₹1,000.00 to ₹1,500.00 per day',
      'mean of the daily net P&L',
      '',
    ])
    const pValue = rowOf(table, 'Mean daily net P&L, permutation p-value')
    expect(
      within(pValue)
        .getAllByRole('cell')
        .map((cell) => cell.textContent),
    ).toEqual([
      'Mean daily net P&L, permutation p-value',
      '0.0312 p-value',
      '61',
      '',
      'sign-flip permutation test',
      '123',
    ])
    expect(await within(region).findByRole('img', { name: 'Permutation test' })).toBeInTheDocument()
    expect(within(region).getByRole('heading', { name: 'Permutation test' })).toBeInTheDocument()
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
      [`GET ${RUN}`]: RUN_WITH([LISTED]),
      [`GET ${ANALYSIS}`]: json({ ...DONE, figures: [] }),
      [`GET ${ANALYSIS}/report`]: json(report),
    })
    expect(
      await within(region).findByText('This report is partial: regimes failed; figures not drawn: regimes'),
    ).toBeInTheDocument()
    const row = rowOf(within(region).getByRole('table', { name: 'Regimes in numbers' }), 'Regimes, hidden Markov model')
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
    await userEvent.click(screen.getByRole('tab', { name: 'Statistics' }))
    expect(await screen.findByText('analysis queued, starts after 15:40')).toBeInTheDocument()
  })

  it("lets the owner ask for another analysis in http-api §6's shape, and says when it starts", async () => {
    const { region, sent } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([LISTED]),
      [`GET ${ANALYSIS}`]: json(DONE),
      [`GET ${ANALYSIS}/report`]: json(REPORT),
      [`GET ${ANALYSIS}/figures/permutation`]: json(FIGURE),
      'POST /api/v1/analyses': json({ analysis_id: 'an2', job_id: 'j2', starts_after_ts: CLOSE }, 202),
    })
    const form = await requestForm(region)
    await userEvent.selectOptions(within(form).getByLabelText('Kind'), 'monte_carlo')
    await userEvent.type(within(form).getByLabelText('Seed'), '42')
    await userEvent.type(within(form).getByLabelText('Parameters, as JSON'), '{{"paths":1000}')
    await userEvent.click(within(form).getByRole('button', { name: 'Request the analysis' }))
    expect(await within(form).findByText('analysis requested, starts after 15:40')).toBeInTheDocument()
    expect(changes(sent)).toEqual([
      {
        method: 'POST',
        path: '/api/v1/analyses',
        csrf: 'the-csrf',
        body: {
          subject_kind: 'run',
          subject_ids: ['r1'],
          kind: 'monte_carlo',
          parameters: { paths: 1000 },
          seed: '42',
        },
      },
    ])
    expect(within(form).getByRole('link', { name: 'Open it' })).toHaveAttribute('href', '/analyses/an2')
  })

  it('asks for the attribution of the view shown, among the kinds, and says what it needs', async () => {
    const { region, sent } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([LISTED]),
      [`GET ${ANALYSIS}`]: json(DONE),
      [`GET ${ANALYSIS}/report`]: json(REPORT),
      [`GET ${ANALYSIS}/figures/permutation`]: json(FIGURE),
      'POST /api/v1/analyses': json({ analysis_id: 'an2', job_id: 'j2', starts_after_ts: CLOSE }, 202),
    })
    const form = await requestForm(region)
    expect(within(form).getByText(/Attribution reads the market again/)).toBeInTheDocument()
    await userEvent.selectOptions(within(form).getByLabelText('Kind'), 'attribution')
    await userEvent.click(within(form).getByRole('button', { name: 'Request the analysis' }))
    expect(await within(form).findByText('analysis requested, starts after 15:40')).toBeInTheDocument()
    expect(changes(sent)).toEqual([
      {
        method: 'POST',
        path: '/api/v1/analyses',
        csrf: 'the-csrf',
        body: { subject_kind: 'run', subject_ids: ['r1'], kind: 'attribution', parameters: {} },
      },
    ])
  })

  it('names the adjustment shown, and sends no seed or parameters it was not given', async () => {
    const { region, sent } = await openAnalysis({
      ...viewRoutes('a1', 500, 2),
      [`GET ${RUN}`]: json({ ...DETAIL, current_adjustment_id: 'a1' }),
      'POST /api/v1/analyses': json({ analysis_id: 'an2', job_id: 'j2', starts_after_ts: null }, 202),
    })
    const form = await requestForm(region)
    await userEvent.click(within(form).getByRole('button', { name: 'Request the analysis' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({
      subject_kind: 'run',
      subject_ids: ['r1'],
      adjustment_id: 'a1',
      kind: 'full',
      parameters: {},
    })
    expect(await within(form).findByText('analysis requested')).toBeInTheDocument()
  })

  it('asks for a smile by name and says it reads the market first', async () => {
    const { region, sent } = await openAnalysis({
      'POST /api/v1/analyses': json({ analysis_id: 'an2', job_id: 'j2', starts_after_ts: null }, 202),
    })
    const form = await requestForm(region)
    expect(within(form).getByText(/The smile reads each kept day of the chain again/)).toBeInTheDocument()
    await userEvent.selectOptions(within(form).getByLabelText('Kind'), 'smile')
    await userEvent.click(within(form).getByRole('button', { name: 'Request the analysis' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ subject_kind: 'run', subject_ids: ['r1'], kind: 'smile', parameters: {} })
  })

  it('refuses a seed or parameters it cannot send, before sending', async () => {
    const { region, sent } = await openAnalysis()
    const form = await requestForm(region)
    await userEvent.type(within(form).getByLabelText('Seed'), 'lucky')
    await userEvent.click(within(form).getByRole('button', { name: 'Request the analysis' }))
    expect(await within(form).findByRole('alert')).toHaveTextContent('Type the seed as a whole number')
    await userEvent.clear(within(form).getByLabelText('Seed'))
    await userEvent.type(within(form).getByLabelText('Seed'), '18446744073709551616')
    await userEvent.click(within(form).getByRole('button', { name: 'Request the analysis' }))
    expect(await within(form).findByRole('alert')).toHaveTextContent('Type the seed as a whole number')
    await userEvent.clear(within(form).getByLabelText('Seed'))
    await userEvent.type(within(form).getByLabelText('Parameters, as JSON'), '[[1]')
    await userEvent.click(within(form).getByRole('button', { name: 'Request the analysis' }))
    expect(await within(form).findByRole('alert')).toHaveTextContent('Type the parameters as a JSON object')
    expect(changes(sent)).toEqual([])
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
    await userEvent.click(screen.getByRole('tab', { name: 'Statistics' }))
    expect(await screen.findByText('This view has no analysis.')).toBeInTheDocument()
    expect(screen.queryByText(/analysis queued/)).not.toBeInTheDocument()
  })

  it('chooses between the analyses of a view', async () => {
    const { region } = await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([
        LISTED,
        { analysis_id: 'an2', adjustment_id: null, kind: 'monte_carlo', status: 'queued' },
      ]),
      [`GET ${ANALYSIS}`]: json(DONE),
      [`GET ${ANALYSIS}/report`]: json(REPORT),
      [`GET ${ANALYSIS}/figures/permutation`]: json(FIGURE),
      'GET /api/v1/analyses/an2': json({ ...DONE, id: 'an2', status: 'queued', figures: [], tables: [] }),
    })
    await within(region).findByRole('table', { name: 'Is the edge real in numbers' })
    await userEvent.selectOptions(within(region).getByLabelText('Analysis'), 'an2')
    expect(await within(region).findByText('analysis queued')).toBeInTheDocument()
  })

  it('says a finished analysis could not be read when its route refuses it', async () => {
    const { region } = await openAnalysis({ [`GET ${RUN}`]: RUN_WITH([LISTED]) })
    expect(await within(region).findByRole('alert')).toHaveTextContent('The analysis could not be read: not found')
  })
})

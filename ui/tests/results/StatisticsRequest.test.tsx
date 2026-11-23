import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { DETAIL } from './fixtures'
import { resetCharts } from './plotting'
import { RUN, viewRoutes } from './serveRun'
import { ANALYSIS, CLOSE, DONE, FIGURE, LISTED, REPORT, RUN_WITH, openAnalysis } from './statistics'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

async function requestForm(region: HTMLElement) {
  await userEvent.click(within(region).getByRole('button', { name: 'Another analysis' }))
  return within(await screen.findByRole('dialog', { name: 'Another analysis' })).getByRole('group', {
    name: 'Another analysis',
  })
}

describe('the statistics tab', () => {
  beforeEach(resetCharts)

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

  it('asks for a margin by name and says what it is and what it reads', async () => {
    const { region, sent } = await openAnalysis({
      'POST /api/v1/analyses': json({ analysis_id: 'an2', job_id: 'j2', starts_after_ts: null }, 202),
    })
    const form = await requestForm(region)
    expect(
      within(form).getByText(/Margin reads the SPAN files stored for each day a position was open/),
    ).toBeInTheDocument()
    expect(
      within(form).getByText(/exchange margin, latest published parameters, no broker add-ons/),
    ).toBeInTheDocument()
    await userEvent.selectOptions(within(form).getByLabelText('Kind'), 'margin')
    await userEvent.click(within(form).getByRole('button', { name: 'Request the analysis' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ subject_kind: 'run', subject_ids: ['r1'], kind: 'margin', parameters: {} })
  })

  it('says plainly when no SPAN file is configured, and nothing is asked', async () => {
    const message = 'the SPAN files are not configured, so no margin is worked out'
    const { region } = await openAnalysis({
      'POST /api/v1/analyses': json({ error: { code: 'unconfigured', message } }, 422),
    })
    const form = await requestForm(region)
    await userEvent.selectOptions(within(form).getByLabelText('Kind'), 'margin')
    await userEvent.click(within(form).getByRole('button', { name: 'Request the analysis' }))
    expect(await within(form).findByRole('alert')).toHaveTextContent(message)
    expect(within(form).queryByText(/^analysis requested/)).not.toBeInTheDocument()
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
})

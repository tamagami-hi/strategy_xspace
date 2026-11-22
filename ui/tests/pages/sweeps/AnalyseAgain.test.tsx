import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { changes, json } from '../admin/serve'
import { page } from '../runs/fixtures'
import { renderAt, signedIn } from '../../support/routed'
import { SWEEP, trial } from './fixtures'
import { openTab } from './tabs'

const plotly = vi.hoisted(() => ({ react: vi.fn(), purge: vi.fn() }))
vi.mock('../../../src/charts/plotlyBundles', () => ({ plotlyFor: () => Promise.resolve(plotly), preloadPlotly: () => Promise.resolve() }))

const PATH = '/sweeps/w1'
const API = 'GET /api/v1/sweeps/w1'
const OWN_STRATEGIES = 'GET /api/v1/strategies?archived=true&limit=500'
const ANALYSES = 'POST /api/v1/analyses'
const ANALYSIS = 'GET /api/v1/analyses/a1'
const SECOND = 'GET /api/v1/analyses/a2'
const CLOSE = Date.UTC(2026, 9, 30, 10, 10)
const FORM = { name: 'Analyse again' }

function routes(patch: object = {}) {
  return {
    'GET /api/v1/auth/me': signedIn(),
    [API]: json({ ...SWEEP, ...patch }),
    [`${API}/trials?limit=500`]: json(page([trial(0, 5000)])),
    [`${API}/surface?x=sl_pct&y=entry_time&metric=net_pnl`]: json({
      x: { name: 'sl_pct', values: [15, 20] },
      y: { name: 'entry_time', values: ['09:20:00', '09:30:00'] },
      metric: 'net_pnl',
      unit: 'paise',
      z: [
        [1, 2],
        [3, 4],
      ],
      fixed: {},
    }),
  }
}

function opener() {
  return within(screen.getByRole('region', { name: 'The analysis' })).queryByRole('button', FORM)
}

async function openForm() {
  await openTab('Analysis')
  await screen.findByRole('region', { name: 'The analysis' })
  await waitFor(() => expect(opener()).toBeInTheDocument())
  await userEvent.click(opener() as HTMLElement)
  const dialog = await screen.findByRole('dialog', { name: 'Analyse the sweep again' })
  return within(dialog).getByRole('group', FORM)
}

async function refused(settled: () => void) {
  await openTab('Analysis')
  await screen.findByRole('region', { name: 'The analysis' })
  await waitFor(settled)
  expect(opener()).not.toBeInTheDocument()
  expect(screen.queryByRole('group', FORM)).not.toBeInTheDocument()
}

function ownStrategies(ids: string[]) {
  return json({ items: ids.map((id) => ({ id, name: 'straddle' })), next_cursor: null, total: ids.length })
}

describe('analysing a sweep again', () => {
  it('sends the kind chosen for the sweep, says when it starts, and follows the new analysis', async () => {
    let answers = 0
    const { sent } = renderAt(PATH, {
      ...routes(),
      [API]: () => Response.json({ ...SWEEP, analysis_id: answers++ === 0 ? null : 'a2' }),
      [ANALYSES]: json({ analysis_id: 'a2', job_id: 'j2', starts_after_ts: CLOSE }, 202),
      [SECOND]: json({ status: 'queued', starts_after_ts: CLOSE, summary: null, figures: [], tables: [] }),
    })
    const form = await openForm()
    expect(within(within(form).getByLabelText('Kind')).getAllByRole('option').map((each) => each.textContent)).toEqual(['full', 'validation'])
    await userEvent.selectOptions(within(form).getByLabelText('Kind'), 'validation')
    await userEvent.click(within(form).getByRole('button', { name: 'Analyse again' }))
    expect(await within(form).findByText('analysis requested, starts after 15:40')).toBeInTheDocument()
    expect(changes(sent)).toEqual([
      {
        method: 'POST',
        path: '/api/v1/analyses',
        csrf: 'the-csrf',
        body: { subject_kind: 'sweep', subject_ids: ['w1'], kind: 'validation', parameters: {} },
      },
    ])
    expect(within(form).getByRole('link', { name: 'Open it' })).toHaveAttribute('href', '/analyses/a2')
    await waitFor(() => expect(sent.some((each) => each.path === '/api/v1/analyses/a2')).toBe(true))
  })

  it('says the new analysis replaces the earlier one', async () => {
    renderAt(PATH, routes())
    const form = await openForm()
    expect(form).toHaveTextContent("It replaces the sweep's earlier outputs")
  })

  it('shows a refusal', async () => {
    renderAt(PATH, {
      ...routes(),
      [ANALYSES]: json({ error: { code: 'conflict', message: 'an analysis of this view is running' } }, 409),
    })
    const form = await openForm()
    await userEvent.click(within(form).getByRole('button', { name: 'Analyse again' }))
    expect(await within(form).findByRole('alert')).toHaveTextContent('an analysis of this view is running')
  })

  it('is not offered until the sweep is done', async () => {
    renderAt(PATH, routes({ status: 'running', trials_done: 2, best_trial: null }))
    await refused(() => expect(screen.getByText('The analysis comes when the sweep is done.')).toBeInTheDocument())
  })

  it("is not offered to an admin reading another user's sweep, whose request would be refused", async () => {
    const { sent } = renderAt(PATH, { ...routes(), 'GET /api/v1/auth/me': signedIn('admin'), [OWN_STRATEGIES]: ownStrategies(['theirs']) })
    await refused(() => expect(sent.some((each) => `GET ${each.path}` === OWN_STRATEGIES)).toBe(true))
    await waitFor(() => expect(screen.queryByText('Reading the sweep…')).not.toBeInTheDocument())
  })

  it("is offered to an admin on a sweep of the admin's own", async () => {
    renderAt(PATH, { ...routes(), 'GET /api/v1/auth/me': signedIn('admin'), [OWN_STRATEGIES]: ownStrategies(['s1']) })
    expect(await openForm()).toBeInTheDocument()
  })
})

describe("a sweep's failed analysis", () => {
  it('says why it failed', async () => {
    renderAt(PATH, {
      ...routes({ analysis_id: 'a1' }),
      [ANALYSIS]: json({ status: 'failed', starts_after_ts: null, summary: { error: 'the child passed its memory limit' }, figures: [], tables: [] }),
    })
    await openTab('Analysis')
    expect(await screen.findByRole('alert')).toHaveTextContent('the child passed its memory limit')
  })
})

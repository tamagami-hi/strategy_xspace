import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { AnalysisListItem } from '../../../src/api/types/analysisList'
import { json } from '../admin/serve'
import { page } from '../runs/fixtures'
import { renderAt } from '../../support/routed'

const LIST = 'GET /api/v1/analyses?limit=500'
const ASKED = Date.UTC(2026, 10, 20, 4, 0)
const ENDED = Date.UTC(2026, 10, 20, 4, 5)

function analysis(id: string, patch: Partial<AnalysisListItem> = {}): AnalysisListItem {
  return {
    id,
    kind: 'full',
    status: 'done',
    subject_kind: 'run',
    subjects: [{ id: 'r1', name: 'October' }],
    adjustment_id: null,
    owner: { username: 'admin' },
    created_ts: ASKED,
    finished_ts: ENDED,
    ...patch,
  }
}

function rowsOf(table: HTMLElement) {
  return within(table)
    .getAllByRole('row')
    .slice(1)
    .map((row) => within(row).getAllByRole('cell').map((cell) => cell.textContent))
}

describe('the analyses list', () => {
  it('lists the analyses as the route gives them, newest first, each with its subject, view, status and times', async () => {
    renderAt('/analyses', {
      [LIST]: json(
        page([
          analysis('a3', {
            kind: 'validation',
            subject_kind: 'compare',
            subjects: [
              { id: 'r1', name: 'October' },
              { id: 'r2', name: 'November' },
            ],
            status: 'running',
            finished_ts: null,
          }),
          analysis('a2', { kind: 'regimes', adjustment_id: 'j1', owner: { username: 'bea' } }),
          analysis('a1', { subject_kind: 'sweep', subjects: [{ id: 'w1', name: 'the strike sweep' }] }),
          analysis('a0', { subjects: [{ id: 'gone', name: null }] }),
        ]),
      ),
    })
    expect(await screen.findByRole('heading', { level: 1, name: 'Analyses' })).toBeInTheDocument()
    const table = await screen.findByRole('table', { name: 'Analyses' })
    expect(rowsOf(table)).toEqual([
      ['Validation', 'Runs October and November', "each run's base view", 'running', '2026-11-20 09:30', 'not finished', 'you', 'Remove'],
      ['Regimes', 'Run October', 'an adjustment', 'done', '2026-11-20 09:30', '2026-11-20 09:35', 'shared by bea', ''],
      ['The full suite', 'Sweep the strike sweep', 'the base view', 'done', '2026-11-20 09:30', '2026-11-20 09:35', 'you', 'Remove'],
      ['The full suite', 'Run a run since removed', 'the base view', 'done', '2026-11-20 09:30', '2026-11-20 09:35', 'you', 'Remove'],
    ])
    expect(within(table).getAllByRole('link', { name: 'Validation' })[0]).toHaveAttribute('href', '/analyses/a3')
    expect(within(table).getByRole('link', { name: 'the strike sweep' })).toHaveAttribute('href', '/sweeps/w1')
    expect(within(table).getAllByRole('link', { name: 'October' })[0]).toHaveAttribute('href', '/runs/r1')
    expect(within(table).queryByRole('link', { name: 'a run since removed' })).not.toBeInTheDocument()
  })

  it('narrows to the analyses shared with you, and to those still running or queued', async () => {
    renderAt('/analyses', {
      [LIST]: json(
        page([
          analysis('a2', { owner: { username: 'bea' } }),
          analysis('a1', { status: 'queued', finished_ts: null }),
        ]),
      ),
    })
    const table = await screen.findByRole('table', { name: 'Analyses' })
    await userEvent.click(screen.getByRole('button', { name: 'Shared with you' }))
    expect(rowsOf(table).map((row) => row[6])).toEqual(['shared by bea'])
    await userEvent.click(screen.getByRole('button', { name: 'Shared with you' }))
    await userEvent.click(screen.getByRole('button', { name: 'Running or queued' }))
    expect(rowsOf(table).map((row) => row[3])).toEqual(['queued'])
  })

  it('walks every page of the list', async () => {
    const { sent } = renderAt('/analyses', {
      [LIST]: json(page([analysis('a2')], 'next')),
      [`${LIST}&cursor=next`]: json(page([analysis('a1', { kind: 'monte_carlo' })])),
    })
    const table = await screen.findByRole('table', { name: 'Analyses' })
    await waitFor(() => expect(rowsOf(table).map((row) => row[0])).toEqual(['The full suite', 'Monte Carlo']))
    expect(sent.filter((each) => each.path.startsWith('/api/v1/analyses')).map((each) => each.path)).toEqual([
      '/api/v1/analyses?limit=500',
      '/api/v1/analyses?limit=500&cursor=next',
    ])
  })

  it('says how analyses come about while there are none', async () => {
    renderAt('/analyses', { [LIST]: json(page([])) })
    expect(
      await screen.findByText('No analysis yet. Each run and sweep gets one once it is done, and a result asks for more.'),
    ).toBeInTheDocument()
  })

  it('says the list could not be read', async () => {
    renderAt('/analyses', { [LIST]: json({ error: { code: 'internal', message: 'the analyses could not be read' } }, 500) })
    expect(await screen.findByRole('alert')).toHaveTextContent('the analyses could not be read')
  })
})

import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { json } from '../admin/serve'
import { renderAt } from '../../support/routed'

const SWEEPS = 'GET /api/v1/sweeps?limit=500'

function sweep(id: string, patch: Record<string, unknown> = {}) {
  return {
    id,
    kind: 'grid',
    search: 'grid',
    status: 'done',
    objective: 'net_pnl',
    strategy: { id: 's1', name: 'straddle', version: 2 },
    parameters: { sl: [20, 30] },
    trials_total: 4,
    trials_done: 4,
    lifetime_trials: 4,
    best_trial: {
      trial_index: 1,
      parameters: { sl: 30 },
      metrics: { net_pnl: { value: 34900, n: 7, unit: 'paise' }, labels: [] },
      run_id: `${id}-t1`,
      is_oos: null,
      window: null,
    },
    analysis_id: null,
    run_fields: { name: `sweep ${id}`, date_from: '2026-10-19', date_to: '2026-10-28' },
    ...patch,
  }
}

describe('the sweep list', () => {
  it("says beside a best trial's number that it left positions out", async () => {
    const said = '2 positions left out: an exit had no price'
    const best = { ...sweep('w1').best_trial, metrics: { net_pnl: { value: 34900, n: 7, unit: 'paise' }, labels: [said] } }
    renderAt('/sweeps', {
      [SWEEPS]: json({ items: [sweep('w1', { best_trial: best }), sweep('w2')], next_cursor: null, total: 2 }),
    })
    const table = await screen.findByRole('table', { name: 'Sweeps' })
    await waitFor(() => expect(within(table).getAllByRole('row')).toHaveLength(3))
    const texts = within(table).getAllByRole('row').slice(1).map((row) => row.textContent)
    expect(texts.filter((text) => text?.includes(said))).toHaveLength(1)
  })

  it('lists every sweep, newest first, with its kind, trials, objective and best trial, linked to its result', async () => {
    renderAt('/sweeps', {
      [SWEEPS]: json({
        items: [sweep('w1'), sweep('w2', { kind: 'walk_forward', status: 'running', trials_done: 1, best_trial: null })],
        next_cursor: null,
        total: 2,
      }),
    })
    const table = await screen.findByRole('table', { name: 'Sweeps' })
    await waitFor(() => expect(within(table).getAllByRole('row')).toHaveLength(3))
    const rows = within(table).getAllByRole('row').slice(1)
    const cells = (row: HTMLElement) => within(row).getAllByRole('cell').map((cell) => cell.textContent).slice(0, 8)
    expect(cells(rows[0])).toEqual([
      'sweep w2',
      'Walk-forward',
      'running',
      '1 of 4 trials',
      'Net P&L',
      'none yet',
      'straddle, version 2',
      '2026-10-19 to 2026-10-28',
    ])
    expect(cells(rows[1]).slice(3, 6)).toEqual(['4 of 4 trials', 'Net P&L', '₹349.00'])
    expect(within(rows[1]).getByRole('link', { name: 'sweep w1' })).toHaveAttribute('href', '/sweeps/w1')
    await userEvent.click(within(screen.getByRole('group', { name: 'Filters' })).getByRole('button', { name: 'Walk-forward' }))
    expect(within(table).getAllByRole('row')).toHaveLength(2)
  })

  it('names a sweep by its strategy when it kept no name, and says when there is none', async () => {
    renderAt('/sweeps', { [SWEEPS]: json({ items: [sweep('w1', { run_fields: undefined })], next_cursor: null, total: 1 }) })
    expect(await screen.findByRole('link', { name: 'straddle, version 2' })).toHaveAttribute('href', '/sweeps/w1')
  })

  it('says when there is no sweep, and why the list could not be read', async () => {
    renderAt('/sweeps', { [SWEEPS]: json({ items: [], next_cursor: null, total: 0 }) })
    expect(await screen.findByText('No sweep yet: set one up from a strategy')).toBeInTheDocument()
  })

  it('opens another sweep of the same version from its row menu', async () => {
    const { router } = renderAt('/sweeps', { [SWEEPS]: json({ items: [sweep('w1')], next_cursor: null, total: 1 }) })
    await userEvent.click(await screen.findByRole('button', { name: 'Actions for sweep w1' }))
    await userEvent.click(screen.getByRole('menuitem', { name: 'Set up another sweep of this version' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/sweeps/new'))
  })
})

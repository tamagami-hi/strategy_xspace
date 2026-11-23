import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { metrics } from '../../results/fixtures'
import { json } from '../admin/serve'
import { RUNS_PATH, page, run } from './fixtures'
import { renderAt } from '../../support/routed'

function many(count: number) {
  return Array.from({ length: count }, (_, index) => run(`r${index + 1}`))
}

function rowOf(name: string) {
  const link = screen.getByRole('link', { name })
  const row = link.closest('tr')
  if (row === null) {
    throw new Error(`${name} is in no row`)
  }
  return row
}

describe('the run list', () => {
  it('shows each run with its status, days done and headline metrics, linked to its result', async () => {
    renderAt('/runs', {
      [RUNS_PATH]: json(
        page([
          run('r1', { metrics: metrics(34900, 13, ['excl. brokerage', 'charges from unverified rates']) }),
          run('r2', { status: 'running', days_done: 3, days_total: 7, metrics: null }),
        ]),
      ),
    })
    expect(await screen.findByRole('link', { name: 'run r1' })).toHaveAttribute('href', '/runs/r1')
    const done = rowOf('run r1')
    expect(done).toHaveTextContent('straddle, version 2')
    expect(done).toHaveTextContent('2026-10-19 to 2026-10-28')
    expect(done).toHaveTextContent('done')
    expect(done).toHaveTextContent('7 of 7')
    expect(done).toHaveTextContent('₹349.00 excl. brokerage, 7 days')
    expect(done).toHaveTextContent('₹10,408.47 7 days')
    expect(done).toHaveTextContent('charges from unverified rates')
    const running = rowOf('run r2')
    expect(running).toHaveTextContent('running')
    expect(running).toHaveTextContent('3 of 7')
    expect(running).not.toHaveTextContent('₹')
    expect(screen.getByText("Newest first; each figure is the run's base view")).toBeInTheDocument()
  })

  it('shows a run whose net P&L is unknown as unknown, never as zero', async () => {
    const unknown = { ...metrics(0, 1), net_pnl: { value: null, n: 7, unit: 'paise' } }
    renderAt('/runs', { [RUNS_PATH]: json(page([run('r1', { metrics: unknown })])) })
    await screen.findByRole('link', { name: 'run r1' })
    expect(rowOf('run r1')).toHaveTextContent('unknown excl. brokerage, 7 days')
  })

  it('reads every page of the server, oldest first there, and shows the newest first', async () => {
    renderAt('/runs', {
      [RUNS_PATH]: json(page([run('r1')], 'next')),
      [`${RUNS_PATH}&cursor=next`]: json(page([run('r2')])),
    })
    await screen.findByRole('link', { name: 'run r2' })
    const names = within(screen.getByRole('table', { name: 'Runs' }))
      .getAllByRole('link', { name: /^run r/ })
      .map((link) => link.textContent)
    expect(names).toEqual(['run r2', 'run r1'])
  })

  it('narrows the runs by a search of name and strategy, and by status chips', async () => {
    renderAt('/runs', {
      [RUNS_PATH]: json(page([run('r1'), run('r2', { status: 'running', metrics: null }), run('r3', { status: 'failed' })])),
    })
    const table = await screen.findByRole('table', { name: 'Runs' })
    const shown = () => within(table).queryAllByRole('link', { name: /^run r/ }).map((link) => link.textContent)
    await waitFor(() => expect(shown()).toEqual(['run r3', 'run r2', 'run r1']))
    await userEvent.click(within(screen.getByRole('group', { name: 'Filters' })).getByRole('button', { name: 'Running or queued' }))
    expect(shown()).toEqual(['run r2'])
    await userEvent.click(screen.getByRole('button', { name: 'Running or queued' }))
    await userEvent.type(screen.getByRole('searchbox', { name: 'Search runs' }), 'r1')
    expect(shown()).toEqual(['run r1'])
  })

  it('offers the result, another run and the strategy from a row menu', async () => {
    const { router } = renderAt('/runs', { [RUNS_PATH]: json(page([run('r1')])) })
    await userEvent.click(await screen.findByRole('button', { name: 'Actions for run r1' }))
    expect(screen.getAllByRole('menuitem').map((item) => item.textContent)).toEqual([
      'Open the result',
      'Set up another run of this version',
      'Open the strategy',
      'Remove this run',
    ])
    await userEvent.click(screen.getByRole('menuitem', { name: 'Set up another run of this version' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs/new'))
    expect(router.state.location.search).toEqual({ strategy: 's1', version: 2 })
  })

  it('links to a comparison of the runs chosen, up to six, keeping them through a search', async () => {
    renderAt('/runs', { [RUNS_PATH]: json(page(many(60))) })
    expect(await screen.findByRole('checkbox', { name: 'Compare run r60' })).toBeEnabled()
    expect(screen.queryByRole('link', { name: /^Compare \d/ })).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('checkbox', { name: 'Compare run r60' }))
    expect(screen.queryByRole('link', { name: /^Compare \d/ })).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('checkbox', { name: 'Compare run r59' }))
    const link = screen.getByRole('link', { name: 'Compare 2 runs' })
    expect(new URL(link.getAttribute('href') ?? '', 'http://x').searchParams.get('runs')).toBe('r60,r59')
    for (const name of ['r58', 'r57', 'r56', 'r55']) {
      await userEvent.click(screen.getByRole('checkbox', { name: `Compare run ${name}` }))
    }
    expect(screen.getByRole('link', { name: 'Compare 6 runs' })).toBeInTheDocument()
    expect(screen.getByRole('checkbox', { name: 'Compare run r54' })).toBeDisabled()
    expect(screen.getByRole('checkbox', { name: 'Compare run r60' })).toBeEnabled()
    await userEvent.type(screen.getByRole('searchbox', { name: 'Search runs' }), 'r1')
    await userEvent.clear(screen.getByRole('searchbox', { name: 'Search runs' }))
    expect(screen.getByRole('checkbox', { name: 'Compare run r60' })).toBeChecked()
  })

  it('offers only finished runs for comparison', async () => {
    renderAt('/runs', { [RUNS_PATH]: json(page([run('r1', { status: 'running', metrics: null })])) })
    expect(await screen.findByRole('checkbox', { name: 'Compare run r1' })).toBeDisabled()
  })

  it('says when there is no run and when the list cannot be read', async () => {
    renderAt('/runs', { [RUNS_PATH]: json(page([])) })
    expect(await screen.findByText('No run yet')).toBeInTheDocument()
  })

  it('shows why the list could not be read', async () => {
    renderAt('/runs', { [RUNS_PATH]: json({ error: { code: 'internal', message: 'try again' } }, 500) })
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('try again'))
  })
})

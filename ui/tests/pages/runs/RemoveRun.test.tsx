import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { DETAIL } from '../../results/fixtures'
import { resetCharts } from '../../results/plotting'
import { ME, RUN, runRoutes } from '../../results/serveRun'
import { type Route, changes, json } from '../admin/serve'
import { renderAt, signedIn } from '../../support/routed'
import { RUNS_PATH, page, run } from './fixtures'

vi.mock('lightweight-charts', async () => (await import('../../results/plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const REMOVE = 'Remove this run'
const QUESTION = 'Remove the run “straddle Oct”?'
const YES = 'Remove the run'
const NOT_ENDED = /^A run that has not ended cannot be removed/
const REMOVED = () => new Response(null, { status: 204 })

function refused(message: string): Route {
  return json({ error: { code: 'conflict', message } }, 409)
}

function open(extra: Record<string, Route> = {}) {
  return renderAt('/runs/r1', runRoutes({ [RUNS_PATH]: json(page([])), ...extra }))
}

async function askToRemove() {
  await userEvent.click(await screen.findByRole('button', { name: REMOVE }))
  return screen.getByRole('alertdialog', { name: QUESTION })
}

describe('removing a run from its page', () => {
  beforeEach(resetCharts)

  it('asks first, naming what goes and what stays, and sends nothing until answered', async () => {
    const { sent } = open({ [`DELETE ${RUN}`]: REMOVED })
    const asked = within(await askToRemove())
    expect(
      asked.getByText(
        'Its results, adjustments and analyses go with it, and any comparison of it. Its trials stay counted.',
      ),
    ).toBeInTheDocument()
    expect(asked.getByText('This cannot be undone.')).toBeInTheDocument()
    expect(asked.getByRole('button', { name: 'Cancel' })).toHaveFocus()
    expect(changes(sent)).toEqual([])
    await userEvent.click(asked.getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: REMOVE })).toHaveFocus()
    expect(changes(sent)).toEqual([])
  })

  it('sends the removal with the CSRF token, goes to the run list, and never reads the run again', async () => {
    const { sent, router } = open({ [`DELETE ${RUN}`]: REMOVED })
    await askToRemove()
    await userEvent.click(screen.getByRole('button', { name: YES }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs'))
    expect(changes(sent)).toEqual([{ method: 'DELETE', path: RUN, csrf: 'the-csrf', body: undefined }])
    expect(await screen.findByText('No run yet')).toBeInTheDocument()
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    const after = sent.slice(sent.findIndex((each) => each.method === 'DELETE') + 1)
    expect(after.filter((each) => each.path.startsWith(RUN))).toEqual([])
  })

  it('reads who the run is shared with only once its question opens', async () => {
    const { sent } = open()
    const shares = () => sent.filter((each) => each.path === `${RUN}/shares`)
    await screen.findByRole('button', { name: REMOVE })
    await waitFor(() => expect(sent.some((each) => each.path === `${RUN}/metrics?adjustment=base`)).toBe(true))
    expect(shares()).toEqual([])
    await askToRemove()
    await waitFor(() => expect(shares()).toHaveLength(1))
  })

  it('names who a shared run is taken from', async () => {
    const shares = [
      { grantee: { id: 'u2', username: 'ben' }, created_ts: 0 },
      { grantee: { id: 'u3', username: 'cal' }, created_ts: 0 },
    ]
    open({ [`GET ${RUN}/shares`]: json({ items: shares }) })
    await askToRemove()
    expect(await screen.findByText(/Its trials stay counted\. ben, cal will no longer read it\.$/)).toBeInTheDocument()
  })

  it.each(['queued', 'running'])('offers no removal of a %s run, and says what to do', async (status) => {
    open({ [`GET ${RUN}`]: json({ ...DETAIL, status }) })
    const asked = await askToRemove()
    expect(within(asked).queryByRole('button', { name: YES })).not.toBeInTheDocument()
    const told = within(asked).getByText(NOT_ENDED)
    expect(told).toHaveTextContent('A run that has not ended cannot be removed: cancel it first on the jobs page.')
    expect(within(told).getByRole('link', { name: 'the jobs page' })).toHaveAttribute('href', '/jobs')
  })

  it.each(['failed', 'cancelled'])('removes a %s run, which has ended', async (status) => {
    open({ [`GET ${RUN}`]: json({ ...DETAIL, status }) })
    const asked = await askToRemove()
    expect(within(asked).getByRole('button', { name: YES })).toBeEnabled()
    expect(screen.queryByText(NOT_ENDED)).not.toBeInTheDocument()
  })

  it.each([
    'the run has not ended: cancel it first',
    "this run is its strategy's hold-out spend",
    "another user's comparison cites this run: it goes when they delete their own run",
    "the run's analysis is running: wait for it",
  ])('shows the refusal "%s" and stays on the run', async (message) => {
    const { router } = open({ [`DELETE ${RUN}`]: refused(message) })
    await askToRemove()
    await userEvent.click(screen.getByRole('button', { name: YES }))
    expect(await screen.findByRole('alert')).toHaveTextContent(message)
    expect(router.state.location.pathname).toBe('/runs/r1')
    expect(screen.getByRole('button', { name: YES })).not.toHaveAttribute('aria-disabled')
  })

  it('says what a 404 means here: a trial goes with its sweep, or the run is gone', async () => {
    open({ [`DELETE ${RUN}`]: json({ error: { code: 'not_found', message: 'not found' } }, 404) })
    await askToRemove()
    await userEvent.click(screen.getByRole('button', { name: YES }))
    expect(await screen.findByRole('alert')).toHaveTextContent(
      "Nothing was removed: a sweep's trial goes with its sweep, or this run is already gone.",
    )
  })

  it('offers a grantee no removal', async () => {
    open({ [`GET ${RUN}`]: json({ ...DETAIL, shared_by: 'ben' }) })
    await screen.findByText('Read only: shared by ben')
    expect(screen.queryByRole('button', { name: REMOVE })).not.toBeInTheDocument()
  })

  it("offers the admin no removal of another user's run", async () => {
    open({
      [ME]: signedIn('admin'),
      [`GET ${RUN}`]: json({ ...DETAIL, owner: { username: 'ben' } }),
      [`GET ${RUN}/shares`]: json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    await screen.findByText("Read only: ben's")
    expect(screen.queryByRole('button', { name: REMOVE })).not.toBeInTheDocument()
  })

  it("offers the admin the removal of the admin's own run", async () => {
    open({ [ME]: signedIn('admin') })
    expect(within(await askToRemove()).getByRole('button', { name: YES })).toBeEnabled()
  })
})

describe('removing a run from the run list', () => {
  const ONE = '/api/v1/runs/r1'

  function listing(extra: Record<string, Route> = {}) {
    let gone = false
    return renderAt('/runs', {
      [ME]: signedIn(),
      [RUNS_PATH]: () => json(page(gone ? [run('r2')] : [run('r1', { name: 'straddle Oct' }), run('r2')]))(undefined),
      [`GET ${ONE}/shares`]: json({ items: [] }),
      [`DELETE ${ONE}`]: () => {
        gone = true
        return REMOVED()
      },
      ...extra,
    })
  }

  async function askFromTheList(name = 'straddle Oct') {
    await userEvent.click(await screen.findByRole('button', { name: `Remove ${name}` }))
    return within(screen.getByRole('alertdialog', { name: QUESTION }))
  }

  it('sends the removal, stays on the list, closes the question and reads the list again', async () => {
    const { sent, router } = listing()
    const asked = await askFromTheList()
    await userEvent.click(asked.getByRole('button', { name: YES }))
    await waitFor(() => expect(screen.queryByRole('link', { name: 'straddle Oct' })).not.toBeInTheDocument())
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'run r2' })).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/runs')
    expect(changes(sent)).toEqual([{ method: 'DELETE', path: ONE, csrf: 'the-csrf', body: undefined }])
  })

  it('no longer counts a removed run among those ticked to compare', async () => {
    listing()
    for (const name of ['straddle Oct', 'run r2']) {
      await userEvent.click(await screen.findByRole('checkbox', { name: `Compare ${name}` }))
    }
    expect(screen.getByRole('link', { name: 'Compare 2 runs' })).toBeInTheDocument()
    const asked = await askFromTheList()
    await userEvent.click(asked.getByRole('button', { name: YES }))
    await waitFor(() => expect(screen.queryByRole('link', { name: 'straddle Oct' })).not.toBeInTheDocument())
    expect(screen.queryByRole('link', { name: /^Compare \d/ })).not.toBeInTheDocument()
    expect(screen.getByRole('checkbox', { name: 'Compare run r2' })).toBeChecked()
  })

  it('keeps the refusal in the question, the run on the list', async () => {
    listing({ [`DELETE ${ONE}`]: refused("this run is its strategy's hold-out spend") })
    const asked = await askFromTheList()
    await userEvent.click(asked.getByRole('button', { name: YES }))
    expect(await asked.findByRole('alert')).toHaveTextContent("this run is its strategy's hold-out spend")
    await userEvent.click(asked.getByRole('button', { name: 'Cancel' }))
    expect(screen.getByRole('link', { name: 'straddle Oct' })).toBeInTheDocument()
  })

  it('asks about a run the list showed running that has since ended, reading the list again', async () => {
    let reads = 0
    listing({
      [RUNS_PATH]: () => {
        reads += 1
        const status = reads === 1 ? 'running' : 'done'
        return json(page([run('r1', { name: 'straddle Oct', status })]))(undefined)
      },
    })
    const asked = await askFromTheList()
    expect(await asked.findByText('This cannot be undone.')).toBeInTheDocument()
    expect(asked.getByRole('button', { name: YES })).toBeEnabled()
    expect(asked.queryByText(NOT_ENDED)).not.toBeInTheDocument()
  })

  it('keeps the question of a run the fresh read no longer lists, and then says it is already gone', async () => {
    let reads = 0
    listing({
      [RUNS_PATH]: () => {
        reads += 1
        return json(page(reads === 1 ? [run('r1', { name: 'straddle Oct' }), run('r2')] : [run('r2')]))(undefined)
      },
      [`DELETE ${ONE}`]: json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    const asked = await askFromTheList()
    await waitFor(() => expect(screen.queryByRole('link', { name: 'straddle Oct' })).not.toBeInTheDocument())
    expect(screen.getByRole('alertdialog', { name: QUESTION })).toBeInTheDocument()
    await userEvent.click(asked.getByRole('button', { name: YES }))
    expect(await asked.findByRole('alert')).toHaveTextContent(
      "Nothing was removed: a sweep's trial goes with its sweep, or this run is already gone.",
    )
  })

  it('says of a run still going that it is cancelled first', async () => {
    listing({ [RUNS_PATH]: json(page([run('r1', { name: 'straddle Oct', status: 'running', metrics: null })])) })
    const asked = await askFromTheList()
    expect(asked.getByText(NOT_ENDED)).toBeInTheDocument()
    expect(asked.queryByRole('button', { name: YES })).not.toBeInTheDocument()
  })

  it('offers none of it on the runs shared with me', async () => {
    renderAt('/shared', {
      [ME]: signedIn(),
      'GET /api/v1/shared?limit=500': json(
        page([{ run_id: 'x1', name: 'shared x1', owner: { username: 'bea' }, strategy_name: 'iron fly', shared_ts: 0, metrics: null }]),
      ),
    })
    expect(await screen.findByRole('link', { name: 'shared x1' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^(Actions for|Remove)/ })).not.toBeInTheDocument()
    expect(screen.queryByText(/Remove/)).not.toBeInTheDocument()
  })
})

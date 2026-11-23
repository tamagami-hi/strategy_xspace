import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { DETAIL } from '../../results/fixtures'
import { resetCharts } from '../../results/plotting'
import { ME, RUN, runRoutes } from '../../results/serveRun'
import { type Route, changes, json } from '../admin/serve'
import { renderAt, signedIn } from '../../support/routed'

vi.mock('lightweight-charts', async () => (await import('../../results/plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const DELETE = 'Delete this run'
const YES = 'Yes, delete'
const NOT_ENDED = /^A run that has not ended cannot be deleted/
const RUN_LIST = 'GET /api/v1/runs?limit=500'
const GONE = () => new Response(null, { status: 204 })

function refused(message: string): Route {
  return json({ error: { code: 'conflict', message } }, 409)
}

function open(extra: Record<string, Route> = {}) {
  return renderAt('/runs/r1', runRoutes({ [RUN_LIST]: json({ items: [], next_cursor: null, total: 0 }), ...extra }))
}

async function askToDelete() {
  await userEvent.click(await screen.findByRole('button', { name: 'More actions' }))
  await userEvent.click(screen.getByRole('menuitem', { name: DELETE }))
  return screen.getByRole('alertdialog', { name: DELETE })
}

describe('deleting a run', () => {
  beforeEach(resetCharts)

  it('asks first, naming what goes and what stays, and sends nothing until answered', async () => {
    const { sent } = open({ [`DELETE ${RUN}`]: GONE })
    await askToDelete()
    expect(
      screen.getByText(
        'Delete straddle Oct for good? Its results, adjustments and analyses go with it. Its trials stay counted.',
      ),
    ).toBeInTheDocument()
    expect(changes(sent)).toEqual([])
    await userEvent.click(screen.getByRole('button', { name: 'Keep it' }))
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'More actions' })).toHaveFocus()
    expect(changes(sent)).toEqual([])
  })

  it('deletes with the CSRF token on yes, and goes to the run list', async () => {
    const { sent, router } = open({ [`DELETE ${RUN}`]: GONE })
    await askToDelete()
    await userEvent.click(screen.getByRole('button', { name: YES }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs'))
    expect(changes(sent)).toEqual([{ method: 'DELETE', path: RUN, csrf: 'the-csrf', body: undefined }])
  })

  it('reads who the run is shared with only once its delete question opens', async () => {
    const { sent } = open()
    const shares = () => sent.filter((each) => each.path === `${RUN}/shares`)
    await screen.findByRole('button', { name: 'More actions' })
    await waitFor(() => expect(sent.some((each) => each.path === `${RUN}/metrics?adjustment=base`)).toBe(true))
    expect(shares()).toEqual([])
    await askToDelete()
    await waitFor(() => expect(shares()).toHaveLength(1))
  })

  it('names who a shared run is taken from', async () => {
    const shares = [
      { grantee: { id: 'u2', username: 'ben' }, created_ts: 0 },
      { grantee: { id: 'u3', username: 'cal' }, created_ts: 0 },
    ]
    open({ [`GET ${RUN}/shares`]: json({ items: shares }) })
    await askToDelete()
    expect(await screen.findByText(/Its trials stay counted\. ben, cal will no longer read it\.$/)).toBeInTheDocument()
  })

  it.each(['queued', 'running'])('offers no delete of a %s run, and says what to do', async (status) => {
    open({ [`GET ${RUN}`]: json({ ...DETAIL, status }) })
    const asked = await askToDelete()
    expect(within(asked).queryByRole('button', { name: YES })).not.toBeInTheDocument()
    const told = within(asked).getByText(NOT_ENDED)
    expect(told).toHaveTextContent('A run that has not ended cannot be deleted: cancel it first on the jobs page.')
    expect(within(told).getByRole('link', { name: 'the jobs page' })).toHaveAttribute('href', '/jobs')
  })

  it.each(['failed', 'cancelled'])('deletes a %s run, which has ended', async (status) => {
    open({ [`GET ${RUN}`]: json({ ...DETAIL, status }) })
    const asked = await askToDelete()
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
    await askToDelete()
    await userEvent.click(screen.getByRole('button', { name: YES }))
    expect(await screen.findByRole('alert')).toHaveTextContent(message)
    expect(router.state.location.pathname).toBe('/runs/r1')
    expect(screen.getByRole('button', { name: YES })).toBeEnabled()
  })

  it('says what a 404 means here: a trial goes with its sweep, or the run is gone', async () => {
    open({ [`DELETE ${RUN}`]: json({ error: { code: 'not_found', message: 'not found' } }, 404) })
    await askToDelete()
    await userEvent.click(screen.getByRole('button', { name: YES }))
    expect(await screen.findByRole('alert')).toHaveTextContent(
      "Nothing was deleted: a sweep's trial goes with its sweep, or this run is already gone.",
    )
  })

  it('offers a grantee no delete', async () => {
    open({ [`GET ${RUN}`]: json({ ...DETAIL, shared_by: 'ben' }) })
    await screen.findByText('Shared with you by ben: read-only')
    expect(screen.queryByRole('button', { name: 'More actions' })).not.toBeInTheDocument()
  })

  it("offers the admin no delete of another user's run", async () => {
    open({
      [ME]: signedIn('admin'),
      [`GET ${RUN}`]: json({ ...DETAIL, owner: { username: 'ben' } }),
      [`GET ${RUN}/shares`]: json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    await screen.findByText("Opened as the admin, read-only: this is ben's run")
    expect(screen.queryByRole('button', { name: 'More actions' })).not.toBeInTheDocument()
  })

  it("offers the admin the delete of the admin's own run", async () => {
    open({ [ME]: signedIn('admin') })
    expect(within(await askToDelete()).getByRole('button', { name: YES })).toBeEnabled()
  })
})

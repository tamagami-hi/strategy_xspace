import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { type Route, changes, json } from '../admin/serve'
import { page } from '../runs/fixtures'
import { renderAt, signedIn } from '../../support/routed'
import { SWEEP } from './fixtures'
import { API, PATH, routes } from './sweepRoutes'

vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const ME = 'GET /api/v1/auth/me'
const LIST = 'GET /api/v1/sweeps?limit=500'
const ONE = '/api/v1/sweeps/w1'
const REMOVE = 'Remove this sweep'
const YES = 'Remove the sweep'
const NAMED = { ...SWEEP, run_fields: { name: 'the strike sweep', date_from: '2026-10-01', date_to: '2026-10-28' } }
const QUESTION = 'Remove the sweep “the strike sweep”?'
const REMOVED = () => new Response(null, { status: 204 })

function refused(message: string): Route {
  return json({ error: { code: 'conflict', message } }, 409)
}

async function asks(opener: string, question = QUESTION) {
  await userEvent.click(await screen.findByRole('button', { name: opener }))
  return within(screen.getByRole('alertdialog', { name: question }))
}

describe('removing a sweep from its page', () => {
  function open(extra: Record<string, Route> = {}) {
    return renderAt(PATH, { ...routes(), [ME]: signedIn(), [API]: json(NAMED), [LIST]: json(page([])), ...extra })
  }

  it('says what goes, sends the removal, and goes to the sweep list without reading the sweep again', async () => {
    const { sent, router } = open({ [`DELETE ${ONE}`]: REMOVED })
    const asked = await asks(REMOVE)
    expect(
      asked.getByText('Its 6 trials, their results and its analyses go with it. The trials stay counted.'),
    ).toBeInTheDocument()
    expect(changes(sent)).toEqual([])
    await userEvent.click(asked.getByRole('button', { name: YES }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/sweeps'))
    expect(await screen.findByText('No sweep yet: set one up from a strategy')).toBeInTheDocument()
    expect(changes(sent)).toEqual([{ method: 'DELETE', path: ONE, csrf: 'the-csrf', body: undefined }])
    const after = sent.slice(sent.findIndex((each) => each.method === 'DELETE') + 1)
    expect(after.filter((each) => each.path.startsWith(ONE))).toEqual([])
  })

  it.each(['queued', 'running'])('offers no removal of a %s sweep, and says what to do', async (status) => {
    open({ [API]: json({ ...NAMED, status }) })
    const asked = await asks(REMOVE)
    expect(asked.queryByRole('button', { name: YES })).not.toBeInTheDocument()
    const told = asked.getByText(/^A sweep that has not ended cannot be removed/)
    expect(within(told).getByRole('link', { name: 'the jobs page' })).toHaveAttribute('href', '/jobs')
  })

  it('shows a refusal and stays on the sweep', async () => {
    const { router } = open({ [`DELETE ${ONE}`]: refused("a trial of this sweep is its strategy's hold-out spend") })
    const asked = await asks(REMOVE)
    await userEvent.click(asked.getByRole('button', { name: YES }))
    expect(await asked.findByRole('alert')).toHaveTextContent("a trial of this sweep is its strategy's hold-out spend")
    expect(router.state.location.pathname).toBe(PATH)
  })

  it("offers the admin none of it on another user's sweep, and all of it on their own", async () => {
    const other = open({ [ME]: signedIn('admin'), [API]: json({ ...NAMED, owner: { username: 'ben' } }) })
    await screen.findByText("Read only: ben's")
    expect(screen.queryByRole('button', { name: REMOVE })).not.toBeInTheDocument()
    other.view.unmount()
    open({ [ME]: signedIn('admin'), [API]: json({ ...NAMED, owner: { username: 'ann' } }) })
    expect((await asks(REMOVE)).getByRole('button', { name: YES })).toBeInTheDocument()
  })
})

describe('removing a sweep from the sweep list', () => {
  it('sends the removal, stays on the list and reads it again', async () => {
    let gone = false
    const { sent, router } = renderAt('/sweeps', {
      [ME]: signedIn(),
      [LIST]: () => json(page(gone ? [] : [NAMED]))(undefined),
      [`DELETE ${ONE}`]: () => {
        gone = true
        return REMOVED()
      },
    })
    const asked = await asks('Remove the strike sweep')
    await userEvent.click(asked.getByRole('button', { name: YES }))
    expect(await screen.findByText('No sweep yet: set one up from a strategy')).toBeInTheDocument()
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/sweeps')
    expect(changes(sent)).toEqual([{ method: 'DELETE', path: ONE, csrf: 'the-csrf', body: undefined }])
  })

  it('asks about a sweep the list showed running that has since ended, reading the list again', async () => {
    let reads = 0
    renderAt('/sweeps', {
      [ME]: signedIn(),
      [LIST]: () => {
        reads += 1
        return json(page([{ ...NAMED, status: reads === 1 ? 'running' : 'done' }]))(undefined)
      },
    })
    const asked = await asks('Remove the strike sweep')
    expect(await asked.findByText('This cannot be undone.')).toBeInTheDocument()
    expect(asked.getByRole('button', { name: YES })).toBeInTheDocument()
    expect(asked.queryByText(/^A sweep that has not ended/)).not.toBeInTheDocument()
  })

  it('names a sweep that kept no name by its strategy and version', async () => {
    renderAt('/sweeps', { [ME]: signedIn(), [LIST]: json(page([SWEEP])) })
    await asks('Remove straddle, version 2', 'Remove the sweep “straddle, version 2”?')
  })
})

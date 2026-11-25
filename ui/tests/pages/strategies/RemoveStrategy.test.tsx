import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { straddle, toDocument } from '../../../src/builder/draft'
import { CATALOGUE } from '../../builder/catalogue'
import { type Route, changes, json } from '../admin/serve'
import { page, run } from '../runs/fixtures'
import { SWEEP } from '../sweeps/fixtures'
import { renderAt, signedIn } from '../../support/routed'

const ME = 'GET /api/v1/auth/me'
const LIST = 'GET /api/v1/strategies?limit=500'
const STRATEGY = '/api/v1/strategies/s1'
const REMOVE = 'Remove this strategy'
const ALONE = 'The strategy alone'
const WITH_RESULTS = 'The strategy and its results'
const YES_ALONE = 'Remove the strategy'
const YES_RESULTS = 'Remove the strategy and its results'
const QUESTION = 'Remove the strategy “the straddle”?'
const QUESTION_RESULTS = 'Remove the strategy “the straddle” and its results?'
const CITED = 'a run, sweep, trial or hold-out cites this strategy: archive it instead'
const SPENT = "this run is its strategy's hold-out spend"
const REMOVED = () => new Response(null, { status: 204 })
const ROW = { id: 's1', name: 'the straddle', latest_version: 2, updated_ts: 0, runs: 3, underlyings: ['NIFTY'], archived: false, copied_from: null }
const DETAIL = {
  id: 's1',
  name: 'the straddle',
  description: null,
  latest_version: 2,
  archived: false,
  created_ts: 0,
  updated_ts: 0,
  versions: [
    { version: 1, created_ts: 0 },
    { version: 2, created_ts: 0 },
  ],
  copied_from: null,
  owner_username: 'ann',
}

function refused(message: string, details?: unknown[]): Route {
  return json({ error: { code: 'conflict', message, details } }, 409)
}

async function asks(opener: string, question: string) {
  await userEvent.click(await screen.findByRole('button', { name: opener }))
  await userEvent.click(screen.getByRole('menuitem', { name: REMOVE }))
  return within(screen.getByRole('alertdialog', { name: question }))
}

describe('removing a strategy from the list', () => {
  function listing(row: Record<string, unknown> = ROW, extra: Record<string, Route> = {}) {
    return renderAt('/strategies', { [ME]: signedIn(), [LIST]: json(page([row])), ...extra })
  }
  const opener = 'Actions for the straddle'

  it('says what it has, goes with its results when runs cite it, sends that, and reads the list again', async () => {
    let gone = false
    const { sent, router } = listing(ROW, {
      [LIST]: () => json(page(gone ? [] : [ROW]))(undefined),
      [`DELETE ${STRATEGY}?results=true`]: () => {
        gone = true
        return REMOVED()
      },
    })
    const asked = await asks(opener, QUESTION_RESULTS)
    expect(asked.getByText('It has 2 versions and 3 runs.')).toBeInTheDocument()
    expect(asked.getByRole('radio', { name: WITH_RESULTS })).toBeChecked()
    const alone = asked.getByRole('radio', { name: ALONE })
    expect(alone).toBeDisabled()
    expect(alone).toHaveAccessibleDescription('3 runs cite it, so it cannot go alone.')
    expect(asked.getByRole('radio', { name: WITH_RESULTS })).toHaveAccessibleDescription(
      'Every run and sweep of it, with their results, adjustments, analyses and shares. Its trials stay counted.',
    )
    expect(asked.getByText('This cannot be undone.')).toBeInTheDocument()
    expect(asked.getByRole('button', { name: 'Cancel' })).toHaveFocus()
    expect(changes(sent)).toEqual([])
    await userEvent.click(asked.getByRole('button', { name: YES_RESULTS }))
    expect(await screen.findByText('No strategy yet: New strategy builds the first.')).toBeInTheDocument()
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/strategies')
    expect(changes(sent)).toEqual([
      { method: 'DELETE', path: `${STRATEGY}?results=true`, csrf: 'the-csrf', body: undefined },
    ])
  })

  it('goes alone when nothing is known to cite it, unless its results are chosen', async () => {
    const { sent } = listing({ ...ROW, latest_version: 1, runs: 0 }, { [`DELETE ${STRATEGY}`]: REMOVED })
    const asked = await asks(opener, QUESTION)
    expect(asked.getByText('It has 1 version and no run.')).toBeInTheDocument()
    expect(asked.getByRole('radio', { name: ALONE })).toBeChecked()
    expect(asked.getByRole('radio', { name: ALONE })).toHaveAccessibleDescription(
      'Its versions go with it. It goes alone only while no run, sweep, trial or hold-out cites it.',
    )
    await userEvent.click(asked.getByRole('radio', { name: WITH_RESULTS }))
    expect(screen.getByRole('alertdialog', { name: QUESTION_RESULTS })).toBeInTheDocument()
    await userEvent.click(asked.getByRole('radio', { name: ALONE }))
    await userEvent.click(asked.getByRole('button', { name: YES_ALONE }))
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    expect(changes(sent)).toEqual([{ method: 'DELETE', path: STRATEGY, csrf: 'the-csrf', body: undefined }])
  })

  it('reads nothing more just to ask', async () => {
    const { sent } = listing()
    await screen.findByRole('button', { name: opener })
    const before = sent.length
    await asks(opener, QUESTION_RESULTS)
    expect(sent.slice(before)).toEqual([])
  })

  it("shows the server's refusal of the strategy alone, and lets its results be chosen instead", async () => {
    listing({ ...ROW, runs: 0 }, { [`DELETE ${STRATEGY}`]: refused(CITED) })
    const asked = await asks(opener, QUESTION)
    await userEvent.click(asked.getByRole('button', { name: YES_ALONE }))
    expect(await asked.findByRole('alert')).toHaveTextContent(CITED)
    await userEvent.click(asked.getByRole('radio', { name: WITH_RESULTS }))
    expect(asked.queryByRole('alert')).not.toBeInTheDocument()
    expect(asked.getByRole('button', { name: YES_RESULTS })).toBeInTheDocument()
  })

  it('lists every run and sweep that stays, as the server sends them, each linked by its name', async () => {
    const details = [
      { kind: 'sweep', id: 'w1', name: 'the strike sweep', problem: 'the sweep has not ended: cancel it first' },
      { kind: 'run', id: 'r1', name: 'October', problem: 'the run has not ended: cancel it first' },
    ]
    const message = 'the sweep "the strike sweep" stays: the sweep has not ended: cancel it first (and 1 more)'
    listing(ROW, { [`DELETE ${STRATEGY}?results=true`]: refused(message, details) })
    const asked = await asks(opener, QUESTION_RESULTS)
    await userEvent.click(asked.getByRole('button', { name: YES_RESULTS }))
    const alert = within(await asked.findByRole('alert'))
    expect(alert.getByText(message)).toBeInTheDocument()
    expect(alert.getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'sweep the strike sweep: the sweep has not ended: cancel it first',
      'run October: the run has not ended: cancel it first',
    ])
    expect(alert.getByRole('link', { name: 'the strike sweep' })).toHaveAttribute('href', '/sweeps/w1')
    expect(alert.getByRole('link', { name: 'October' })).toHaveAttribute('href', '/runs/r1')
    expect(alert.getByText('Nothing was removed.')).toBeInTheDocument()
  })

  it('says what a spent hold-out means for the strategy, whose run stays for good', async () => {
    const details = [{ kind: 'run', id: 'r1', name: 'the last look', problem: SPENT }]
    listing(ROW, { [`DELETE ${STRATEGY}?results=true`]: refused(`the run "the last look" stays: ${SPENT}`, details) })
    const asked = await asks(opener, QUESTION_RESULTS)
    await userEvent.click(asked.getByRole('button', { name: YES_RESULTS }))
    const alert = within(await asked.findByRole('alert'))
    expect(alert.getByText(`the run "the last look" stays: ${SPENT}`)).toBeInTheDocument()
    expect(
      alert.getByText(
        'Nothing was removed. A hold-out is spent once and its run stays for good, so this strategy cannot be removed: archive it, and it leaves the lists with its results kept.',
      ),
    ).toBeInTheDocument()
  })
})

describe('removing a strategy from its page', () => {
  const ROUTES = {
    [ME]: signedIn(),
    'GET /api/v1/market/underlyings': json(CATALOGUE),
    [`GET ${STRATEGY}`]: json(DETAIL),
    [`GET ${STRATEGY}/versions/2`]: json({
      version: 2,
      spec: { ...toDocument(straddle()), name: 'the straddle' },
      schema_version: 1,
      created_ts: 0,
    }),
    [LIST]: json(page([])),
    'GET /api/v1/runs?strategy_id=s1&limit=500': json(page([run('r1'), run('r2')])),
    'GET /api/v1/sweeps?strategy_id=s1&limit=500': json(page([SWEEP])),
  }

  async function opened(extra: Record<string, Route> = {}) {
    const rendered = renderAt('/strategies/s1', { ...ROUTES, ...extra })
    await screen.findByRole('heading', { name: 'the straddle' })
    await screen.findByLabelText('The document as JSON')
    return rendered
  }

  it('removes it alone, goes to the list, and never reads the strategy again', async () => {
    const { sent, router } = await opened({ [`DELETE ${STRATEGY}`]: REMOVED })
    const asked = await asks('More actions', QUESTION)
    expect(asked.getByText('It has 2 versions.')).toBeInTheDocument()
    await userEvent.click(asked.getByRole('button', { name: YES_ALONE }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/strategies'))
    expect(changes(sent)).toEqual([{ method: 'DELETE', path: STRATEGY, csrf: 'the-csrf', body: undefined }])
    expect(await screen.findByText('No strategy yet: New strategy builds the first.')).toBeInTheDocument()
    const after = sent.slice(sent.findIndex((each) => each.method === 'DELETE') + 1)
    expect(after.filter((each) => each.path.startsWith(STRATEGY))).toEqual([])
  })

  it('counts the runs and sweeps once the page has read them, and reads nothing more to ask', async () => {
    const { sent } = await opened({ [`DELETE ${STRATEGY}?results=true`]: REMOVED })
    await userEvent.click(screen.getByRole('tab', { name: 'Runs' }))
    await screen.findByRole('table', { name: 'Sweeps of this strategy' })
    await screen.findByRole('table', { name: 'Runs of this strategy' })
    const before = sent.length
    const asked = await asks('More actions', QUESTION_RESULTS)
    expect(asked.getByText('It has 2 versions, 2 runs and 1 sweep.')).toBeInTheDocument()
    expect(asked.getByRole('radio', { name: ALONE })).toHaveAccessibleDescription(
      '2 runs and 1 sweep cite it, so it cannot go alone.',
    )
    expect(sent.slice(before)).toEqual([])
    await userEvent.click(asked.getByRole('button', { name: YES_RESULTS }))
    await waitFor(() => expect(changes(sent).map((each) => each.path)).toEqual([`${STRATEGY}?results=true`]))
  })

  it('closes on Escape with nothing sent', async () => {
    const { sent } = await opened()
    await asks('More actions', QUESTION)
    await userEvent.keyboard('{Escape}')
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    expect(changes(sent)).toEqual([])
  })

  it("is not offered on another user's strategy", async () => {
    await opened({ [ME]: signedIn('admin'), [`GET ${STRATEGY}`]: json({ ...DETAIL, owner_username: 'ben' }) })
    expect(await screen.findByText("Read only: ben's")).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'More actions' })).not.toBeInTheDocument()
  })
})

it("is not offered on a user's work, which the admin reads", async () => {
  renderAt('/admin/users/u2', {
    [ME]: signedIn('admin'),
    'GET /api/v1/admin/users?limit=500': json(page([{ id: 'u2', username: 'ben' }])),
    'GET /api/v1/strategies?owner_id=u2&archived=true&limit=100': json(page([ROW])),
    'GET /api/v1/runs?owner_id=u2&limit=100': json(page([run('r1')])),
  })
  expect(await screen.findByRole('link', { name: 'the straddle' })).toBeInTheDocument()
  expect(screen.queryByRole('button', { name: /^Actions for/ })).not.toBeInTheDocument()
  expect(screen.queryByText(/Remove/)).not.toBeInTheDocument()
})

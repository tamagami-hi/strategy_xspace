import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { DETAIL } from '../../results/fixtures'
import { resetCharts } from '../../results/plotting'
import { ME, RUN, runRoutes } from '../../results/serveRun'
import { type Route, changes, json } from '../admin/serve'
import { page } from '../runs/fixtures'
import { SWEEP } from '../sweeps/fixtures'
import { renderAt, signedIn } from '../../support/routed'

vi.mock('lightweight-charts', async () => (await import('../../results/plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const LIST = 'GET /api/v1/analyses?limit=500'
const ONE = '/api/v1/analyses/a1'
const REMOVE = 'Remove this analysis'
const YES = 'Remove the analysis'
const QUESTION = 'Remove the analysis “The full suite” of straddle Oct?'
const RUNNING = 'the analysis is running: wait for it'
const REMOVED = () => new Response(null, { status: 204 })
const ROW = {
  id: 'a1',
  kind: 'full',
  status: 'done',
  subject_kind: 'run',
  subjects: [{ id: 'r1', name: 'straddle Oct' }],
  adjustment_id: null,
  owner: { username: 'ann' },
  created_ts: 0,
  finished_ts: 0,
}
const FULL = {
  id: 'a1',
  status: 'done',
  kind: 'full',
  subject_kind: 'run',
  subject_ids: ['r1'],
  adjustment_id: null,
  parameters: {},
  seed: '1',
  starts_after_ts: null,
  summary: null,
  figures: [],
  tables: [],
}

function refused(message: string): Route {
  return json({ error: { code: 'conflict', message } }, 409)
}

async function asks(opener: string, question = QUESTION) {
  await userEvent.click(await screen.findByRole('button', { name: opener }))
  return within(screen.getByRole('alertdialog', { name: question }))
}

describe('removing an analysis from the list', () => {
  function listing(rows: unknown[], extra: Record<string, Route> = {}) {
    return renderAt('/analyses', { [ME]: signedIn(), [LIST]: json(page(rows)), ...extra })
  }

  it('says what goes and what stays, sends the removal, stays on the list and reads it again', async () => {
    let gone = false
    const { sent, router } = listing([], {
      [LIST]: () => json(page(gone ? [] : [ROW]))(undefined),
      [`DELETE ${ONE}`]: () => {
        gone = true
        return REMOVED()
      },
    })
    const asked = await asks('Remove The full suite of straddle Oct')
    expect(
      asked.getByText('Its report, figures and tables go with it. The run and its results stay.'),
    ).toBeInTheDocument()
    expect(changes(sent)).toEqual([])
    await userEvent.click(asked.getByRole('button', { name: YES }))
    expect(await screen.findByText(/^No analysis yet\./)).toBeInTheDocument()
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/analyses')
    expect(changes(sent)).toEqual([{ method: 'DELETE', path: ONE, csrf: 'the-csrf', body: undefined }])
  })

  it.each([
    ['sweep', [{ id: 'w1', name: 'the strike sweep' }], 'the strike sweep', 'The sweep and its results stay.'],
    [
      'compare',
      [
        { id: 'r1', name: 'October' },
        { id: 'r2', name: 'November' },
      ],
      'October and November',
      'Both runs and their results stay.',
    ],
  ])('names what an analysis of a %s is of, and what stays', async (kind, subjects, of, stays) => {
    listing([{ ...ROW, subject_kind: kind, subjects }])
    const asked = await asks(`Remove The full suite of ${of}`, `Remove the analysis “The full suite” of ${of}?`)
    expect(asked.getByText(`Its report, figures and tables go with it. ${stays}`)).toBeInTheDocument()
  })

  it('asks about an analysis the list showed queued that has since finished, reading the list again', async () => {
    let reads = 0
    listing([], {
      [LIST]: () => {
        reads += 1
        return json(page([{ ...ROW, status: reads === 1 ? 'queued' : 'done' }]))(undefined)
      },
    })
    const asked = await asks('Remove The full suite of straddle Oct')
    expect(
      await asked.findByText('Its report, figures and tables go with it. The run and its results stay.'),
    ).toBeInTheDocument()
    expect(asked.queryByText(/its job is cancelled/)).not.toBeInTheDocument()
  })

  it('says of a queued analysis that its job is cancelled', async () => {
    listing([{ ...ROW, status: 'queued', finished_ts: null }])
    const asked = await asks('Remove The full suite of straddle Oct')
    expect(asked.getByText('It has not started: its job is cancelled. The run and its results stay.')).toBeInTheDocument()
  })

  it.each(['claimed', 'running'])('offers no removal of a %s analysis, and gives the reason', async (status) => {
    listing([{ ...ROW, status, finished_ts: null }])
    const item = await screen.findByRole('button', { name: 'Remove The full suite of straddle Oct' })
    expect(item).toHaveAttribute('aria-disabled', 'true')
    expect(item).toHaveAccessibleDescription(RUNNING)
    await userEvent.click(item)
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
  })

  it("shows the server's refusal as it is, in the question", async () => {
    listing([ROW], { [`DELETE ${ONE}`]: refused(RUNNING) })
    const asked = await asks('Remove The full suite of straddle Oct')
    await userEvent.click(asked.getByRole('button', { name: YES }))
    expect(await asked.findByRole('alert')).toHaveTextContent(RUNNING)
  })

  it('offers nothing on an analysis of a run shared with you', async () => {
    listing([{ ...ROW, owner: { username: 'bea' } }])
    expect(await screen.findByText('shared by bea')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^(Actions for|Remove)/ })).not.toBeInTheDocument()
  })
})

describe('removing an analysis from its page', () => {
  beforeEach(resetCharts)

  function open(extra: Record<string, Route> = {}) {
    return renderAt('/analyses/a1', {
      ...runRoutes(),
      [`GET ${ONE}`]: json(FULL),
      [`GET ${ONE}/report`]: json({ status: 'complete', items: {}, failed: [], missing: {} }),
      [LIST]: json(page([])),
      ...extra,
    })
  }

  it('sends the removal, goes back to the list, and reads neither the analysis nor its report again', async () => {
    const { sent, router } = open({ [`DELETE ${ONE}`]: REMOVED })
    const asked = await asks(REMOVE)
    await userEvent.click(asked.getByRole('button', { name: YES }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/analyses'))
    expect(await screen.findByText(/^No analysis yet\./)).toBeInTheDocument()
    expect(changes(sent)).toEqual([{ method: 'DELETE', path: ONE, csrf: 'the-csrf', body: undefined }])
    const after = sent.slice(sent.findIndex((each) => each.method === 'DELETE') + 1)
    expect(after.filter((each) => each.path.startsWith(ONE))).toEqual([])
  })

  it('is disabled with its reason while the analysis runs', async () => {
    open({ [`GET ${ONE}`]: json({ ...FULL, status: 'running' }) })
    const item = await screen.findByRole('button', { name: REMOVE })
    expect(item).toHaveAttribute('aria-disabled', 'true')
    expect(item).toHaveAccessibleDescription(RUNNING)
    expect(screen.getByText(RUNNING)).toBeInTheDocument()
  })

  it('offers it to the owner of a sweep and of both runs of a comparison', async () => {
    const swept = open({
      [`GET ${ONE}`]: json({ ...FULL, subject_kind: 'sweep', subject_ids: ['w1'] }),
      'GET /api/v1/sweeps/w1': json({ ...SWEEP, owner: { username: 'ann' } }),
    })
    await asks(REMOVE, 'Remove the analysis “The full suite” of straddle, version 2?')
    swept.view.unmount()
    open({
      [`GET ${ONE}`]: json({ ...FULL, subject_kind: 'compare', subject_ids: ['r1', 'r2'] }),
      'GET /api/v1/runs/r2': json({ ...DETAIL, id: 'r2', name: 'November' }),
    })
    await asks(REMOVE, 'Remove the analysis “The full suite” of straddle Oct and November?')
  })

  it.each<[string, Record<string, Route>]>([
    ['a grantee', { [`GET ${RUN}`]: json({ ...DETAIL, owner: { username: 'ben' }, shared_by: 'ben' }) }],
    ["the admin reading another user's", { [ME]: signedIn('admin'), [`GET ${RUN}`]: json({ ...DETAIL, owner: { username: 'ben' } }) }],
    [
      "the reader of a comparison of another user's runs",
      {
        [`GET ${ONE}`]: json({ ...FULL, subject_kind: 'compare', subject_ids: ['r1', 'r2'] }),
        'GET /api/v1/runs/r2': json({ ...DETAIL, id: 'r2', owner: { username: 'ben' }, shared_by: 'ben' }),
      },
    ],
  ])('offers nothing to %s', async (_, extra) => {
    open(extra)
    expect(await screen.findByRole('heading', { name: 'Analysis: the full suite' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: REMOVE })).not.toBeInTheDocument()
  })

  it('leaves the run it was of without it, when the server then says so', async () => {
    let gone = false
    const listed = [{ analysis_id: 'a1', adjustment_id: null, kind: 'full', status: 'done' }]
    const { router } = open({
      [`GET ${RUN}`]: () => json({ ...DETAIL, analyses: gone ? [] : listed })(undefined),
      [`DELETE ${ONE}`]: () => {
        gone = true
        return REMOVED()
      },
    })
    const asked = await asks(REMOVE)
    await userEvent.click(asked.getByRole('button', { name: YES }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/analyses'))
    await router.navigate({ to: '/runs/$id', params: { id: 'r1' } })
    await userEvent.click(await screen.findByRole('tab', { name: 'Statistics' }))
    const region = within(await screen.findByRole('region', { name: 'Statistics' }))
    expect(await region.findByText('This view has no analysis.')).toBeInTheDocument()
    expect(region.queryByRole('link', { name: 'Open this analysis' })).not.toBeInTheDocument()
  })

  it('shows a sweep whose analysis is gone as having none, with no promise of one', async () => {
    renderAt('/sweeps/w1', {
      [ME]: signedIn(),
      'GET /api/v1/sweeps/w1': json({ ...SWEEP, analysis_id: null }),
      'GET /api/v1/sweeps/w1/trials?limit=500': json(page([])),
    })
    await userEvent.click(await screen.findByRole('tab', { name: 'Analysis' }))
    expect(await screen.findByText('This sweep has no analysis.')).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'Open this analysis' })).not.toBeInTheDocument()
  })
})

describe('an analysis whose outputs a newer one replaced', () => {
  beforeEach(resetCharts)
  const REPLACED = 'Its outputs were replaced by a newer analysis, so it has none to show.'
  const NO_REPORT = json({ error: { code: 'not_found', message: 'not found' } }, 404)

  it('says so on its own page and on the run, never a bare "not found"', async () => {
    const analysed = renderAt('/analyses/a1', { ...runRoutes(), [`GET ${ONE}`]: json(FULL), [`GET ${ONE}/report`]: NO_REPORT })
    expect(await screen.findByText(REPLACED)).toBeInTheDocument()
    expect(screen.queryByText(/not found/)).not.toBeInTheDocument()
    analysed.view.unmount()
    const listed = [{ analysis_id: 'a1', adjustment_id: null, kind: 'full', status: 'done' }]
    renderAt('/runs/r1', {
      ...runRoutes({ [`GET ${RUN}`]: json({ ...DETAIL, analyses: listed }) }),
      [`GET ${ONE}`]: json(FULL),
      [`GET ${ONE}/report`]: NO_REPORT,
    })
    await userEvent.click(await screen.findByRole('tab', { name: 'Statistics' }))
    const region = within(await screen.findByRole('region', { name: 'Statistics' }))
    expect(await region.findByText(REPLACED)).toBeInTheDocument()
    expect(region.queryByText(/not found/)).not.toBeInTheDocument()
  })

  it('says so on the sweep from what the analysis wrote, reading no report', async () => {
    const summary = { status: 'complete', failed: [], figures: ['cscv'], tables: ['trials'] }
    const { sent } = renderAt('/sweeps/w1', {
      [ME]: signedIn(),
      'GET /api/v1/sweeps/w1': json({ ...SWEEP, analysis_id: 'a1' }),
      'GET /api/v1/sweeps/w1/trials?limit=500': json(page([])),
      [`GET ${ONE}`]: json({ ...FULL, subject_kind: 'sweep', subject_ids: ['w1'], summary }),
      [`GET ${ONE}/report`]: NO_REPORT,
    })
    await userEvent.click(await screen.findByRole('tab', { name: 'Analysis' }))
    expect(await screen.findByText(REPLACED)).toBeInTheDocument()
    expect(sent.some((each) => each.path.endsWith('/report'))).toBe(false)
  })
})

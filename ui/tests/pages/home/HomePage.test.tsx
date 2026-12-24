import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it } from 'vitest'
import { json } from '../admin/serve'
import { metrics } from '../../results/fixtures'
import {
  ACTIVE_JOBS_PATH,
  CLOSE_1540,
  FINISHED_JOBS_PATH,
  RUNS_PATH,
  SHARED_PATH,
  STRATEGIES_PATH,
  job,
  page,
  run,
  shared,
} from '../runs/fixtures'
import { SWEEP } from '../sweeps/fixtures'
import { SWEEPS_PATH, renderHome, renderPlainHome } from './homeFixtures'

function strategy(id: string, updated: number) {
  return { id, name: `strategy ${id}`, latest_version: 3, updated_ts: updated, runs: 0, copied_from: null }
}

function unknownNet() {
  const base = metrics(0, 4)
  return { ...base, net_pnl: { value: null, n: 7, unit: 'paise' } }
}

const UNKNOWNS = {
  causes: [
    {
      part: 'brokerage',
      fills: 51,
      trades: 10,
      days: 3,
      first_day: '2026-10-01',
      last_day: '2026-10-30',
      no_plan_row: [{ plan: 'Basic Brokerage', instrument_kind: 'index_option', from: '2026-11-02' }],
    },
  ],
  metrics: { net_pnl: [0] },
}

function rowsOf(table: HTMLElement) {
  return within(table)
    .getAllByRole('row')
    .slice(1)
    .map((row) => within(row).getAllByRole('cell').map((cell) => cell.textContent))
}

describe('the home', () => {
  beforeEach(() => localStorage.clear())

  it('leads with the latest finished run: its gross, its net with its basis, and its trades', async () => {
    renderHome({ [RUNS_PATH]: json(page([run('r1'), run('r2'), run('r3', { status: 'running', metrics: null })])) })
    expect(await screen.findByRole('heading', { level: 1, name: 'Home' })).toBeInTheDocument()
    const hero = await screen.findByRole('region', { name: 'Your latest result' })
    expect(within(hero).getByRole('link', { name: 'run r2' })).toHaveAttribute('href', '/runs/r2')
    const figures = within(hero).getAllByRole('group').map((group) => group.textContent)
    expect(figures).toEqual(['Gross P&L-₹1,950.00', 'Net P&L₹349.00', 'Trades13 positions'])
    expect(within(hero).getByText('7 days · excl. brokerage')).toBeInTheDocument()
    expect(within(hero).getByRole('group', { name: 'Net P&L' }).querySelector('[data-tone]')).toHaveAttribute(
      'data-tone',
      'gain',
    )
    expect(within(hero).getByRole('link', { name: 'Open the result' })).toHaveAttribute('href', '/runs/r2')
  })

  it('says beside the net that positions were left out of it, in the lead and in the list', async () => {
    const said = '1 position left out: an exit had no price'
    const left = { ...metrics(34900, 13), labels: ['excl. brokerage', said] }
    renderHome({ [RUNS_PATH]: json(page([run('r1', { metrics: left })])) })
    const hero = await screen.findByRole('region', { name: 'Your latest result' })
    expect(await within(hero).findByText(`7 days · excl. brokerage · ${said}`)).toBeInTheDocument()
    expect(await screen.findByRole('table', { name: 'Recent results' })).toHaveTextContent(said)
  })

  it('keeps an unknown net unknown, in the tone for unknown, and names its cause where the route gives one', async () => {
    renderHome({
      [RUNS_PATH]: json(page([run('r1', { metrics: unknownNet() })])),
      'GET /api/v1/runs/r1/metrics?adjustment=base': json({ view: 'base', metrics: unknownNet(), unknown: UNKNOWNS }),
    })
    const hero = await screen.findByRole('region', { name: 'Your latest result' })
    const net = within(hero).getByRole('group', { name: 'Net P&L' })
    expect(net).toHaveTextContent('Net P&Lunknown')
    expect(net.querySelector('[data-tone]')).toHaveAttribute('data-tone', 'unknown')
    expect(
      await within(hero).findByText(
        'Net is unknown: Brokerage unknown on 51 fills over 3 days, 2026-10-01 to 2026-10-30: ' +
          'Basic Brokerage has no row in force for index options before 2026-11-02',
      ),
    ).toBeInTheDocument()
    const recent = await screen.findByRole('table', { name: 'Recent results' })
    expect(rowsOf(recent)[0][2]).toBe('unknown7 days · excl. brokerage')
  })

  it('lists your runs, your sweeps and the runs shared with you, each with its net P&L and its basis', async () => {
    renderHome({
      [RUNS_PATH]: json(page([run('r1'), run('r2', { metrics: metrics(-5000, 2, []) }), run('r3', { status: 'failed' })])),
      [SWEEPS_PATH]: json(page([{ ...SWEEP, run_fields: { name: 'strike sweep', date_from: '2026-10-01', date_to: '2026-10-29' } }])),
      [SHARED_PATH]: json(page([shared('x1')])),
    })
    const recent = await screen.findByRole('table', { name: 'Recent results' })
    expect(rowsOf(recent)).toEqual([
      ['run r22026-10-19 to 2026-10-28, 2 positions, 4 legs', 'straddle, version 2', '-₹50.007 days'],
      ['run r12026-10-19 to 2026-10-28, 13 positions, 26 legs', 'straddle, version 2', '₹349.007 days · excl. brokerage'],
      [
        'strike sweep2026-10-01 to 2026-10-29, 6 of 6 trials',
        'straddle, version 2',
        '₹900.00best trial by Net P&L, 7 days · excl. brokerage',
      ],
      ['shared x1shared by bea', 'iron fly', '-₹50.007 days · excl. brokerage'],
    ])
    expect(within(recent).getByRole('link', { name: 'strike sweep' })).toHaveAttribute('href', '/sweeps/w1')
    expect(within(recent).getByRole('link', { name: 'shared x1' })).toHaveAttribute('href', '/runs/x1')
    const card = screen.getByRole('region', { name: 'Recent results' })
    expect(within(card).getByRole('link', { name: 'All runs' })).toHaveAttribute('href', '/runs')
  })

  it('says how to fill each card while there is nothing to show', async () => {
    renderHome()
    const hero = await screen.findByRole('region', { name: 'Your latest result' })
    expect(hero).toHaveTextContent('No finished run yet. Set up a run of one of your strategies, and its result leads here.')
    expect(within(hero).getByRole('link', { name: 'Set up a run' })).toHaveAttribute('href', '/runs/new?strategy=')
    expect(screen.getByRole('region', { name: 'Recent results' })).toHaveTextContent(
      'No result yet. A run or a sweep shows here with its net P&L once it is done.',
    )
    const activity = screen.getByRole('region', { name: 'Activity' })
    expect(activity).toHaveTextContent('Nothing is running or queued. A run, sweep or analysis you start waits here.')
    expect(activity).toHaveTextContent('No job has finished yet.')
    const strategies = screen.getByRole('region', { name: 'Strategies' })
    expect(strategies).toHaveTextContent('No strategy yet. Build one, then run or sweep it from here.')
    expect(within(strategies).getByRole('link', { name: 'Build a strategy' })).toHaveAttribute('href', '/strategies/new')
  })

  it('strips the running and queued jobs, and lists the last finished, newest first, by name', async () => {
    renderHome({
      [RUNS_PATH]: json(page([run('run-1', { name: 'the October run' })])),
      [ACTIVE_JOBS_PATH]: json(
        page([job('3', { starts_after_ts: CLOSE_1540 }), job('2', { status: 'running', progress: { days_done: 3, days_total: 7 } })]),
      ),
      [FINISHED_JOBS_PATH]: json(
        page([
          job('4', { status: 'failed', kind: 'analysis', target: { analysis_id: 'a4' }, analysis: null, finished_ts: CLOSE_1540 }),
          job('1', { status: 'done', finished_ts: CLOSE_1540 - 60_000, progress: { days_total: 7, days_traded: 6 } }),
        ]),
      ),
    })
    const strip = await screen.findByRole('list', { name: 'Running and queued' })
    expect(within(strip).getAllByRole('listitem').map((row) => row.textContent)).toEqual([
      'RunThe runqueuedstarts after 15:40',
      'RunThe runrunning3 of 7 days',
    ])
    const finished = screen.getByRole('list', { name: 'Finished lately' })
    expect(within(finished).getAllByRole('listitem').map((row) => row.textContent)).toEqual([
      '2026-10-30 15:40an analysis since removedfailed',
      '2026-10-30 15:39Runthe October rundone',
    ])
    expect(within(finished).getByRole('link', { name: 'the October run' })).toHaveAttribute('href', '/runs/run-1')
    const card = screen.getByRole('region', { name: 'Activity' })
    expect(within(card).getByRole('link', { name: 'Jobs' })).toHaveAttribute('href', '/jobs')
  })

  it('names an analysis by what it analysed, waiting or finished, from the jobs alone, and links to it', async () => {
    const analysed = (id: string, kind: 'run' | 'compare' | 'sweep', subjects: { id: string; name: string | null }[], patch = {}) =>
      job(id, { kind: 'analysis', target: { analysis_id: `a${id}` }, analysis: { subject_kind: kind, subjects }, ...patch })
    const { sent } = renderHome({
      [ACTIVE_JOBS_PATH]: json(
        page([
          analysed('2', 'compare', [
            { id: 'r1', name: 'the straddle' },
            { id: 'r2', name: 'the strangle' },
          ], { status: 'running' }),
        ]),
      ),
      [FINISHED_JOBS_PATH]: json(
        page([
          job('4', { status: 'done', kind: 'analysis', target: { analysis_id: 'a4' }, analysis: null, finished_ts: CLOSE_1540 - 180_000 }),
          analysed('3', 'sweep', [{ id: 'w1', name: null }], { status: 'done', finished_ts: CLOSE_1540 - 120_000 }),
          analysed('1', 'run', [{ id: 'r1', name: 'NIFTY 09:20 short straddle, 2026-07-23 to 2026-11-23' }], {
            status: 'done',
            finished_ts: CLOSE_1540 - 60_000,
          }),
        ]),
      ),
    })
    const strip = await screen.findByRole('list', { name: 'Running and queued' })
    expect(within(strip).getByRole('link', { name: 'Analysis of the straddle and the strangle' })).toHaveAttribute('href', '/analyses/a2')
    const finished = screen.getByRole('list', { name: 'Finished lately' })
    expect(within(finished).getAllByRole('link').map((link) => link.textContent)).toEqual([
      'Analysis of NIFTY 09:20 short straddle, 2026-07-23 to 2026-11-23',
      'Analysis of a sweep since removed',
    ])
    expect(within(finished).getAllByRole('listitem')[2]).toHaveTextContent('an analysis since removed')
    expect(within(finished).getAllByRole('listitem')[0]).toHaveTextContent(
      /^2026-10-30 15:39Analysis of NIFTY 09:20 short straddle, 2026-07-23 to 2026-11-23done$/,
    )
    expect(sent.filter((each) => each.path.startsWith('/api/v1/analyses'))).toEqual([])
  })

  it('names a market read and the charts after it by what each does', async () => {
    const subjects = [{ id: 'r1', name: 'the straddle' }]
    const follow = (id: string, kind: string, title: string, finished: number) =>
      job(id, {
        kind,
        status: 'done',
        target: { analysis_id: `a${id}` },
        analysis: { subject_kind: 'run', subjects, title },
        finished_ts: finished,
      })
    renderHome({
      [FINISHED_JOBS_PATH]: json(
        page([follow('2', 'analysis', 'Charts of the margin', CLOSE_1540), follow('1', 'market_read', 'Margin', CLOSE_1540 - 60_000)]),
      ),
    })
    const finished = within(await screen.findByRole('list', { name: 'Finished lately' }))
    expect(finished.getAllByRole('link').map((link) => link.textContent)).toEqual([
      'Charts of the margin of the straddle',
      'Margin of the straddle',
    ])
  })

  it('names an analysis job an older server sends without its analysis as the analysis, never as removed', async () => {
    const older = job('5', { status: 'done', kind: 'analysis', target: { analysis_id: 'a5' }, finished_ts: CLOSE_1540 })
    renderHome({ [FINISHED_JOBS_PATH]: json(page([older])) })
    const finished = within(await screen.findByRole('list', { name: 'Finished lately' }))
    const [only] = finished.getAllByRole('listitem')
    expect(only).not.toHaveTextContent('since removed')
    expect(within(only).getByRole('link', { name: 'The analysis' })).toHaveAttribute('href', '/analyses/a5')
  })

  it('says a finished job is of a run or a sweep since removed, and links it nowhere, once its list is read', async () => {
    renderHome({
      [RUNS_PATH]: json(page([run('run-9')])),
      [SWEEPS_PATH]: json({ error: { code: 'internal', message: 'the sweeps could not be read' } }, 500),
      [FINISHED_JOBS_PATH]: json(
        page([
          job('1', { status: 'done', finished_ts: CLOSE_1540 }),
          job('2', { status: 'done', kind: 'sweep', target: { sweep_id: 'w9' }, finished_ts: CLOSE_1540 - 60_000 }),
        ]),
      ),
    })
    const finished = within(await screen.findByRole('list', { name: 'Finished lately' }))
    const [first, second] = finished.getAllByRole('listitem')
    expect(first).toHaveTextContent('2026-10-30 15:40Runa run since removeddone')
    expect(within(first).queryByRole('link')).not.toBeInTheDocument()
    expect(within(second).getByRole('link', { name: 'The sweep' })).toHaveAttribute('href', '/sweeps/w9')
  })

  it('shows the five strategies changed most recently, each with a run and a sweep of its latest version', async () => {
    const strategies = [1, 7, 3, 6, 2, 5, 4].map((updated) => strategy(`s${updated}`, updated))
    renderHome({ [STRATEGIES_PATH]: json(page(strategies)) })
    const list = await screen.findByRole('list', { name: 'Changed most recently' })
    const names = within(list)
      .getAllByRole('listitem')
      .map((item) => within(item).getAllByRole('link')[0].textContent)
    expect(names).toEqual(['strategy s7', 'strategy s6', 'strategy s5', 'strategy s4', 'strategy s3'])
    expect(within(list).getByRole('link', { name: 'strategy s7' })).toHaveAttribute('href', '/strategies/s7')
    expect(within(list).getByRole('link', { name: 'New run of strategy s7' })).toHaveAttribute(
      'href',
      '/runs/new?strategy=s7&version=3',
    )
    expect(within(list).getByRole('link', { name: 'New sweep of strategy s7' })).toHaveAttribute(
      'href',
      '/sweeps/new?strategy=s7&version=3',
    )
    const card = screen.getByRole('region', { name: 'Strategies' })
    expect(within(card).getByRole('link', { name: 'All strategies' })).toHaveAttribute('href', '/strategies')
  })

  it('opens run setup from the new run button, and the builder from the new strategy button', async () => {
    const { router } = renderHome()
    expect(await within(await screen.findByRole('banner')).findByRole('link', { name: 'New strategy' })).toHaveAttribute(
      'href',
      '/strategies/new',
    )
    await userEvent.click(screen.getByRole('button', { name: 'New run' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs/new'))
  })

  it('says which list could not be read and keeps the others', async () => {
    renderHome({
      [RUNS_PATH]: json({ error: { code: 'internal', message: 'the runs could not be read' } }, 500),
      [SHARED_PATH]: json(page([shared('x1')])),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('the runs could not be read')
    expect(await screen.findByRole('link', { name: 'shared x1' })).toBeInTheDocument()
  })

  it("asks a plain user's home nothing of the admin's routes or the service's health, and shows no admin card", async () => {
    const { sent } = renderPlainHome({ [RUNS_PATH]: json(page([run('r1')])) })
    await screen.findByRole('region', { name: 'Your latest result' })
    await waitFor(() => expect(sent.some((each) => `GET ${each.path}` === SWEEPS_PATH)).toBe(true))
    const asked = sent.map((each) => each.path)
    expect(asked.filter((path) => path.startsWith('/api/v1/admin') || path === '/health')).toEqual([])
    expect(screen.queryByRole('region', { name: 'Admin' })).not.toBeInTheDocument()
  })
})

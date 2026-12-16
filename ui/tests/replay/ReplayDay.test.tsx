import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { FakeEventSource } from '../support/fakeEventSource'
import { renderAt } from '../support/routed'
import type { Instrument } from '../../src/api/types/replay'
import { FUTURE, GRID, state, stubFrames } from './fixtures'
import { resetCharts } from './lightweightCharts'
import { CATALOGUE, DAY, OPTIONS, PATH, PICKING, changeTheDay, futuresPath, openedReply, pressWatch, replayRoutes, sender, streamOf, watch, watchWithTheStraddle } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const STOCK_DAY = { date: DAY, in_store: true, seconds: 22_460, expiry: null, schema_version: null, axis_trusted: true }
const STOCK_FUTURE: Instrument = { ...FUTURE, key: 'SFUT:NFO:RELIANCE:2026-11-24', kind: 'SFUT', underlying: 'RELIANCE' }
const STOCK_STRATEGIES = {
  items: [{ id: 's9', name: 'the shares', latest_version: 1, updated_ts: 0, runs: 0, underlyings: ['RELIANCE'] }],
  next_cursor: null,
  total: 1,
}
const [NIFTY_ENTRY] = CATALOGUE.underlyings
const WIDE = {
  ...CATALOGUE,
  underlyings: [
    { ...NIFTY_ENTRY, name: 'INDIAVIX', instruments: [{ ...OPTIONS, instrument: 'spot' as const }] },
    NIFTY_ENTRY,
    { ...NIFTY_ENTRY, name: 'RELIANCE', kind: 'stock' as const, instruments: [{ ...OPTIONS, instrument: 'equity' as const, source: 'STOCKS' }] },
  ],
}

function form() {
  return screen.queryByRole('form', { name: 'Open a day' })
}

describe('choosing the day', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('offers the days of the chosen underlying and opens one on asking, not before', async () => {
    const { sent } = renderAt(PATH, replayRoutes())
    await screen.findByRole('option', { name: /2026-10-29/ })
    expect(changes(sent)).toEqual([])
    await pressWatch()
    const clock = await screen.findByRole('timer', { name: 'Replay clock' })
    expect(clock).toHaveTextContent('09:15:00')
    expect(changes(sent)[0]).toMatchObject({ method: 'POST', path: '/api/v1/replays', csrf: 'the-csrf' })
    expect(changes(sent)[0].body).toEqual({ date: DAY, underlying: 'NIFTY' })
    expect(streamOf().url).toBe('/api/v1/replays/r1/stream')
  })

  it('offers the indices with their chains and the F&O stocks, and says so of one a link names that has no day', async () => {
    renderAt(`/replay?date=${DAY}&underlying=INDIAVIX`, replayRoutes({ 'GET /api/v1/market/underlyings': json(WIDE) }))
    await screen.findByRole('option', { name: 'NIFTY' })
    const offered = [...screen.getByLabelText<HTMLSelectElement>('Underlying').options].map((each) => each.textContent)
    expect(offered).toEqual(['choose one', 'NIFTY', 'RELIANCE'])
    expect(screen.getByRole('group', { name: 'Indices, with their option chains' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'F&O stocks' })).toBeInTheDocument()
    expect(screen.getByText('INDIAVIX has no day of its own in the archive to replay.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Watch the day' })).toBeDisabled()
  })

  it("lists a stock's days from the STOCKS file, offers its own strategies, and opens one, its option charts greyed out", async () => {
    const opened = { replay_id: 'r1', grid: GRID, chain: null }
    const { sent } = renderAt(
      `/replay?date=${DAY}&underlying=RELIANCE`,
      replayRoutes({
        'GET /api/v1/market/underlyings': json(WIDE),
        'GET /api/v1/market/days?source=stocks': json({ days: [STOCK_DAY] }),
        [`GET ${futuresPath('RELIANCE', DAY, 'SFUT')}`]: json({ items: [STOCK_FUTURE], next_cursor: null, total: 1 }),
        'POST /api/v1/replays': json(opened, 201),
        'GET /api/v1/strategies?limit=500': json(STOCK_STRATEGIES),
      }),
    )
    await screen.findByRole('option', { name: DAY })
    expect(await screen.findByRole('option', { name: 'the shares (RELIANCE)' })).toBeEnabled()
    expect(screen.getByText(/A stock has no option chain/)).toBeInTheDocument()
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(changes(sent)[0].body).toEqual({ date: DAY, underlying: 'RELIANCE' })
    expect(screen.queryByRole('button', { name: /option chain/i })).not.toBeInTheDocument()
    const chart = (await screen.findAllByLabelText<HTMLSelectElement>('Chart of'))[0]
    expect(within(chart).getByRole('option', { name: 'ATM straddle' })).toBeDisabled()
    expect(within(chart).getByRole('option', { name: 'RELIANCE future 2026-11-24' })).toBeEnabled()
  })

  it('offers the newest day first, and says which is slower for not being in the store', async () => {
    renderAt('/replay?underlying=NIFTY', replayRoutes())
    await screen.findByRole('option', { name: DAY })
    const days = [...screen.getByLabelText<HTMLSelectElement>('Day').options].map((each) => each.textContent)
    expect(days).toEqual(['choose one', DAY, '2026-10-28 (not stored yet, slower)', '2026-08-20 (axis untrusted, left out)'])
  })

  it('lists a day whose axis is untrusted but will not open it', async () => {
    renderAt('/replay?underlying=NIFTY', replayRoutes())
    expect(await screen.findByRole('option', { name: /2026-08-20/ })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Watch the day' })).toBeDisabled()
  })

  it('shows why the days could not be read, and opens nothing', async () => {
    renderAt('/replay?underlying=NIFTY', replayRoutes({
      'GET /api/v1/market/days?source=index:NIFTY': json({ error: { code: 'internal', message: 'the server failed' } }, 500),
    }))
    expect(await screen.findByRole('alert')).toHaveTextContent('the server failed')
    expect(screen.getByRole('button', { name: 'Watch the day' })).toBeDisabled()
  })

  it('says why a day could not be opened, and keeps the choices to try again', async () => {
    renderAt(PATH, replayRoutes({ 'POST /api/v1/replays': json({ error: { code: 'not_found', message: 'no such day' } }, 404) }))
    await screen.findByRole('option', { name: DAY })
    await pressWatch()
    expect(await screen.findByRole('alert')).toHaveTextContent('no such day')
    expect(form()).toBeVisible()
    expect(screen.getByRole('button', { name: 'Watch the day' })).toBeEnabled()
  })

  it('folds to one line once a day is watched, and opens again to change it or to keep it', async () => {
    await watch()
    expect(screen.getByText(`Watching ${DAY}, NIFTY, without a strategy`)).toBeInTheDocument()
    expect(form()).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Change the day' })).toHaveAttribute('aria-expanded', 'false')
    await changeTheDay()
    expect(form()).toBeVisible()
    expect(screen.getByLabelText('Day')).toHaveValue(DAY)
    await userEvent.click(screen.getByRole('button', { name: 'Keep this day' }))
    expect(form()).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Change the day' })).toBeInTheDocument()
  })

  it('names the strategy watched and that brokerage is left out without a plan', async () => {
    await watchWithTheStraddle()
    expect(screen.getByText(`Watching ${DAY}, NIFTY, with straddle, version 3, excl. brokerage`)).toBeInTheDocument()
  })

  it("puts the strategy's settings in a row of their own, only once one is picked", async () => {
    renderAt(PATH, replayRoutes(PICKING))
    await screen.findByRole('option', { name: 'straddle (NIFTY)' })
    for (const name of ['Version', 'Fills at', 'Fill delay, seconds', 'Capital, ₹', 'Brokerage plan']) {
      expect(screen.queryByLabelText(name)).not.toBeInTheDocument()
    }
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's1')
    for (const name of ['Version', 'Fills at', 'Fill delay, seconds', 'Capital, ₹', 'Brokerage plan']) {
      expect(await screen.findByLabelText(name)).toBeInTheDocument()
    }
  })
})

describe('one day at a time', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('keeps the replay open and its stream heard while another page is visited, and shows it on coming back', async () => {
    const frames = stubFrames()
    const { sent, router, stream } = await watch()
    await act(() => router.navigate({ to: '/jobs' }))
    await screen.findByRole('heading', { name: 'Jobs' })
    expect(changes(sent).some((each) => each.method === 'DELETE')).toBe(false)
    expect(stream.closed).toBe(false)
    sender(stream, frames)(['state', state(90)])
    await act(() => router.navigate({ to: '/replay' }))
    expect(await screen.findByText(`Watching ${DAY}, NIFTY, without a strategy`)).toBeInTheDocument()
    await waitFor(() => expect(screen.getByRole('timer', { name: 'Replay clock' })).toHaveTextContent('09:16:30'))
    expect(FakeEventSource.opened.filter((each) => each.url === '/api/v1/replays/r1/stream')).toHaveLength(1)
    expect(changes(sent).filter((each) => each.method === 'POST' && each.path === '/api/v1/replays')).toHaveLength(1)
  })

  it('closes the kept replay and its stream on signing out, before the logout', async () => {
    const { sent, stream } = await watch()
    await userEvent.click(await screen.findByRole('button', { name: /^Account: / }))
    await userEvent.click(screen.getByRole('menuitem', { name: 'Sign out' }))
    await waitFor(() => expect(changes(sent).at(-1)?.path).toBe('/api/v1/auth/logout'))
    const [closed, logout] = changes(sent).slice(-2)
    expect(closed).toMatchObject({ method: 'DELETE', path: '/api/v1/replays/r1', csrf: 'the-csrf' })
    expect(logout).toMatchObject({ method: 'POST', path: '/api/v1/auth/logout' })
    expect(stream.closed).toBe(true)
  })

  it('closes an older session first when another is opened, and says so', async () => {
    let opened = 0
    const routes = replayRoutes({
      'POST /api/v1/replays': () => {
        opened += 1
        return Response.json(openedReply(`r${opened}`), { status: 201 })
      },
      'GET /api/v1/replays/r2': json(state(0, { playing: false })),
    })
    const { sent, stream } = await watch(PATH, routes)
    await changeTheDay()
    await pressWatch()
    await screen.findByText(`The earlier replay of ${DAY}, NIFTY, was closed first.`)
    expect(changes(sent).map((each) => `${each.method} ${each.path}`)).toEqual([
      'POST /api/v1/replays',
      'DELETE /api/v1/replays/r1',
      'POST /api/v1/replays',
    ])
    expect(stream.closed).toBe(true)
    expect(streamOf('r2').closed).toBe(false)
    await waitFor(() => expect(form()).not.toBeInTheDocument())
  })

  it('opens the next session even when the older one had already gone', async () => {
    const routes = replayRoutes({
      'DELETE /api/v1/replays/r1': json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    const { sent } = await watch(PATH, routes)
    await changeTheDay()
    await pressWatch()
    await waitFor(() => expect(changes(sent).at(-1)).toMatchObject({ method: 'POST', path: '/api/v1/replays' }))
    expect(changes(sent)).toHaveLength(3)
  })

  it('opens the choices again when the next day could not be opened', async () => {
    let opened = 0
    const routes = replayRoutes({
      'POST /api/v1/replays': () => {
        opened += 1
        return opened === 1
          ? Response.json(openedReply(), { status: 201 })
          : Response.json({ error: { code: 'not_found', message: 'no such day' } }, { status: 404 })
      },
    })
    await watch(PATH, routes)
    await changeTheDay()
    await pressWatch()
    expect(await screen.findByRole('alert')).toHaveTextContent('no such day')
    expect(form()).toBeVisible()
    expect(screen.queryByText(/^Watching/)).not.toBeInTheDocument()
    expect(screen.queryByRole('timer', { name: 'Replay clock' })).not.toBeInTheDocument()
  })

  it("says so when the server closed a session of this user's that this page did not hold", async () => {
    await watch(PATH, replayRoutes({ 'POST /api/v1/replays': json(openedReply('r1', { closed_replay_id: 'r0' }), 201) }))
    expect(screen.getByText('An older replay of yours was closed first.')).toBeInTheDocument()
  })
})

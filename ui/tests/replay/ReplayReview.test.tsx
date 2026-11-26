import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { replayStore } from '../../src/replay/replayStore'
import { changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { pane } from './chartPage'
import { ATM, HIGHER, state, stubFrames } from './fixtures'
import { resetCharts } from './lightweightCharts'
import { CATALOGUE, DAY, OPTIONS, PATH, replayRoutes, sender, watch } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const LOOKS = 'strategyspace.replay.charts'

describe('what the review of the replay found', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('keeps Watch the day off while a day from an earlier visit is still opening, and opens none', async () => {
    replayStore.open(true)
    const { sent } = renderAt(PATH, replayRoutes())
    await screen.findByRole('option', { name: /2026-10-29/ })
    const button = screen.getByRole('button', { name: 'Watch the day' })
    expect(button).toBeDisabled()
    await userEvent.click(button)
    expect(changes(sent).filter((each) => each.path === '/api/v1/replays')).toEqual([])
    act(() => replayStore.open(false))
    await waitFor(() => expect(button).toBeEnabled())
  })

  it('shows the first charts it chose when the page comes back, though the spot has moved', async () => {
    localStorage.setItem(LOOKS, JSON.stringify({ layout: 'four', looks: [] }))
    const frames = stubFrames()
    const { router, stream } = await watch()
    const send = sender(stream, frames)
    send(['state', state(60)])
    const strikeOf = (at: string) => pane(at).getByLabelText<HTMLSelectElement>('Strike').value
    await waitFor(() => expect(strikeOf('3')).toBe(String(ATM)))
    await act(() => router.navigate({ to: '/jobs' }))
    await screen.findByRole('heading', { name: 'Jobs' })
    send(['state', state(90, { spot_paise: HIGHER + 100 })])
    await act(() => router.navigate({ to: '/replay' }))
    await screen.findByRole('region', { name: 'Chart 3' })
    expect(strikeOf('3')).toBe(String(ATM))
    expect(strikeOf('4')).toBe(String(ATM))
  })

  it('lists a stock only on the days the catalogue holds it', async () => {
    const [nifty] = CATALOGUE.underlyings
    const equity = { ...OPTIONS, instrument: 'equity' as const, source: 'STOCKS', first_date: '2026-10-28', last_date: '2026-10-28' }
    const wide = { ...CATALOGUE, underlyings: [nifty, { ...nifty, name: 'RELIANCE', kind: 'stock' as const, instruments: [equity] }] }
    const days = { days: [DAY, '2026-10-28', '2026-10-27'].map((date) => ({ date, in_store: true, seconds: 1, expiry: null, schema_version: null, axis_trusted: true })) }
    renderAt(`/replay?underlying=RELIANCE`, replayRoutes({
      'GET /api/v1/market/underlyings': json(wide),
      'GET /api/v1/market/days?source=stocks': json(days),
    }))
    await screen.findByRole('option', { name: '2026-10-28' })
    const offered = within(screen.getByLabelText('Day')).getAllByRole('option').map((each) => each.textContent)
    expect(offered).toEqual(['choose one', '2026-10-28'])
  })
})

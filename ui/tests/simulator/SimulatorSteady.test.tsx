import { act, screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { replayStore } from '../../src/replay/replayStore'
import { renderAt } from '../support/routed'
import { CHAIN, GRID, at } from '../replay/fixtures'
import { CATALOGUE } from '../replay/page'
import { SIM_PATH, chainAt, chainPath, held, simRoutes, simState, simulate } from './page'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

describe('the simulator keeps still while it reads', () => {
  it('draws the day picker only once the underlyings are read', async () => {
    const catalogue = held()
    renderAt(SIM_PATH, simRoutes({ 'GET /api/v1/market/underlyings': catalogue.later }))
    expect(await screen.findByRole('heading', { level: 1, name: 'Simulator' })).toBeInTheDocument()
    expect(screen.queryByRole('form', { name: 'Open a day' })).not.toBeInTheDocument()
    expect(screen.getByRole('status', { name: 'Reading the underlyings' })).toBeInTheDocument()
    catalogue.answer(CATALOGUE)
    expect(await screen.findByRole('form', { name: 'Open a day' })).toBeInTheDocument()
    expect(screen.queryByRole('status', { name: 'Reading the underlyings' })).not.toBeInTheDocument()
  })

  it('draws the book and the time bar only once the replay has its first state', async () => {
    const first = held()
    const { send } = await simulate(simRoutes({ 'GET /api/v1/replays/r1': first.later }), null)
    expect(screen.queryByRole('tablist', { name: 'The book' })).not.toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Time' })).not.toBeInTheDocument()
    send(['state', simState(0)])
    expect(await screen.findByRole('tablist', { name: 'The book' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'Time' })).toBeInTheDocument()
    expect(screen.queryByRole('status', { name: 'Opening the day' })).not.toBeInTheDocument()
  })

  it('keeps the chain it shows while the next second is read', async () => {
    const later = held()
    const { send } = await simulate(simRoutes({ [`GET ${chainPath(at(60))}`]: later.later }))
    const chain = await screen.findByRole('table', { name: 'Option chain' })
    expect(within(chain).getByRole('button', { name: 'Buy 25,000 CE' })).toBeInTheDocument()
    send(['state', simState(60, undefined, { chain_version: 2 })])
    await act(() => new Promise((done) => setTimeout(done, 1_100)))
    expect(screen.getByRole('table', { name: 'Option chain' })).toBe(chain)
    expect(within(chain).getByRole('button', { name: 'Buy 25,000 CE' })).toBeInTheDocument()
    later.answer(chainAt(60))
    expect(await screen.findByText(/The chain at 09:16:00 IST/)).toBeInTheDocument()
  })

  it('leaves a replay a strategy follows to the Replay page, and offers a day of its own', async () => {
    replayStore.hold({ id: 'r9', grid: GRID, chain: CHAIN, date: '2026-10-29', underlying: 'NIFTY', attached: 'straddle v3', plan: null }, null)
    renderAt(SIM_PATH, simRoutes())
    expect(await screen.findByRole('form', { name: 'Open a day' })).toBeVisible()
    expect(screen.getByText(/straddle v3/)).toHaveTextContent('opening a day here closes it')
    expect(screen.queryByRole('status', { name: 'Opening the day' })).not.toBeInTheDocument()
  })
})

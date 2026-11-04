import { act, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Chain } from '../../src/api/types/market'
import { ChainPanel } from '../../src/replay/ChainPanel'
import { type Sent, json, serve } from '../pages/admin/serve'
import { SECOND, T0 } from './fixtures'

const CHAIN: Chain = {
  ts: T0,
  spot_paise: 2_500_000,
  vix_x100: 1400,
  expiry: '2026-11-03',
  forward_paise: 2_501_000,
  risk_free_rate_ppb: 55_000_000,
  strikes: [
    {
      strike_paise: 2_500_000,
      ce: { security_id: 3, ltp_paise: 10_250, bid_paise: 10_200, ask_paise: 10_300, oi: 10, volume: 2, iv: 0.12, delta: 0.5 },
      pe: null,
    },
  ],
}
const path = (ts: number) => `/api/v1/replays/r1/chain?ts=${ts}`

function chainFetches(sent: Sent[]) {
  return sent.filter((each) => each.path.includes('/chain')).map((each) => each.path)
}

function panel(version: number | null, ts: number) {
  return <ChainPanel replay="r1" version={version} ts={ts} />
}

async function settle(ms: number) {
  await act(() => vi.advanceTimersByTimeAsync(ms))
}

async function press(name: string) {
  fireEvent.click(screen.getByRole('button', { name }))
  await settle(0)
}

async function openPanel() {
  await press('Show the option chain')
}

function routes() {
  const answer = json(CHAIN)
  return new Proxy<Record<string, () => Response>>(
    {},
    { get: (_, key) => (typeof key === 'string' && key.includes('/chain') ? answer : undefined) },
  )
}

describe('the chain refetch rule', () => {
  let sent: Sent[]

  beforeEach(() => {
    vi.useFakeTimers()
    sent = serve(routes())
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('fetches nothing while the panel is closed, whatever changes', async () => {
    const { rerender } = render(panel(1, T0))
    rerender(panel(2, T0 + SECOND))
    rerender(panel(3, T0 + 2 * SECOND))
    await settle(5 * SECOND)
    expect(chainFetches(sent)).toEqual([])
  })

  it('fetches on opening, for the second shown, and draws the shared table read-only', async () => {
    render(panel(1, T0))
    await openPanel()
    expect(chainFetches(sent)).toEqual([path(T0)])
    expect(screen.getByRole('table', { name: 'Option chain' })).toBeInTheDocument()
    expect(screen.getByText('The chain at 09:15:00 IST')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /LTP/ })).not.toBeInTheDocument()
  })

  it('does not refetch while chain_version stands still, however the clock moves', async () => {
    const { rerender } = render(panel(1, T0))
    await openPanel()
    rerender(panel(1, T0 + 60 * SECOND))
    await settle(5 * SECOND)
    rerender(panel(1, T0 + 120 * SECOND))
    await settle(5 * SECOND)
    expect(chainFetches(sent)).toHaveLength(1)
  })

  it('refetches at most once a second however often chain_version changes', async () => {
    const { rerender } = render(panel(1, T0))
    await openPanel()
    for (const version of [2, 3, 4, 5, 6]) {
      rerender(panel(version, T0 + version * 20 * SECOND))
      await settle(100)
    }
    expect(chainFetches(sent)).toHaveLength(1)
    await settle(SECOND)
    expect(chainFetches(sent)).toEqual([path(T0), path(T0 + 120 * SECOND)])
    await settle(5 * SECOND)
    expect(chainFetches(sent)).toHaveLength(2)
  })

  it('refetches at once for a change more than a second after the last fetch', async () => {
    const { rerender } = render(panel(1, T0))
    await openPanel()
    await settle(2 * SECOND)
    rerender(panel(2, T0 + 10 * SECOND))
    await settle(0)
    expect(chainFetches(sent)).toEqual([path(T0), path(T0 + 10 * SECOND)])
  })

  it('stops refetching when closed, and catches up on opening only if the version moved', async () => {
    const { rerender } = render(panel(1, T0))
    await openPanel()
    await press('Hide the option chain')
    rerender(panel(2, T0 + SECOND))
    await settle(3 * SECOND)
    expect(chainFetches(sent)).toHaveLength(1)
    await press('Show the option chain')
    expect(chainFetches(sent)).toEqual([path(T0), path(T0 + SECOND)])
    await press('Hide the option chain')
    await press('Show the option chain')
    await settle(3 * SECOND)
    expect(chainFetches(sent)).toHaveLength(2)
  })

  it('waits for the first state before asking for a chain', async () => {
    render(panel(null, T0))
    await openPanel()
    await settle(2 * SECOND)
    expect(chainFetches(sent)).toEqual([])
    expect(screen.getByText('Waiting for the first state of the session')).toBeInTheDocument()
  })

  it('says a chain it could not read', async () => {
    serve({})
    render(panel(1, T0))
    await openPanel()
    await settle(0)
    expect(screen.getByRole('alert')).toHaveTextContent('not found')
  })
})

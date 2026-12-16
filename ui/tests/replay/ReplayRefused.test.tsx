import { act, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { ChainPanel } from '../../src/replay/ChainPanel'
import { changes, json, serve } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { PATH, PICKING, pressWatch, replayRoutes } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const AWAITING = 'NIFTY on 2026-10-29 is not scanned yet: it opens once a market scan has read the day'
const UNREAD = 'no source-day is scanned yet: it answers once a market scan has read the archive'

function refusal(code: string, message: string) {
  return json({ error: { code, message, details: [] } }, 409)
}

describe('a day no market scan has read yet', () => {
  afterEach(() => {
    vi.useRealTimers()
  })

  for (const [code, message] of [
    ['awaiting_scan', AWAITING],
    ['scan_unread', UNREAD],
  ]) {
    it(`says ${code}'s message when the day is asked for, and opens nothing`, async () => {
      const { sent } = renderAt(PATH, replayRoutes({ ...PICKING, 'POST /api/v1/replays': refusal(code, message) }))
      await pressWatch()
      expect(await screen.findByRole('alert')).toHaveTextContent(message)
      expect(changes(sent)).toHaveLength(1)
      expect(screen.queryByRole('timer', { name: 'Replay clock' })).not.toBeInTheDocument()
    })
  }

  it("says the chain's refusal in the chain drawer", async () => {
    vi.useFakeTimers()
    serve({ 'GET /api/v1/replays/r1/chain?ts=1792986600000': refusal('awaiting_scan', AWAITING) })
    render(<ChainPanel replay="r1" version={1} ts={1_792_986_600_000} />)
    fireEvent.click(screen.getByRole('button', { name: 'Show the option chain' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByRole('alert')).toHaveTextContent(AWAITING)
  })
})

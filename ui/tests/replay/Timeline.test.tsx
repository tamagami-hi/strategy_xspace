import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { ReplayEvent, ReplayFill } from '../../src/api/types/replay'
import { Timeline } from '../../src/replay/Timeline'
import { CE, at, event, fill, instrumentsOf, trade } from './fixtures'

const onSeek = vi.fn()
const ORDER = event(3, { kind: 'order', detail: '{"state":"pending"}' })
const GAP = { from_ts: at(7), to_ts: at(9) }
const EXIT = fill(65, { side: 'buy', reason: 'stop_loss', price_paise: 12_000 })

function timeline(fills: ReplayFill[] = [], events: ReplayEvent[] = [], crossed = [] as (typeof GAP)[], pnl: number | null = -118_950) {
  onSeek.mockReset()
  render(
    <Timeline
      fills={fills}
      events={events}
      crossed={crossed}
      closed={[trade({ exit_ts: at(65), pnl_paise: pnl })]}
      instruments={instrumentsOf(CE)}
      onSeek={onSeek}
    />,
  )
}

function shown() {
  const list = screen.queryByRole('list', { name: 'Events' })
  return list === null ? [] : within(list).getAllByRole('button').map((each) => each.getAttribute('aria-label'))
}

function filter(name: RegExp) {
  return within(screen.getByRole('group', { name: 'Events shown' })).getByRole('button', { name })
}

describe('Timeline', () => {
  it('lists trades, the strategy and the data under their minutes, newest first, with orders counted but left out', () => {
    timeline([fill(2), EXIT], [event(5), ORDER], [GAP])
    expect(shown()).toEqual([
      '09:16:05, Bought back 65 NIFTY 25,000 CE at ₹120.00, -₹1,189.50, Leg 1, stop loss: go there',
      '09:15:07, No data captured, until 09:15:09: go there',
      expect.stringMatching(/^09:15:05, Re-entry armed, .*: go there$/),
      '09:15:02, Sold 65 NIFTY 25,000 CE at ₹101.70, Leg 1, entry: go there',
    ])
    expect(screen.getAllByRole('heading', { level: 3 }).map((each) => each.textContent)).toEqual(['09:16', '09:15'])
    expect(screen.getByRole('group', { name: 'Events shown' })).toHaveTextContent('Trades 2Strategy 1Data 1Orders 1')
    expect(filter(/^Orders/)).toHaveAttribute('aria-pressed', 'false')
    expect(filter(/^Trades/)).toHaveAttribute('aria-pressed', 'true')
  })

  it('shows and hides each kind at a press, the counts staying', async () => {
    timeline([fill(2)], [event(5), ORDER], [GAP])
    await userEvent.click(filter(/^Orders/))
    expect(shown()).toContainEqual(expect.stringMatching(/^09:15:03, Order, /))
    await userEvent.click(filter(/^Strategy/))
    await userEvent.click(filter(/^Data/))
    expect(shown()).toEqual([
      expect.stringMatching(/^09:15:03, Order, /),
      '09:15:02, Sold 65 NIFTY 25,000 CE at ₹101.70, Leg 1, entry: go there',
    ])
    expect(filter(/^Strategy/)).toHaveTextContent('Strategy 1')
  })

  it('goes to the second of what is pressed', async () => {
    timeline([fill(2)], [event(5)])
    await userEvent.click(screen.getByRole('button', { name: /Re-entry armed/ }))
    expect(onSeek).toHaveBeenCalledExactlyOnceWith(at(5))
  })

  it("says an exit's P&L with its tone, and an unknown one in words with none", () => {
    timeline([EXIT])
    expect(screen.getByText('-₹1,189.50')).toHaveAttribute('data-tone', 'loss')
    timeline([EXIT], [], [], null)
    expect(screen.getByText('unknown')).not.toHaveAttribute('data-tone')
  })

  it('says that nothing has happened yet', () => {
    timeline()
    expect(screen.getByText('Nothing has happened yet')).toBeInTheDocument()
  })

  it('says that nothing of the kinds shown has happened when only others have', () => {
    timeline([], [ORDER])
    expect(screen.getByText('Nothing of these has happened')).toBeInTheDocument()
    expect(shown()).toEqual([])
  })
})

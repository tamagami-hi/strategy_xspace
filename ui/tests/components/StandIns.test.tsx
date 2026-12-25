import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { StandIns } from '../../src/components/StandIns'
import { isStandIn, joinedStandIns, standInsIn } from '../../src/format/standIns'
import { ViewNotes, costNotes } from '../../src/results/ViewNotes'
import { DETAIL, metrics } from '../results/fixtures'
import { CHARGES, LOT, NO_LOT } from '../support/standIns'

const NAME = 'Lot sizes and charges that stand in'

function shown() {
  const note = screen.getByRole('note', { name: NAME })
  return { note, items: within(note).getAllByRole('listitem').map((item) => item.textContent) }
}

describe('the lot sizes and charges that stand in (SIM-41)', () => {
  it('are each named under words that say they will be used, or were', () => {
    const { rerender } = render(<StandIns notes={[LOT, CHARGES]} />)
    expect(shown().items).toEqual([LOT, CHARGES])
    expect(shown().note).toHaveTextContent('Some of these dates have no lot size or charge of their own, so the nearest ones entered will be used.')
    rerender(<StandIns notes={[LOT]} isRun />)
    expect(shown().note).toHaveTextContent('so the nearest ones entered were used.')
  })

  it('are folded past five lines behind the count of them all', async () => {
    const lots = [1, 2, 3, 4, 5, 6, 7].map((at) => `Stand-in lot size: TECHM futures ${at}`)
    const { rerender } = render(<StandIns notes={lots.slice(0, 5)} />)
    expect(shown().items).toEqual(lots.slice(0, 5))
    expect(screen.queryByRole('button')).toBeNull()
    rerender(<StandIns notes={lots} isRun />)
    expect(shown().items).toEqual(lots.slice(0, 5))
    await userEvent.click(screen.getByRole('button', { name: 'Show all 7' }))
    expect(shown().items).toEqual(lots)
    await userEvent.click(screen.getByRole('button', { name: 'Show the first 5' }))
    expect(shown().items).toEqual(lots.slice(0, 5))
  })

  it('are one line where the windows of a walk-forward differ only in the dates they were used for', () => {
    const lot = (served: string) => `Stand-in lot size: NIFTY options 65, really from the contract expiring 2026-08-05, used for ${served}`
    const charge = (served: string, rates = 'STT 0.15% (sell), GST 18%') => `Stand-in charges: NIFTY, NSE index options, really from 2026-08-03, used for ${served}: ${rates}`
    const none = (served: string) => `No lot size for VEDL futures, ${served}: the first one entered, from the contract expiring 2026-05-26, cannot be carried back over its demerger of 2026-04-30, so every day that trades one of them is left out too`
    const proposed = '; its 1:1 bonus of 2026-11-30 is proposed and not confirmed, so it is not taken off this lot'
    const notes = [
      lot('contracts expiring 2026-03-03 to 2026-03-31'),
      charge('the days 2026-03-02 to 2026-03-30'),
      lot('the contract expiring 2026-02-24'),
      charge('the day 2026-02-20'),
      charge('the day 2026-02-20', 'STT 0.15% (sell)'),
      lot('contracts expiring 2026-04-07 to 2026-04-28'),
      none('the contract expiring 2026-04-28'),
      none('contracts expiring 2026-01-27 to 2026-02-24'),
      lot('the contract expiring 2026-02-24') + proposed,
      lot('the contract expiring 2026-02-24') + proposed,
      'Stand-in lot size: of another form',
    ]
    expect(joinedStandIns(notes)).toEqual([
      lot('contracts expiring 2026-02-24 to 2026-04-28'),
      charge('the days 2026-02-20 to 2026-03-30'),
      charge('the day 2026-02-20', 'STT 0.15% (sell)'),
      none('contracts expiring 2026-01-27 to 2026-04-28'),
      lot('the contract expiring 2026-02-24') + proposed,
      'Stand-in lot size: of another form',
    ])
  })

  it('say so when none could stand in, and nothing shows where every date has its own', () => {
    const { rerender } = render(<StandIns notes={[NO_LOT]} />)
    expect(shown().note).toHaveTextContent('Some of these dates have no lot size of their own, and none could stand in for it.')
    expect(shown().items).toEqual([NO_LOT])
    rerender(<StandIns notes={[]} />)
    expect(screen.queryByRole('note')).toBeNull()
  })

  it('stand above a run’s result, each once', () => {
    const labels = ['excl. brokerage', LOT, CHARGES]
    render(<ViewNotes metrics={metrics(100, 1, labels)} days={[]} daily={undefined} detail={DETAIL} onOpenDays={() => undefined} />)
    expect(shown().items).toEqual([LOT, CHARGES])
    expect(screen.getAllByText(LOT, { exact: false })).toHaveLength(1)
    expect(screen.getByText('Brokerage is not in any figure.')).toBeInTheDocument()
  })

  it('are told from a view’s other labels, and are not said twice among its notes', () => {
    const labels = ['excl. brokerage', LOT, CHARGES, NO_LOT]
    expect(standInsIn(labels)).toEqual([LOT, CHARGES, NO_LOT])
    expect(isStandIn('excl. brokerage')).toBe(false)
    expect(standInsIn(undefined)).toEqual([])
    expect(costNotes(labels)).toBe('Brokerage is not in any figure.')
  })
})

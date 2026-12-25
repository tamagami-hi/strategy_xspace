import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { StandIns } from '../../src/components/StandIns'
import { isStandIn, standInsIn } from '../../src/format/standIns'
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

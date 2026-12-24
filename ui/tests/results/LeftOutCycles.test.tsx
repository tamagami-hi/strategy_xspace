import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { LeftOutCycle } from '../../src/api/types'
import { LeftOutCycles } from '../../src/results/LeftOutCycles'

const LOSING: LeftOutCycle = {
  entered: '2026-10-28',
  legs: ['ce_short', 'pe_short'],
  trades: [1, 2],
  last_mark_paise: -130_650,
  last_mark_ts: Date.parse('2026-10-28T15:15:01+05:30'),
}

describe('a position left out because an exit had no price', () => {
  it('is named with its entry, its legs and its last known mark, a loss included', () => {
    render(<LeftOutCycles cycles={[LOSING, { ...LOSING, trades: [5], last_mark_paise: null, last_mark_ts: null }]} />)
    const note = screen.getByRole('note', { name: 'Positions left out' })
    expect(note).toHaveTextContent('all that was held with it is left out of every figure')
    const [first, second] = within(note).getAllByRole('listitem')
    expect(first).toHaveTextContent('entered 2026-10-28, ce_short, pe_short: last known mark')
    expect(first).toHaveTextContent('1,306.50')
    expect(first).toHaveTextContent('15:15')
    expect(second).toHaveTextContent('it was never marked')
  })

  it('is named by its split, apart from those with no price', () => {
    const held = { ...LOSING, trades: [7], reason: 'held across its 1:1 bonus of 2026-11-30' }
    render(<LeftOutCycles cycles={[LOSING, held]} />)
    const lists = within(screen.getByRole('note', { name: 'Positions left out' })).getAllByRole('list')
    expect(lists).toHaveLength(2)
    expect(lists[0]).not.toHaveTextContent('held across')
    expect(lists[1]).toHaveTextContent('ce_short, pe_short: held across its 1:1 bonus of 2026-11-30, last known mark')
  })

  it('says nothing where none is left out', () => {
    const { container } = render(<LeftOutCycles cycles={null} />)
    expect(container).toBeEmptyDOMElement()
  })
})

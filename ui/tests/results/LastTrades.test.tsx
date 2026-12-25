import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { DayRow } from '../../src/api/types'
import { dayStatusText } from '../../src/format/dayStatus'
import { LastTrades } from '../../src/results/LastTrades'
import { costNotes } from '../../src/results/ViewNotes'
import { DAY } from './fixtures'

const PLAIN = DAY as DayRow
const PRICED: DayRow = { ...PLAIN, date: '2018-10-17', net_pnl_paise: -123_456, last_trades: 1 }

describe('a day with an exit priced at its contract’s last price in the data (ENG-29)', () => {
  it('reads so in the list of days, and no other day does', () => {
    expect([PRICED, PLAIN].map(dayStatusText)).toEqual(['traded, an exit at the last price in the data', 'traded'])
  })

  it('is named above the result with what it adds', () => {
    render(<LastTrades days={[PLAIN, PRICED]} />)
    expect(screen.getByRole('note', { name: 'Days priced at a last price' })).toHaveTextContent(
      'On 1 day the data holds no later price for a contract whose exit was due, so that exit is priced at its last price of the day: 2018-10-17. That day makes -₹1,234.56 of the net profit.',
    )
  })

  it('adds up several, and says when what they add is unknown', () => {
    const next: DayRow = { ...PRICED, date: '2018-10-18', net_pnl_paise: 223_456 }
    const { rerender } = render(<LastTrades days={[PRICED, next]} />)
    expect(screen.getByRole('note')).toHaveTextContent('On 2 days the data holds no later price for a contract')
    expect(screen.getByRole('note')).toHaveTextContent('2018-10-17, 2018-10-18. Those days make ₹1,000.00 of the net profit.')
    rerender(<LastTrades days={[PRICED, { ...next, net_pnl_paise: null }]} />)
    expect(screen.getByRole('note')).toHaveTextContent('What those days make is unknown.')
  })

  it('says nothing for a day a filter left out, nor when there is none', () => {
    const { container } = render(<LastTrades days={[PLAIN, { ...PRICED, kept: false }]} />)
    expect(container).toBeEmptyDOMElement()
  })

  it('is said once: its label is not among the notes on costs', () => {
    const label = "-₹1,234.56 of the net P&L is from 1 day with an exit priced at its contract's last price in the data"
    expect(costNotes([label])).toBeNull()
  })
})

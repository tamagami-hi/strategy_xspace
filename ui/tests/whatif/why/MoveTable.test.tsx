import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Missing, ReadingAnswer } from '../../../src/api/types/whatif'
import { MoveTable } from '../../../src/whatif/why/MoveTable'
import { READING } from '../answers'
import { THREE } from '../timeAnswers'

type Table = NonNullable<ReadingAnswer['table']>
const TABLE = READING.table as Table
const BEYOND = '† Beyond the last strike that traded at the start.'

function show(changed: Partial<Table> = {}, missing: Missing = {}) {
  render(<MoveTable table={{ ...TABLE, ...changed }} ts={THREE + 1_200_000} missing={missing} />)
}

function cells(move: string) {
  const row = screen.getAllByRole('row').find((each) => within(each).queryByRole('rowheader')?.textContent === move)
  return within(row as HTMLElement).getAllByRole('cell').map((each) => each.textContent)
}

describe('the table of moves', () => {
  it('has a row for each move of the index and a column for each volatility, every cell priced', () => {
    show()
    expect(screen.getAllByRole('columnheader').map((each) => each.textContent)).toEqual(['Index', '0.8×', '1×', '1.25×', '1.5×', '2×'])
    expect(screen.getAllByRole('rowheader').map((each) => each.textContent)).toEqual(['−8%', '−5%', '−3%', '−2%', '−1%', '0%', '+1%', '+2%', '+3%', '+5%', '+8%'])
    expect(cells('−1%')).toEqual(['193.10', '198.75', '208.20', '219.55', '245.45'])
    expect(cells('−8%')).toEqual(['1,590', '1,590', '1,590', '1,590', '1,590'])
    expect(screen.getAllByRole('cell')).toHaveLength(55)
    expect(screen.getByText('Its price at 15:20 if the index stood so much lower or higher (down the side) and volatility were so many times what it is there (across). From ₹1,000 on to the whole rupee.')).toBeVisible()
  })

  it('marks the cell where nothing moves, and no other', () => {
    show()
    expect([...document.querySelectorAll('td[data-now="true"]')].map((each) => each.textContent)).toEqual(['59.75'])
  })

  it('marks the cells beyond the last traded strike, each where the answer has it', () => {
    show({ beyond_traded_strikes: TABLE.paise.map((row, volatility) => row.map((_, move) => volatility === 2 && move === 0)) })
    expect(cells('−8%')).toEqual(['1,590', '1,590', '1,590†', '1,590', '1,590'])
    expect(screen.getAllByText('†')).toHaveLength(1)
    expect(screen.getByText(BEYOND)).toBeVisible()
  })

  it('says nothing of a mark where no cell has one', () => {
    show()
    expect(screen.queryByText(BEYOND)).not.toBeInTheDocument()
  })

  it('says of an unknown cell that it is unknown and why, never 0', () => {
    show({ paise: TABLE.paise.map((row, volatility) => row.map((paise, move) => (volatility === 0 && move === 5 ? null : paise))) }, { 'table.paise': 'no_smile' })
    expect(cells('0%')).toEqual(['unknown', '59.75', '76.00', '92.30', '124.85'])
    expect(screen.getByText('Not known where it says so: no option around the index traded at this minute.')).toBeVisible()
  })
})

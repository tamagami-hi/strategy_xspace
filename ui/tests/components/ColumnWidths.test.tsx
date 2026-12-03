import { fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { type Column, VirtualTable } from '../../src/components/VirtualTable'

interface Row {
  id: string
  name: string
}

const ROWS: Row[] = [
  { id: 'a', name: 'a name far too long for its column' },
  { id: 'b', name: 'short' },
]

const COLUMNS: Column<Row>[] = [
  { key: 'id', header: 'Id', rem: 4, cell: (row) => row.id },
  { key: 'name', header: 'Name', rem: 12.5, text: 'line', cell: (row) => row.name },
  { key: 'note', header: 'Note', rem: 17, text: 'wrap', cell: () => 'a note that wraps' },
]

const PINNED: Column<Row>[] = [
  { key: 'when', header: 'When', rem: 10.5, pinned: true, cell: (row) => row.id },
  { key: 'leg', header: 'Leg', rem: 3, pinned: true, cell: () => 1 },
  { key: 'side', header: 'Side', rem: 3.5, pinned: true, cell: () => 'buy' },
  { key: 'name', header: 'Name', rem: 12, cell: (row) => row.name },
]

function widthsOf(table: HTMLElement) {
  return [...table.querySelectorAll('colgroup > col')].map((col) => (col as HTMLElement).style.width)
}

describe("a table's columns", () => {
  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('take the widths they declare, in rem, one col each, whatever rows are drawn', () => {
    const { rerender } = render(<VirtualTable label="Things" columns={COLUMNS} rows={ROWS} rowKey={(row) => row.id} />)
    const table = screen.getByRole('table', { name: 'Things' })
    expect(widthsOf(table)).toEqual(['4rem', '12.5rem', '17rem'])
    rerender(<VirtualTable label="Things" columns={COLUMNS} rows={ROWS.slice(1)} rowKey={(row) => row.id} />)
    expect(widthsOf(screen.getByRole('table', { name: 'Things' }))).toEqual(['4rem', '12.5rem', '17rem'])
  })

  it('pinned at the left, sit each after the widths of the pinned columns before it', () => {
    render(<VirtualTable label="Trades" columns={PINNED} rows={ROWS} rowKey={(row) => row.id} />)
    const heads = screen.getAllByRole('columnheader')
    expect(heads.map((head) => head.style.left)).toEqual(['0rem', '10.5rem', '13.5rem', ''])
    expect(heads.map((head) => head.hasAttribute('data-pinned'))).toEqual([true, true, true, false])
    expect(screen.getAllByRole('cell', { name: 'buy' })[0].style.left).toBe('13.5rem')
  })

  it('give a cell cut short its whole text when pointed at, and a cell that fits no title', () => {
    vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(100)
    vi.spyOn(HTMLElement.prototype, 'scrollWidth', 'get').mockImplementation(function (this: HTMLElement) {
      return (this.textContent ?? '').length > 10 ? 300 : 50
    })
    render(<VirtualTable label="Things" columns={COLUMNS} rows={ROWS} rowKey={(row) => row.id} />)
    const cut = screen.getByRole('cell', { name: ROWS[0].name })
    const fits = screen.getByRole('cell', { name: 'short' })
    fireEvent.pointerOver(cut)
    fireEvent.pointerOver(fits)
    expect(cut).toHaveAttribute('title', ROWS[0].name)
    expect(fits).not.toHaveAttribute('title')
  })
})

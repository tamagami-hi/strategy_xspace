import { act, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { type Column, VirtualTable } from '../../src/components/VirtualTable'
import { MetricCell } from '../../src/pages/runs/runColumns'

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
    expect(cut).toHaveAttribute('title', ROWS[0].name)
    fireEvent.pointerOver(fits)
    expect(fits).not.toHaveAttribute('title')
    expect(cut).not.toHaveAttribute('title')
  })
})

const LINKED: Column<Row>[] = [
  { key: 'name', header: 'Name', rem: 6, text: 'line', cell: (row) => <a href={`#${row.id}`}>{row.name}</a> },
  {
    key: 'net',
    header: 'Net',
    rem: 6,
    cell: () => <MetricCell metric={{ value: 90000, n: 7, unit: 'paise' }} basis="days" label="excl. brokerage" />,
  },
]

function cutWhenLong() {
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(100)
  vi.spyOn(HTMLElement.prototype, 'scrollWidth', 'get').mockImplementation(function (this: HTMLElement) {
    return (this.textContent ?? '').length > 10 ? 300 : 50
  })
}

describe("a cut cell's whole text", () => {
  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('is its title when what it holds takes the focus, as from the keyboard', () => {
    cutWhenLong()
    render(<VirtualTable label="Things" columns={LINKED} rows={ROWS} rowKey={(row) => row.id} />)
    act(() => screen.getByRole('link', { name: ROWS[0].name }).focus())
    expect(screen.getByRole('cell', { name: ROWS[0].name })).toHaveAttribute('title', ROWS[0].name)
  })

  it('is dropped when the rows are read again, so no row keeps a title from before', () => {
    cutWhenLong()
    const { rerender } = render(<VirtualTable label="Things" columns={COLUMNS} rows={ROWS} rowKey={(row) => row.id} />)
    fireEvent.pointerOver(screen.getByRole('cell', { name: ROWS[0].name }))
    const again = [{ ...ROWS[0], name: 'another name, also too long' }, ROWS[1]]
    rerender(<VirtualTable label="Things" columns={COLUMNS} rows={again} rowKey={(row) => row.id} />)
    expect(screen.getByRole('cell', { name: again[0].name })).not.toHaveAttribute('title')
  })

  it('reads a figure and its basis as one line, the basis in brackets', () => {
    cutWhenLong()
    render(<VirtualTable label="Things" columns={LINKED} rows={ROWS} rowKey={(row) => row.id} />)
    const [net] = screen.getAllByRole('cell').filter((cell) => cell.textContent === '₹900.00 excl. brokerage, 7 days')
    fireEvent.pointerOver(net)
    expect(net).toHaveAttribute('title', '₹900.00 (excl. brokerage, 7 days)')
  })
})

import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { type Column, VirtualTable } from '../../src/components/VirtualTable'

interface Row {
  id: number
  name: string
}

const COLUMNS: Column<Row>[] = [
  { key: 'id', header: 'Id', rem: 6, cell: (row) => row.id },
  { key: 'name', header: 'Name', rem: 6, cell: (row) => row.name },
]

const MANY = Array.from({ length: 5000 }, (_, id) => ({ id, name: `row ${id}` }))

const TALL_ROW = 90

function heightOf(row: HTMLElement) {
  return row.hasAttribute('aria-hidden') ? Number.parseFloat(row.style.height) : TALL_ROW
}

function rowAt(table: HTMLElement, offset: number) {
  let top = 0
  for (const row of table.querySelectorAll('tbody tr')) {
    const height = heightOf(row as HTMLElement)
    if (top + height > offset) {
      return row.hasAttribute('aria-hidden') ? 'a blank' : row.querySelectorAll('td')[1].textContent
    }
    top += height
  }
  return 'nothing'
}

describe('VirtualTable', () => {
  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('draws only the rows in view of a long list, under its column headers', () => {
    render(<VirtualTable label="Rows" columns={COLUMNS} rows={MANY} rowKey={(row) => row.id} />)
    const table = screen.getByRole('table', { name: 'Rows' })
    expect(within(table).getByRole('columnheader', { name: 'Name' })).toBeInTheDocument()
    expect(within(table).getByRole('cell', { name: 'row 0' })).toBeInTheDocument()
    const drawn = within(table).getAllByRole('row').length
    expect(drawn).toBeGreaterThan(5)
    expect(drawn).toBeLessThan(100)
  })

  it('says what an empty list is', () => {
    render(<VirtualTable label="Rows" columns={COLUMNS} rows={[]} rowKey={(row) => row.id} empty="No rows yet" />)
    expect(screen.getByText('No rows yet')).toBeInTheDocument()
  })

  it('opens a row on a click when it has somewhere to go', async () => {
    const opened = vi.fn()
    render(<VirtualTable label="Rows" columns={COLUMNS} rows={MANY} rowKey={(row) => row.id} onRow={opened} />)
    await userEvent.click(screen.getByRole('cell', { name: 'row 2' }))
    expect(opened).toHaveBeenCalledWith(MANY[2])
  })

  it('draws the row a reader scrolls to at the place scrolled to, however tall the rows are', async () => {
    vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (this: HTMLElement) {
      return this instanceof HTMLTableRowElement ? heightOf(this) : 0
    })
    render(<VirtualTable label="Rows" columns={COLUMNS} rows={MANY} rowKey={(row) => row.id} />)
    const table = screen.getByRole('table', { name: 'Rows' })
    const scroller = table.parentElement as HTMLElement
    const tenth = 10 * TALL_ROW
    Object.defineProperty(scroller, 'scrollTop', { configurable: true, value: tenth })
    fireEvent.scroll(scroller)
    await waitFor(() => expect(rowAt(table, tenth)).toBe('row 10'))
  })
})

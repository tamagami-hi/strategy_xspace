import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { type Column, VirtualTable } from '../../src/components/VirtualTable'

interface Row {
  id: number
  name: string
}

const COLUMNS: Column<Row>[] = [
  { key: 'id', header: 'Id', cell: (row) => row.id },
  { key: 'name', header: 'Name', cell: (row) => row.name },
]

const MANY = Array.from({ length: 5000 }, (_, id) => ({ id, name: `row ${id}` }))

describe('VirtualTable', () => {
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
})

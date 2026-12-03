import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { type Column, VirtualTable } from '../../src/components/VirtualTable'

const COLUMNS: Column<{ id: string }>[] = [
  { key: 'id', header: 'Id', rem: 6, text: 'line', cell: (row) => row.id },
  { key: 'note', header: 'Note', rem: 6, text: 'wrap', cell: () => 'a long note' },
  { key: 'net', header: 'Net', rem: 6, cell: () => '12' },
  { key: 'actions', header: 'Do', rem: 6, text: 'line', end: true, cell: () => 'act' },
]

describe('a column of words', () => {
  it('is marked in the head and in every row with whether it wraps; a column of figures is not', () => {
    render(<VirtualTable label="Things" columns={COLUMNS} rows={[{ id: 'a' }]} rowKey={(row) => row.id} />)
    expect(screen.getByRole('columnheader', { name: 'Id' })).toHaveAttribute('data-text', 'line')
    expect(screen.getByRole('cell', { name: 'a long note' })).toHaveAttribute('data-text', 'wrap')
    expect(screen.getByRole('cell', { name: '12' })).not.toHaveAttribute('data-text')
    const end = screen.getByRole('cell', { name: 'act' })
    expect(end).toHaveAttribute('data-text', 'line')
    expect(end).toHaveAttribute('data-pinned-end')
  })
})

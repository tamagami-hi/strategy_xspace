import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { type Column, VirtualTable } from '../../src/components/VirtualTable'

const COLUMNS: Column<{ id: string }>[] = [
  { key: 'id', header: 'Id', rem: 6, cell: (row) => row.id },
  { key: 'actions', header: 'Do', rem: 6, end: true, cell: () => 'act' },
]

describe('a column kept at the end', () => {
  it('is marked in the head and in every row, and no other column is', () => {
    render(<VirtualTable label="Things" columns={COLUMNS} rows={[{ id: 'a' }]} rowKey={(row) => row.id} />)
    expect(screen.getByRole('columnheader', { name: 'Do' })).toHaveAttribute('data-pinned-end')
    expect(screen.getByRole('cell', { name: 'act' })).toHaveAttribute('data-pinned-end')
    expect(screen.getByRole('cell', { name: 'a' })).not.toHaveAttribute('data-pinned-end')
  })
})

import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { Card, Chip } from '../../src/components/Card'
import { ListView } from '../../src/components/ListView'

interface Row {
  id: string
  name: string
  done: boolean
}

const ROWS: Row[] = [
  { id: 'a', name: 'the straddle', done: true },
  { id: 'b', name: 'the strangle', done: false },
  { id: 'c', name: 'an iron fly', done: true },
]

function names() {
  return within(screen.getByRole('table', { name: 'Runs' }))
    .getAllByRole('row')
    .slice(1)
    .map((row) => row.textContent)
}

describe('ListView', () => {
  it('narrows the rows by the search and by each chip that is on', async () => {
    render(
      <ListView
        keep="list:test"
        label="Runs"
        rows={ROWS}
        columns={[{ key: 'name', header: 'Run', rem: 6, cell: (row) => row.name }]}
        rowKey={(row) => row.id}
        searchText={(row) => row.name}
        filters={[{ name: 'Done', keeps: (row) => row.done }]}
        empty="No run yet"
      />,
    )
    expect(names()).toEqual(['the straddle', 'the strangle', 'an iron fly'])
    await userEvent.type(screen.getByRole('searchbox', { name: 'Search runs' }), 'STR')
    expect(names()).toEqual(['the straddle', 'the strangle'])
    const done = within(screen.getByRole('group', { name: 'Filters' })).getByRole('button', { name: 'Done' })
    await userEvent.click(done)
    expect(done).toHaveAttribute('aria-pressed', 'true')
    expect(names()).toEqual(['the straddle'])
    await userEvent.type(screen.getByRole('searchbox'), 'x')
    expect(screen.getByText('Nothing matches the search and filters')).toBeInTheDocument()
    await userEvent.clear(screen.getByRole('searchbox'))
    await userEvent.click(done)
    expect(names()).toHaveLength(3)
  })

  it('says it is empty in its own words when there are no rows at all', () => {
    render(
      <ListView
        keep="list:empty"
        label="Runs"
        rows={[]}
        columns={[]}
        rowKey={(row: Row) => row.id}
        empty="No run yet"
        tools={<span>tool</span>}
      />,
    )
    expect(screen.getByText('No run yet')).toBeInTheDocument()
    expect(screen.getByText('tool')).toBeInTheDocument()
  })
})

describe('Card and Chip', () => {
  it('names a card by its title, and a removable chip by what it removes', async () => {
    const remove = vi.fn()
    render(
      <Card title="Returns" description="Over the days kept" actions={<button type="button">Open</button>}>
        <Chip label="DTE 0" onRemove={remove} />
      </Card>,
    )
    const card = screen.getByRole('region', { name: 'Returns' })
    expect(within(card).getByRole('heading', { name: 'Returns' })).toBeInTheDocument()
    expect(card).toHaveTextContent('Over the days kept')
    await userEvent.click(within(card).getByRole('button', { name: 'Remove DTE 0' }))
    expect(remove).toHaveBeenCalledOnce()
  })
})

import { type Key, type ReactNode } from 'react'
import { useKept } from '../pages/shell/kept'
import styles from '../styles/components.module.css'
import { Chip } from './Card'
import { type Column, VirtualTable } from './VirtualTable'
import { SearchIcon } from './icons'

export interface ListFilter<Row> {
  name: string
  keeps: (row: Row) => boolean
}

export function ListView<Row>({
  keep,
  label,
  rows,
  columns,
  rowKey,
  searchText,
  filters = [],
  empty,
  tools,
  fills = true,
}: {
  keep: string
  label: string
  rows: Row[]
  columns: Column<Row>[]
  rowKey: (row: Row) => Key
  searchText?: (row: Row) => string
  filters?: readonly ListFilter<Row>[]
  empty: string
  tools?: ReactNode
  fills?: boolean
}) {
  const [query, setQuery] = useKept(`${keep}:query`, '')
  const [on, setOn] = useKept<readonly string[]>(`${keep}:chips`, [])
  const words = query.trim().toLowerCase()
  const kept = rows.filter(
    (row) =>
      (!searchText || words === '' || searchText(row).toLowerCase().includes(words)) &&
      filters.every((filter) => !on.includes(filter.name) || filter.keeps(row)),
  )
  const narrowed = words !== '' || on.length > 0
  return (
    <div className={styles.list}>
      {(searchText || filters.length > 0 || tools) && (
        <div className={styles.listBar}>
          {searchText && (
            <label className={styles.search}>
              <SearchIcon />
              <input
                type="search"
                aria-label={`Search ${label.toLowerCase()}`}
                placeholder="Search"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
              />
            </label>
          )}
          {filters.length > 0 && (
            <div role="group" aria-label="Filters" className={styles.chips}>
              {filters.map((filter) => (
                <Chip
                  key={filter.name}
                  label={filter.name}
                  pressed={on.includes(filter.name)}
                  onToggle={() =>
                    setOn((was) =>
                      was.includes(filter.name) ? was.filter((name) => name !== filter.name) : [...was, filter.name],
                    )
                  }
                />
              ))}
            </div>
          )}
          {tools && <div className={styles.listTools}>{tools}</div>}
        </div>
      )}
      <VirtualTable
        label={label}
        columns={columns}
        rows={kept}
        rowKey={rowKey}
        empty={narrowed && rows.length > 0 ? 'Nothing matches the search and filters' : empty}
        fills={fills}
      />
    </div>
  )
}

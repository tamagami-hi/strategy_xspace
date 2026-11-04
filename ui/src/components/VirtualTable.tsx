import { useVirtualizer } from '@tanstack/react-virtual'
import { type Key, type ReactNode, useRef } from 'react'
import styles from '../styles/components.module.css'

const ROW_PX = 30
const OVERSCAN_ROWS = 8

export interface Column<Row> {
  key: string
  header: string
  cell: (row: Row) => ReactNode
}

export function VirtualTable<Row>({
  label,
  columns,
  rows,
  rowKey,
  onRow,
  empty = 'Nothing to show',
}: {
  label: string
  columns: Column<Row>[]
  rows: Row[]
  rowKey: (row: Row) => Key
  onRow?: (row: Row) => void
  empty?: string
}) {
  const scroller = useRef<HTMLDivElement>(null)
  const virtual = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_PX,
    overscan: OVERSCAN_ROWS,
  })
  const items = virtual.getVirtualItems()
  const above = items[0]?.start ?? 0
  const below = virtual.getTotalSize() - (items.at(-1)?.end ?? 0)
  if (rows.length === 0) {
    return <p className={styles.empty}>{empty}</p>
  }
  return (
    <div ref={scroller} className={styles.scroller}>
      <table aria-label={label} aria-rowcount={rows.length + 1} className={styles.table}>
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column.key}>{column.header}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {above > 0 && <tr aria-hidden style={{ height: above }} />}
          {items.map((item) => {
            const row = rows[item.index]
            return (
              <tr
                key={rowKey(row)}
                aria-rowindex={item.index + 2}
                className={onRow ? styles.opens : undefined}
                onClick={onRow ? () => onRow(row) : undefined}
              >
                {columns.map((column) => (
                  <td key={column.key}>{column.cell(row)}</td>
                ))}
              </tr>
            )
          })}
          {below > 0 && <tr aria-hidden style={{ height: below }} />}
        </tbody>
      </table>
    </div>
  )
}

import { measureElement, useVirtualizer } from '@tanstack/react-virtual'
import { type Key, type ReactNode, useRef } from 'react'
import styles from '../styles/components.module.css'
import { useRoomBelow } from './useRoomBelow'

const ROW_REM = 1.875
const OVERSCAN_ROWS = 8

export interface Column<Row> {
  key: string
  header: string
  cell: (row: Row) => ReactNode
  pin?: { left: string; width: string }
  end?: boolean
  text?: 'line' | 'wrap'
}

function shape<Row>(column: Column<Row>) {
  const text = column.text ? { 'data-text': column.text } : {}
  if (column.end) {
    return { ...text, 'data-pinned-end': true }
  }
  return column.pin
    ? {
        ...text,
        'data-pinned': true,
        style: { left: column.pin.left, minWidth: column.pin.width, maxWidth: column.pin.width },
      }
    : text
}

function rowEstimate() {
  return ROW_REM * Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
}

export function VirtualTable<Row>({
  label,
  columns,
  rows,
  rowKey,
  onRow,
  empty = 'Nothing to show',
  fills = false,
}: {
  label: string
  columns: Column<Row>[]
  rows: Row[]
  rowKey: (row: Row) => Key
  onRow?: (row: Row) => void
  empty?: string
  fills?: boolean
}) {
  const scroller = useRef<HTMLDivElement>(null)
  useRoomBelow(scroller, fills && rows.length > 0)
  const estimate = rowEstimate()
  const virtual = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => estimate,
    getItemKey: (index) => rowKey(rows[index]),
    measureElement: (element, entry, instance) => measureElement(element, entry, instance) || estimate,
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
              <th key={column.key} {...shape(column)}>
                {column.header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {above > 0 && <tr aria-hidden style={{ height: above }} />}
          {items.map((item) => {
            const row = rows[item.index]
            return (
              <tr
                key={item.key}
                ref={virtual.measureElement}
                data-index={item.index}
                aria-rowindex={item.index + 2}
                className={onRow ? styles.opens : undefined}
                onClick={onRow ? () => onRow(row) : undefined}
              >
                {columns.map((column) => (
                  <td key={column.key} {...shape(column)}>
                    {column.cell(row)}
                  </td>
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

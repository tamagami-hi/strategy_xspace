import { measureElement, useVirtualizer } from '@tanstack/react-virtual'
import { type Key, type ReactNode, useRef } from 'react'
import styles from '../styles/components.module.css'
import { useCutTitles } from './useCutTitles'
import { useRoomBelow } from './useRoomBelow'

const ROW_REM = 1.875
const OVERSCAN_ROWS = 8

export interface Column<Row> {
  key: string
  header: string
  rem: number
  cell: (row: Row) => ReactNode
  pinned?: boolean
  end?: boolean
  text?: 'line' | 'wrap'
}

function pinnedLefts<Row>(columns: Column<Row>[]) {
  return columns.map((_, at) =>
    columns
      .slice(0, at)
      .filter((before) => before.pinned)
      .reduce((sum, before) => sum + before.rem, 0),
  )
}

function shape<Row>(column: Column<Row>, left: number) {
  const text = column.text ? { 'data-column': column.key, 'data-text': column.text } : { 'data-column': column.key }
  if (column.end) {
    return { ...text, 'data-pinned-end': true }
  }
  return column.pinned ? { ...text, 'data-pinned': true, style: { left: `${left}rem` } } : text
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
  whole,
  empty = 'Nothing to show',
}: {
  label: string
  columns: Column<Row>[]
  rows: Row[]
  rowKey: (row: Row) => Key
  onRow?: (row: Row) => void
  whole?: (row: Row) => ReactNode | null
  empty?: string
}) {
  const scroller = useRef<HTMLDivElement>(null)
  useRoomBelow(scroller)
  const titles = useCutTitles(rows, rowKey)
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
    return (
      <div ref={scroller} className={styles.scroller}>
        <p className={styles.empty}>{empty}</p>
      </div>
    )
  }
  const lefts = pinnedLefts(columns)
  return (
    <div ref={scroller} className={styles.scroller}>
      <table
        aria-label={label}
        aria-rowcount={rows.length + 1}
        className={styles.table}
        onPointerOver={titles.reach}
        onFocus={titles.reach}
      >
        <colgroup>
          {columns.map((column) => (
            <col key={column.key} style={{ width: `${column.rem}rem` }} />
          ))}
        </colgroup>
        <thead>
          <tr>
            {columns.map((column, at) => (
              <th key={column.key} title={titles.titleOf(null, column.key)} {...shape(column, lefts[at])}>
                {column.header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {above > 0 && <tr aria-hidden style={{ height: above }} />}
          {items.map((item) => {
            const row = rows[item.index]
            const across = whole?.(row) ?? null
            if (across !== null) {
              return (
                <tr key={item.key} ref={virtual.measureElement} data-index={item.index} aria-rowindex={item.index + 2} data-across>
                  <td colSpan={columns.length}>{across}</td>
                </tr>
              )
            }
            return (
              <tr
                key={item.key}
                ref={virtual.measureElement}
                data-index={item.index}
                aria-rowindex={item.index + 2}
                className={onRow ? styles.opens : undefined}
                onClick={onRow ? () => onRow(row) : undefined}
              >
                {columns.map((column, at) => (
                  <td key={column.key} title={titles.titleOf(item.key, column.key)} {...shape(column, lefts[at])}>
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

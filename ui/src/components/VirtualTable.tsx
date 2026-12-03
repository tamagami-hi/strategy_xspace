import { measureElement, useVirtualizer } from '@tanstack/react-virtual'
import { type Key, type PointerEvent, type ReactNode, useRef } from 'react'
import styles from '../styles/components.module.css'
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
  const text = column.text ? { 'data-text': column.text } : {}
  if (column.end) {
    return { ...text, 'data-pinned-end': true }
  }
  return column.pinned ? { ...text, 'data-pinned': true, style: { left: `${left}rem` } } : text
}

function titledWhenCut(event: PointerEvent<HTMLTableElement>) {
  const cell = event.target instanceof Element ? event.target.closest('td, th') : null
  if (!(cell instanceof HTMLElement)) {
    return
  }
  if (cell.scrollWidth > cell.clientWidth) {
    cell.title = cell.textContent ?? ''
  } else {
    cell.removeAttribute('title')
  }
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
}: {
  label: string
  columns: Column<Row>[]
  rows: Row[]
  rowKey: (row: Row) => Key
  onRow?: (row: Row) => void
  empty?: string
}) {
  const scroller = useRef<HTMLDivElement>(null)
  useRoomBelow(scroller)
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
        onPointerOver={titledWhenCut}
      >
        <colgroup>
          {columns.map((column) => (
            <col key={column.key} style={{ width: `${column.rem}rem` }} />
          ))}
        </colgroup>
        <thead>
          <tr>
            {columns.map((column, at) => (
              <th key={column.key} {...shape(column, lefts[at])}>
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
                {columns.map((column, at) => (
                  <td key={column.key} {...shape(column, lefts[at])}>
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

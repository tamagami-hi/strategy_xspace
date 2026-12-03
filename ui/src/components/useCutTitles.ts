import { type Key, type SyntheticEvent, useState } from 'react'
import { cellWords } from './cellWords'

interface Cut {
  rows: unknown
  row: Key | null
  column: string
  words: string
}

function sameCut(left: Cut | null, right: Cut | null) {
  return left === right || (left !== null && right !== null && left.rows === right.rows && left.row === right.row && left.column === right.column && left.words === right.words)
}

export function useCutTitles<Row>(rows: Row[], rowKey: (row: Row) => Key) {
  const [cut, setCut] = useState<Cut | null>(null)
  function reach(event: SyntheticEvent<HTMLTableElement>) {
    const cell = event.target instanceof Element ? event.target.closest<HTMLElement>('[data-column]') : null
    const index = cell?.parentElement?.dataset.index
    const row = index === undefined ? null : rows.at(Number(index))
    if (cell === null || row === undefined) {
      return
    }
    const words = cell.scrollWidth > cell.clientWidth ? cellWords(cell) : ''
    const next = words === '' ? null : { rows, row: row === null ? null : rowKey(row), column: cell.dataset.column ?? '', words }
    setCut((was) => (sameCut(was, next) ? was : next))
  }
  function titleOf(row: Key | null, column: string) {
    return cut !== null && cut.rows === rows && cut.row === row && cut.column === column ? cut.words : undefined
  }
  return { reach, titleOf }
}

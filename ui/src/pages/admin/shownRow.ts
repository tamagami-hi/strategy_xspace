import { useEffect, useRef } from 'react'

declare module '@tanstack/react-router' {
  interface HistoryState {
    asked?: number
  }
}

export interface Shown {
  row: string
  asked?: number
}

export const NO_ROW: Shown = { row: '' }

export function splitRow(id: number) {
  return `split-${id}`
}

export function risesRow(day: string) {
  return `rises-${day}`
}

export function useShownRow({ row, asked }: Shown, rows: unknown) {
  const found = useRef('')
  useEffect(() => {
    const wanted = `${row} ${asked ?? ''}`
    const button = row === '' || found.current === wanted ? null : document.getElementById(row)?.querySelector('button')
    if (button) {
      found.current = wanted
      button.focus()
    }
  }, [row, asked, rows])
}

export function rowMark(id: string, shown: Shown) {
  return { id, 'aria-current': id === shown.row || undefined }
}

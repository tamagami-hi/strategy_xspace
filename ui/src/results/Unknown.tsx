import type { ReactNode } from 'react'
import type { DayRow } from '../api/types'
import type { Unknowns } from '../api/types/unknowns'
import { causesOf, cellParts, partsText } from '../format/causes'
import { counted } from '../format/counts'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/results.module.css'
import { isGap } from './drawdown'

export function unknownCell(parts: string[] | undefined, cell: string): ReactNode {
  const named = cellParts(parts ?? [], cell)
  if (named.length === 0) {
    return UNKNOWN
  }
  return (
    <>
      {UNKNOWN}
      <span className={styles.cause}>{partsText(named)}</span>
    </>
  )
}

export function shownOr<T>(
  value: T | null,
  text: (value: T) => string,
  parts: string[] | undefined,
  cell: string,
): ReactNode {
  return value === null ? unknownCell(parts, cell) : text(value)
}

export function UnknownDays({ days, unknown }: { days: DayRow[] | undefined; unknown: Unknowns | undefined }) {
  const missing = (days ?? []).filter((day) => day.kept && !isGap(day) && day.net_pnl_paise === null).length
  if (missing === 0) {
    return null
  }
  const said = `${counted(missing, 'days')} with no net P&L ${missing === 1 ? 'is' : 'are'} not drawn`
  const cause = causesOf(unknown, 'net_pnl')
  return <p className={styles.note}>{cause === null ? said : `${said}: ${cause}`}</p>
}

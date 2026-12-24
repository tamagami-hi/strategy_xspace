import type { ReactNode } from 'react'
import type { DayRow, EquityCurve } from '../api/types'
import type { Unknowns } from '../api/types/unknowns'
import { curveStop } from '../charts/curve'
import { causesOf, cellParts, partsText } from '../format/causes'
import { counted } from '../format/counts'
import { isGap } from '../format/dayStatus'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/results.module.css'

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

function because(said: string, unknown: Unknowns | undefined) {
  const cause = causesOf(unknown, 'net_pnl')
  return cause === null ? said : `${said}: ${cause}`
}

export function CurveStops({ curve, unknown }: { curve: Pick<EquityCurve, 'points'> | undefined; unknown: Unknowns | undefined }) {
  const stop = curveStop(curve?.points ?? [])
  if (stop === null) {
    return null
  }
  return <p className={styles.note}>{because(`The curve stops on ${stop.date}, the first day with no net P&L`, unknown)}</p>
}

export function UnknownDays({ days, unknown }: { days: DayRow[] | undefined; unknown: Unknowns | undefined }) {
  const missing = (days ?? []).filter((day) => day.kept && !isGap(day) && day.net_pnl_paise === null).length
  if (missing === 0) {
    return null
  }
  const said = `${counted(missing, 'days')} with no net P&L ${missing === 1 ? 'is' : 'are'} not drawn`
  return <p className={styles.note}>{because(said, unknown)}</p>
}

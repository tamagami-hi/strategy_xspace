import { useMemo } from 'react'
import type { ReplayEvent, ReplayFill, ReplayGapEvent } from '../api/types/replay'
import { type Column, VirtualTable } from '../components/VirtualTable'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'

interface LogRow {
  ts: number
  text: string
}

const COLUMNS: Column<LogRow>[] = [
  { key: 'time', header: 'Time', cell: (row) => istSeconds(row.ts) },
  { key: 'what', header: 'What', cell: (row) => row.text },
]

function fillText({ side, qty, security_id: security, price_paise: price, leg, reason }: ReplayFill) {
  return `${side} ${qty} of ${security} at ${formatRupees(price)}, leg ${leg}, ${reason}`
}

export function logRows(fills: ReplayFill[], events: ReplayEvent[], crossed: ReplayGapEvent[]) {
  const rows: LogRow[] = [
    ...fills.map((fill) => ({ ts: fill.ts, text: fillText(fill) })),
    ...events.map(({ ts, kind, detail }) => ({ ts, text: `${kind}: ${detail}` })),
    ...crossed.map(({ from_ts: ts, to_ts: to }) => ({ ts, text: `no data until ${istSeconds(to)}` })),
  ]
  return rows.toSorted((left, right) => right.ts - left.ts)
}

export function EventLog({
  fills,
  events,
  crossed,
}: {
  fills: ReplayFill[]
  events: ReplayEvent[]
  crossed: ReplayGapEvent[]
}) {
  const rows = useMemo(() => logRows(fills, events, crossed), [fills, events, crossed])
  return (
    <VirtualTable
      label="Events"
      columns={COLUMNS}
      rows={rows}
      rowKey={(row) => `${row.ts}:${row.text}`}
      empty="Nothing has happened yet"
    />
  )
}

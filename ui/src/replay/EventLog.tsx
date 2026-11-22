import { useMemo } from 'react'
import type { ReplayEvent, ReplayFill, ReplayGapEvent } from '../api/types/replay'
import { type Column, VirtualTable } from '../components/VirtualTable'
import { InstrumentName } from '../chain/InstrumentName'
import { readableDetail } from '../format/detail'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'

interface LogRow {
  ts: number
  text: string
  security: number | null
}

const COLUMNS: Column<LogRow>[] = [
  { key: 'time', header: 'Time', cell: (row) => istSeconds(row.ts) },
  { key: 'what', header: 'What', cell: (row) => row.text },
  { key: 'instrument', header: 'Instrument', cell: (row) => <InstrumentName id={row.security} /> },
]

function fillText({ side, qty, price_paise: price, leg, reason }: ReplayFill) {
  return `${side} ${qty} at ${formatRupees(price)}, leg ${leg}, ${reason}`
}

function detailOf(detail: string) {
  try {
    return readableDetail(JSON.parse(detail))
  } catch {
    return detail
  }
}

export function logRows(fills: ReplayFill[], events: ReplayEvent[], crossed: ReplayGapEvent[]) {
  const rows: LogRow[] = [
    ...fills.map((fill) => ({ ts: fill.ts, text: fillText(fill), security: fill.security_id })),
    ...events.map(({ ts, kind, detail }) => ({ ts, text: `${kind}: ${detailOf(detail)}`, security: null })),
    ...crossed.map(({ from_ts: ts, to_ts: to }) => ({ ts, text: `no data until ${istSeconds(to)}`, security: null })),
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

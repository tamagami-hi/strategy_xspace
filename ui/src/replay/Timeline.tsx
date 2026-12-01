import { useMemo, useState } from 'react'
import type { ClosedTrade, ReplayEvent, ReplayFill, ReplayGapEvent } from '../api/types/replay'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'
import { known } from '../format/unknown'
import styles from '../styles/replayPanel.module.css'
import { type Happening, KINDS, type Kind, byMinute, happenings } from './timeline'
import { toneOf } from './tone'
import type { InstrumentsOf } from './useInstrumentsOf'

const FIRST_SHOWN: readonly Kind[] = ['trade', 'strategy', 'data']

function pnlText(row: Happening) {
  return row.pnl === undefined ? '' : known(row.pnl, formatRupees)
}

function spoken(row: Happening) {
  return [istSeconds(row.ts), row.title, pnlText(row), row.detail].filter((part) => part !== '').join(', ')
}

function Item({ row, onSeek }: { row: Happening; onSeek: (ts: number) => void }) {
  return (
    <li className={styles.item} data-mood={row.mood}>
      <button type="button" aria-label={`${spoken(row)}: go there`} title="Go there" onClick={() => onSeek(row.ts)}>
        <time className={styles.itemTime}>{istSeconds(row.ts)}</time>
        <span className={styles.itemTitle}>{row.title}</span>
        {row.pnl !== undefined && (
          <strong className={styles.itemPnl} data-tone={toneOf(row.pnl)}>
            {pnlText(row)}
          </strong>
        )}
        {row.detail !== '' && <span className={styles.itemDetail}>{row.detail}</span>}
      </button>
    </li>
  )
}

export function Timeline({
  fills,
  events,
  crossed,
  closed,
  instruments,
  onSeek,
}: {
  fills: readonly ReplayFill[]
  events: readonly ReplayEvent[]
  crossed: readonly ReplayGapEvent[]
  closed: readonly ClosedTrade[]
  instruments: InstrumentsOf
  onSeek: (ts: number) => void
}) {
  const [shown, setShown] = useState<readonly Kind[]>(FIRST_SHOWN)
  const all = useMemo(() => happenings(fills, events, crossed, closed, instruments), [fills, events, crossed, closed, instruments])
  const rows = all.filter((row) => shown.includes(row.kind))
  const toggle = (kind: Kind) =>
    setShown((held) => (held.includes(kind) ? held.filter((each) => each !== kind) : [...held, kind]))
  return (
    <>
      <div role="group" aria-label="Events shown" className={styles.filters}>
        {KINDS.map(([kind, name]) => (
          <button key={kind} type="button" aria-pressed={shown.includes(kind)} onClick={() => toggle(kind)}>
            {name} {all.filter((row) => row.kind === kind).length}
          </button>
        ))}
      </div>
      <div className={styles.body}>
        {rows.length === 0 ? (
          <p className={styles.empty}>{all.length === 0 ? 'Nothing has happened yet' : 'Nothing of these has happened'}</p>
        ) : (
          <ol className={styles.timeline} aria-label="Events">
            {byMinute(rows).map(([minute, items]) => (
              <li key={minute}>
                <h3>{minute}</h3>
                <ol>
                  {items.map((row) => (
                    <Item key={row.key} row={row} onSeek={onSeek} />
                  ))}
                </ol>
              </li>
            ))}
          </ol>
        )}
      </div>
    </>
  )
}

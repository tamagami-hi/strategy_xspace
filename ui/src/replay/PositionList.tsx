import type { ClosedTrade, ReplayFill, ReplayPosition } from '../api/types/replay'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'
import { known } from '../format/unknown'
import { reasonName } from '../format/reasons'
import styles from '../styles/replayPanel.module.css'
import { legBoxes, levelWords } from './charts/boxes'
import { shortName } from './instrumentLabel'
import type { LevelBook } from './levelBook'
import { toneOf } from './tone'
import type { InstrumentsOf } from './useInstrumentsOf'

function money(paise: number | null) {
  return known(paise, formatRupees)
}

function Row({
  qty,
  name,
  pnl,
  closed = false,
  onShow,
  children,
}: {
  qty: number
  name: string
  pnl: number | null
  closed?: boolean
  onShow: () => void
  children: string
}) {
  const sold = qty < 0
  return (
    <li className={styles.position} data-closed={closed}>
      <button type="button" className={styles.positionName} title="Show its chart" onClick={onShow}>
        <span className={styles.side} data-side={sold ? 'sell' : 'buy'}>
          {sold ? 'Sell' : 'Buy'}
        </span>
        <span>
          {Math.abs(qty)} {name}
        </span>
      </button>
      <strong className={styles.positionPnl} data-tone={toneOf(pnl)}>
        {money(pnl)}
      </strong>
      <span className={styles.positionDetail}>{children}</span>
    </li>
  )
}

function openText({ leg, avg_paise: average, ltp_paise: ltp }: ReplayPosition, levels: string | null) {
  const held = `Leg ${leg + 1}: ${money(average)}, now ${money(ltp)}`
  return levels === null ? held : `${held}; ${levels}`
}

function closedText({ leg, entry_ts: entry, entry_paise: entered, exit_ts: exit, exit_paise: left, reason }: ClosedTrade) {
  const opened = `Leg ${leg + 1}: ${formatRupees(entered)} at ${istSeconds(entry)}`
  return exit === null
    ? `${opened}, not closed`
    : `${opened}, out at ${money(left)} at ${istSeconds(exit)}, ${reasonName(reason)}`
}

function byLatest(left: ClosedTrade, right: ClosedTrade) {
  return (right.exit_ts ?? Number.POSITIVE_INFINITY) - (left.exit_ts ?? Number.POSITIVE_INFINITY)
}

export function PositionList({
  positions,
  closed,
  fills = [],
  levels,
  position = 0,
  instruments,
  onShow,
}: {
  positions: readonly ReplayPosition[]
  closed: readonly ClosedTrade[]
  fills?: readonly ReplayFill[]
  levels?: LevelBook
  position?: number
  instruments: InstrumentsOf
  onShow: (security: number) => void
}) {
  const boxes = levels === undefined || levels.defs.length === 0 ? [] : legBoxes(fills, levels, position)
  const wordsOf = (leg: number) => {
    const box = boxes.find((each) => each.leg === leg && each.open)
    return box === undefined ? null : levelWords(box, position)
  }
  if (positions.length === 0 && closed.length === 0) {
    return <p className={styles.empty}>No position yet</p>
  }
  return (
    <div className={styles.positions}>
      {positions.length > 0 && (
        <>
          <h3>{`Open (${positions.length})`}</h3>
          <ul aria-label="Open positions">
            {positions.map((row) => (
              <Row
                key={`${row.leg}-${row.security_id}`}
                qty={row.qty}
                name={shortName(instruments.get(row.security_id))}
                pnl={row.pnl_paise}
                onShow={() => onShow(row.security_id)}
              >
                {openText(row, wordsOf(row.leg))}
              </Row>
            ))}
          </ul>
        </>
      )}
      {closed.length > 0 && (
        <>
          <h3>{`Closed (${closed.length})`}</h3>
          <ul aria-label="Closed positions">
            {closed.toSorted(byLatest).map((row) => (
              <Row
                key={`${row.leg}-${row.security_id}-${row.entry_ts}`}
                qty={row.qty}
                name={shortName(instruments.get(row.security_id))}
                pnl={row.pnl_paise}
                closed
                onShow={() => onShow(row.security_id)}
              >
                {closedText(row)}
              </Row>
            ))}
          </ul>
        </>
      )}
    </div>
  )
}

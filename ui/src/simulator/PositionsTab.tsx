import type { BookLeg, ManualBook, OrderAsked } from '../api/types/book'
import { StandIns } from '../components/StandIns'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'
import { known } from '../format/unknown'
import { toneOf } from '../replay/tone'
import type { ReplaySession } from '../replay/useReplaySession'
import styles from '../styles/simulator.module.css'
import { BookCharges } from './BookCharges'
import { BookFile } from './BookFile'
import { bookName, exitOrder, sideWord } from './bookNames'

const UNPRICED = 'a leg’s price is unknown at this second'
const GROSS = 'gross at LTP'
const HEADERS = ['In', 'Side', 'Instrument', 'Lots', 'Entry', 'Now', 'MTM', '']

function money(paise: number | null) {
  return known(paise, formatRupees)
}

function lotsText({ lots, entered_lots: entered }: BookLeg) {
  return lots === entered ? String(lots) : `${lots} of ${entered}`
}

interface LegRowProps {
  leg: BookLeg
  underlying: string
  included: boolean
  onInclude: (included: boolean) => void
  onOrder: (order: OrderAsked) => void
}

function LegRow({ leg, underlying, included, onInclude, onOrder }: LegRowProps) {
  const open = leg.lots > 0
  const mtm = open ? leg.mtm_paise : leg.realised_paise
  return (
    <tr data-closed={!open}>
      <td>
        <input type="checkbox" aria-label={`Include leg ${leg.id} in the payoff`} checked={included} onChange={(event) => onInclude(event.target.checked)} />
      </td>
      <td data-text className={styles.side} data-side={leg.side}>
        {sideWord(leg.side)}
      </td>
      <td data-text>{bookName(underlying, leg.instrument)}</td>
      <td>{lotsText(leg)}</td>
      <td>
        {formatRupees(leg.entry_paise)} <span className={styles.muted}>at {istSeconds(leg.entry_ts)}</span>
      </td>
      <td>{money(leg.ltp_paise)}</td>
      <td data-tone={toneOf(mtm)}>
        {money(mtm)}
        {!open && <span className={styles.muted}> realised</span>}
      </td>
      <td>
        {open ? (
          <button type="button" aria-label={`Exit leg ${leg.id}`} onClick={() => onOrder(exitOrder(leg))}>
            Exit
          </button>
        ) : (
          <span className={styles.muted}>Closed</span>
        )}
      </td>
    </tr>
  )
}

function Figure({ label, paise, cause, note }: { label: string; paise: number | null; cause?: string; note?: string }) {
  return (
    <div role="group" aria-label={label} className={styles.figure}>
      <span className={styles.label}>{label}</span>
      <strong data-tone={toneOf(paise)}>{money(paise)}</strong>
      {paise === null && cause && <span className={styles.muted}>{cause}</span>}
      {note && <span className={styles.muted}>{note}</span>}
    </div>
  )
}

interface PositionsTabProps {
  session: ReplaySession
  book: ManualBook | null
  left: ReadonlySet<number>
  onLeave: (leg: number, left: boolean) => void
  onOrder: (order: OrderAsked) => void
}

export function PositionsTab({ session, book, left, onLeave, onOrder }: PositionsTabProps) {
  const legs = book?.legs ?? []
  return (
    <div className={styles.tab}>
      {legs.length === 0 ? (
        <p className={styles.note}>No leg placed yet</p>
      ) : (
        <div className={styles.legsBox}>
          <table aria-label="Legs" className={styles.legs}>
            <thead>
              <tr>
                {HEADERS.map((name, at) => (
                  <th key={at} scope="col">
                    {name}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {legs.map((leg) => (
                <LegRow
                  key={leg.id}
                  leg={leg}
                  underlying={session.underlying}
                  included={!left.has(leg.id)}
                  onInclude={(included) => onLeave(leg.id, !included)}
                  onOrder={onOrder}
                />
              ))}
            </tbody>
          </table>
        </div>
      )}
      <div className={styles.foot}>
        <Figure label="Realised" paise={book?.realised_paise ?? null} />
        <Figure label="Unrealised" paise={book?.unrealised_paise ?? null} cause={UNPRICED} />
        <Figure label="Total" paise={book?.total_paise ?? null} cause={UNPRICED} note={GROSS} />
      </div>
      <StandIns notes={book?.stand_ins ?? []} />
      <BookCharges id={session.id} book={book} />
      <BookFile session={session} />
    </div>
  )
}

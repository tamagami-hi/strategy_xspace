import { useId } from 'react'
import type { PictureAnswer } from '../../api/types/whatif'
import type { TableAnswer } from '../../api/types/whatifTable'
import { ReadFailure } from '../../components/ReadFailure'
import { strikeText } from '../../format/strike'
import type { ReplaySession } from '../../replay/useReplaySession'
import styles from '../../styles/whatIfTable.module.css'
import { useSettled } from '../useSettled'
import { CellSplit } from './CellSplit'
import { TableChoices } from './TableChoices'
import { TableFacts } from './TableFacts'
import { WorthGrid } from './WorthGrid'
import { type Card, type Down, FIRST_PRESSED, type Side, askedOf, isTyped } from './cards'
import { SIDES, countsWith, exactText, priceToSee, refusedText, wrongText } from './tableWords'
import { useTable } from './useTables'

const PAISE = 100
const DOWNS: readonly (readonly [Down, string])[] = [
  ['time', 'Time'],
  ['volatility', 'Volatility'],
]

type Change = (more: Partial<Card>) => void

function Counted({ card, answer, onChange }: { card: Card; answer: TableAnswer; onChange: Change }) {
  const wanted = card.typed.wanted
  const { higher_before_half_past_nine: before, wanted_paise: shown } = answer
  const isHigher = before !== null && (shown === null || before.paise > shown)
  const take = (paise: number) => onChange({ typed: { ...card.typed, wanted: (paise / PAISE).toFixed(2) } })
  return (
    <p className={styles.means}>
      {`${countsWith(answer)} ${priceToSee(answer, wanted !== undefined)}`}
      {isHigher && (
        <>
          {` Before 9:30 it cost ${exactText(before.paise)}. `}
          <button type="button" onClick={() => take(before.paise)}>{`Take ${exactText(before.paise)}`}</button>
        </>
      )}
    </p>
  )
}

function Result({ card, answer, underlying, onChange }: { card: Card; answer: TableAnswer; underlying: string; onChange: Change }) {
  const { rows, missing, nearest } = answer
  if (rows === null) {
    return <p className={styles.held}>{refusedText(missing ?? 'no_price')}</p>
  }
  const row = rows[Math.min(card.pressed[0], rows.length - 1)]
  return (
    <>
      <WorthGrid {...{ answer, rows, card, underlying }} onPress={(pressed) => onChange({ pressed })} />
      <Counted {...{ card, answer, onChange }} />
      <CellSplit answer={answer} row={row} at={nearest + card.pressed[1]} underlying={underlying} />
    </>
  )
}

export function TableCard({
  card,
  session,
  picture,
  isSeen,
  onChange,
  onRemove,
}: {
  card: Card
  session: ReplaySession
  picture: PictureAnswer
  isSeen: boolean
  onChange: Change
  onRemove: () => void
}) {
  const wrongId = useId()
  const { underlying, chain, live } = session
  const settled = useSettled(card)
  const now = askedOf(card, { replay: session.id, version: picture.version, dayTs: picture.minute_ts })
  const wrong = 'wrong' in now ? now.wrong : null
  const asked = wrong === null ? askedOf(settled, { replay: session.id, version: picture.version, dayTs: picture.minute_ts }) : null
  const query = useTable({ replay: session.id, card, asked, isSeen })
  const answer = query.data
  const market = live === undefined ? 'with the replay' : 'live'
  const strikes = chain?.strikes ?? []
  const named = `${strikeText(card.strike)} ${SIDES[card.side]}`
  const other = (more: Partial<Card>) => onChange({ ...more, typed: {} })
  return (
    <article className={styles.card} aria-label={named}>
      <div className={styles.bar}>
        <select aria-label="Strike" value={card.strike} onChange={(event) => other({ strike: Number(event.target.value) })}>
          {(strikes.includes(card.strike) ? strikes : [card.strike, ...strikes]).map((each) => (
            <option key={each} value={each}>
              {strikeText(each)}
            </option>
          ))}
        </select>
        <select aria-label="Option" value={card.side} onChange={(event) => other({ side: event.target.value as Side })}>
          {Object.entries(SIDES).map(([side, name]) => (
            <option key={side} value={side}>
              {name}
            </option>
          ))}
        </select>
        {!card.isOpen && <strong>{exactText(answer?.now.price_paise ?? null)}</strong>}
        <span className={styles.end}>
          {isTyped(card) ? (
            <button type="button" className={styles.back} onClick={() => onChange({ typed: {} })}>
              {live === undefined ? 'Back to the replay' : 'Back to live'}
            </button>
          ) : (
            <span className={styles.follows} title={market}>
              <span>{market}</span>
            </span>
          )}
          <button type="button" className={styles.plain} aria-expanded={card.isOpen} onClick={() => onChange({ isOpen: !card.isOpen })}>
            {card.isOpen ? 'Fold' : 'Open'}
          </button>
          <button type="button" className={styles.plain} aria-label={`Remove ${named}`} title="Remove" onClick={onRemove}>
            ✕
          </button>
        </span>
      </div>
      {card.isOpen && (
        <div className={styles.body}>
          <TableFacts {...{ underlying, answer, wrong, wrongId }} typed={card.typed} onTyped={(typed) => onChange({ typed })} />
          <div className={styles.line}>
            <div role="group" aria-label="Across" className={styles.sides}>
              {DOWNS.map(([down, name]) => (
                <button key={down} type="button" aria-pressed={card.down === down} onClick={() => onChange({ down, pressed: FIRST_PRESSED[down] })}>
                  {name}
                </button>
              ))}
            </div>
            <button type="button" aria-expanded={card.hasChoices} onClick={() => onChange({ hasChoices: !card.hasChoices })}>
              Choices
            </button>
          </div>
          {card.hasChoices && <TableChoices {...{ card, wrong, wrongId, onChange }} />}
          {wrong !== null && (
            <p id={wrongId} role="alert" className={styles.wrong}>
              {wrongText(wrong, underlying)}
            </p>
          )}
          <ReadFailure what="The table" query={query} />
          {answer !== undefined && wrong === null && <Result {...{ card, answer, underlying, onChange }} />}
        </div>
      )}
    </article>
  )
}

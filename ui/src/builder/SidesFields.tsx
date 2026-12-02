import styles from '../styles/builder.module.css'
import stacks from '../styles/stacks.module.css'
import { HelpLine } from './Disclosure'
import { type Books, type Draft, type SideDraft, nextSideId } from './draft'
import { ExitConditions } from './ExitConditions'
import { ExpressionField } from './ExpressionField'
import { Chips, Numeric } from './fields'
import { listed } from './plainParts'

const READS = {
  short: 'An expression reads the market at each second, and nothing after it.',
  rest:
    'It reads spot, option(ref, side), future(slot), straddle(ref), straddle_vwap(ref) (the straddle’s VWAP of the minutes ended so far, ref "atm" or "strike:25000"), ' +
    'atm_iv, vix, leg("id"), combined_premium, mtm, bar(s, "5m"), time, dte, weekday and param("name"), and the functions sma, ema, wma, rsi, macd, bollinger, atr, ' +
    'supertrend, adx, stoch, donchian, vwap, pivot, opening_range, lowest, highest, ago, realised_vol, iv, delta, iv_rank, oi_change, pcr and spike. ' +
    'Help, Docs, The expression language has each one.',
}

const BOOKS: readonly (readonly [Books, string])[] = [
  ['shared', 'One shared book'],
  ['per_side', 'Each side its own book'],
]

const FIRES =
  'Each side fires when its expression turns true and opens only its own legs, never while a leg is open; of two that turn true together, the first listed that may enter does.'

const OWN_BOOK =
  "With each side its own book, a side's entry starts the overall stop, target, trail and lock afresh, and an overall stop or target ends only that side's book, so " +
  "another side may still enter that day; the daily limits still read the whole day. A side's own exit conditions act only while its legs are open, and the strategy's on every side."

export function ExpressionHelp() {
  return <HelpLine about="what an expression reads" short={READS.short} rest={READS.rest} />
}

export function blankSide(id: string): SideDraft {
  return { id, expr: '', open: [], maxEntries: '', exits: [] }
}

interface SidesProps {
  draft: Draft
  update: (patch: Partial<Draft>) => void
  spec: unknown
}

interface SideProps {
  side: SideDraft
  index: number
  ids: readonly string[]
  isOwnBook: boolean
  isOnly: boolean
  spec: unknown
  change: (patch: Partial<SideDraft>) => void
  remove: () => void
}

function unopened(draft: Draft) {
  return draft.legs.map((each) => each.id).filter((id) => !draft.sides.some((side) => side.open.includes(id)))
}

function BooksChoice({ books, onChange }: { books: Books; onChange: (books: Books) => void }) {
  return (
    <div role="radiogroup" aria-label="Books" className={styles.row}>
      {BOOKS.map(([each, text]) => (
        <label key={each}>
          <input type="radio" name="books" checked={books === each} onChange={() => onChange(each)} />
          {text}
        </label>
      ))}
    </div>
  )
}

function SideFields({ side, index, ids, isOwnBook, isOnly, spec, change, remove }: SideProps) {
  const name = `Side ${index + 1}`
  const path = `/entry/sides/${index}`
  return (
    <div role="group" aria-label={name} className={`${stacks.stack} ${stacks.side}`}>
      <ExpressionField label={`${name} expression`} value={side.expr} onChange={(expr) => change({ expr })} spec={spec} path={`${path}/expr`} />
      <div className={styles.row}>
        <Chips label={`${name} opens`} all={ids} chosen={side.open} onChange={(open) => change({ open })} path={`${path}/open`} />
        {isOwnBook && (
          <Numeric
            label={`${name} entries a day, at most`}
            value={side.maxEntries}
            onChange={(maxEntries) => change({ maxEntries })}
            path={`${path}/max_entries`}
          />
        )}
      </div>
      {isOwnBook && (
        <ExitConditions owner={name} exits={side.exits} onChange={(exits) => change({ exits })} spec={spec} path={`${path}/exit_conditions`} />
      )}
      <button type="button" disabled={isOnly} onClick={remove}>
        Remove side {index + 1}
      </button>
    </div>
  )
}

export function SidesFields({ draft, update, spec }: SidesProps) {
  const ids = draft.legs.map((each) => each.id)
  const isOwnBook = draft.books === 'per_side'
  const change = (index: number) => (patch: Partial<SideDraft>) =>
    update({ sides: draft.sides.map((each, at) => (at === index ? { ...each, ...patch } : each)) })
  const alone = unopened(draft)
  return (
    <>
      <ExpressionHelp />
      <BooksChoice books={draft.books} onChange={(books) => update({ books })} />
      {draft.sides.map((each, index) => (
        <SideFields
          key={each.id}
          side={each}
          index={index}
          ids={ids}
          isOwnBook={isOwnBook}
          isOnly={draft.sides.length === 1}
          spec={spec}
          change={change(index)}
          remove={() => update({ sides: draft.sides.filter((_, at) => at !== index) })}
        />
      ))}
      <div className={styles.row}>
        <button type="button" onClick={() => update({ sides: [...draft.sides, blankSide(nextSideId(draft.sides))] })}>
          Add a side
        </button>
      </div>
      {alone.length > 0 && (
        <p className={styles.note} role="status">
          No side opens {listed(alone)} yet: every leg needs exactly one side.
        </p>
      )}
      <Numeric label="Entries a day, at most" value={draft.maxEntries} onChange={(maxEntries) => update({ maxEntries })} path="/entry/max_entries" />
      <p className={styles.note}>{FIRES}</p>
      {isOwnBook && <p className={styles.note}>{OWN_BOOK}</p>}
    </>
  )
}

import styles from '../styles/builder.module.css'
import { HelpLine } from './Disclosure'
import { type Draft, type SideDraft, nextSideId } from './draft'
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

export function ExpressionHelp() {
  return <HelpLine about="what an expression reads" short={READS.short} rest={READS.rest} />
}

export function blankSide(id: string): SideDraft {
  return { id, expr: '', open: [] }
}

interface SidesProps {
  draft: Draft
  update: (patch: Partial<Draft>) => void
  spec: unknown
}

function unopened(draft: Draft) {
  return draft.legs.map((each) => each.id).filter((id) => !draft.sides.some((side) => side.open.includes(id)))
}

export function SidesFields({ draft, update, spec }: SidesProps) {
  const ids = draft.legs.map((each) => each.id)
  const change = (index: number, patch: Partial<SideDraft>) =>
    update({ sides: draft.sides.map((each, at) => (at === index ? { ...each, ...patch } : each)) })
  const alone = unopened(draft)
  return (
    <>
      <ExpressionHelp />
      {draft.sides.map((each, index) => {
        const name = `Side ${index + 1}`
        return (
          <div key={each.id} role="group" aria-label={name} className={styles.row}>
            <ExpressionField
              label={`${name} expression`}
              value={each.expr}
              onChange={(expr) => change(index, { expr })}
              spec={spec}
              path={`/entry/sides/${index}/expr`}
            />
            <Chips
              label={`${name} opens`}
              all={ids}
              chosen={each.open}
              onChange={(open) => change(index, { open })}
              path={`/entry/sides/${index}/open`}
            />
            <button
              type="button"
              disabled={draft.sides.length === 1}
              onClick={() => update({ sides: draft.sides.filter((_, at) => at !== index) })}
            >
              Remove side {index + 1}
            </button>
          </div>
        )
      })}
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
      <p className={styles.note}>
        Each side fires when its expression turns true and opens only its own legs, never while a leg is open; of two that turn true together, the first listed that may
        enter does.
      </p>
    </>
  )
}

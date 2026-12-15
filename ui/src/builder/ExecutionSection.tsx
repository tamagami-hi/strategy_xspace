import styles from '../styles/builder.module.css'
import { MoreOptions } from './Disclosure'
import { Choose, SectionFor, Text } from './fields'
import { choiceWords } from './plainWords'
import { isRuinLevel } from './sections'
import type { FormProps } from './TimingSection'

const SELECTION = [
  ['ltp', 'LTP'],
  ['mid', 'mid'],
] as const

const UNRESOLVED = [
  ['skip_day', 'skips the day'],
  ['skip_leg', 'skips the leg'],
] as const

const WAITS = 'Left empty, an entry waits for OI and a touch with no time limit, up to the close.'
const CLOSED = "after the entry's decision, the entry is cancelled and its filled legs are closed, with the exit reason entry cancelled."

function unfilledWords(seconds: string): string {
  const typed = seconds.trim()
  if (typed === '') return `${WAITS} With a number, it is a strict time limit: if any leg has not filled that many seconds ${CLOSED}`
  const unit = typed === '1' ? 'second' : 'seconds'
  return `A strict time limit: if any leg has not filled ${typed} ${unit} ${CLOSED} ${WAITS}`
}

export function ExecutionSection({ draft, update, issues }: FormProps) {
  const moreSet = draft.selectionPrice !== 'ltp' || draft.onUnresolved !== 'skip_day' || draft.unfilledCancel.trim() !== ''
  return (
    <SectionFor of="execution" issues={issues}>
      <div className={styles.pair}>
        <div className={styles.noted}>
          <Text
            label="Slippage, % of premium"
            figure
            value={draft.slippage}
            onChange={(slippage) => update({ slippage })}
            path="/slippage/pct_of_premium"
          />
          <p className={styles.note}>
            {draft.slippage.trim() === '' ? 'Unset. ' : ''}Applied after the run; it moves no stop or target.
          </p>
        </div>
        <div className={styles.noted}>
          <Text
            label="Ruin level, % of capital lost"
            figure
            value={draft.ruinLevel}
            onChange={(ruinLevel) => update({ ruinLevel })}
            path="/ruin_level"
          />
          <p className={styles.note}>Empty means equity reaching zero. Measured after the run; it changes no trade.</p>
          {!isRuinLevel(draft.ruinLevel) && <p className={styles.problem}>Type a percentage above 0, at most 100.</p>}
        </div>
      </div>
      <MoreOptions holds="the price strikes are chosen by, a leg that cannot be resolved, an entry left unfilled" isSet={moreSet} says={[choiceWords(draft)]}>
        <div className={styles.row}>
          <Choose
            label="Strikes chosen by"
            value={draft.selectionPrice}
            options={SELECTION}
            onChange={(selectionPrice) => update({ selectionPrice })}
          />
          <Choose
            label="A leg that cannot be resolved"
            value={draft.onUnresolved}
            options={UNRESOLVED}
            onChange={(onUnresolved) => update({ onUnresolved })}
          />
        </div>
        <div className={styles.noted}>
          <Text
            label="Cancel the entry when a leg has not filled after, seconds (optional)"
            figure
            value={draft.unfilledCancel}
            onChange={(unfilledCancel) => update({ unfilledCancel })}
            path="/unfilled_entry_cancel_seconds"
          />
          <p className={styles.note}>{unfilledWords(draft.unfilledCancel)}</p>
        </div>
      </MoreOptions>
    </SectionFor>
  )
}

import type { Problem } from '../api/types'
import styles from '../styles/builder.module.css'
import { DTES, type Draft, WEEKDAYS, notDates } from './draft'
import { Chips, Choose, Section, Text } from './fields'
import { LegRows } from './LegRows'
import { UnderlyingPicker } from './UnderlyingPicker'

export interface FormProps {
  draft: Draft
  update: (patch: Partial<Draft>) => void
  issues: Problem[]
}

function Timing({ draft, update, issues }: FormProps) {
  return (
    <Section title="Timing" prefix="/timing" issues={issues}>
      <div role="radiogroup" aria-label="Entry" className={styles.row}>
        <label>
          <input type="radio" name="entry" checked={draft.entry === 'at'} onChange={() => update({ entry: 'at' })} />
          At a time
        </label>
        <label>
          <input
            type="radio"
            name="entry"
            checked={draft.entry === 'between'}
            onChange={() => update({ entry: 'between' })}
          />
          Within a range
        </label>
      </div>
      {draft.entry === 'at' ? (
        <>
          <Text label="Enters at" type="time" value={draft.at} onChange={(at) => update({ at })} />
          <p className={styles.note}>
            Enters at that second, or the first captured second within 60 s after it; otherwise no entry that day.
          </p>
        </>
      ) : (
        <>
          <Text label="From" type="time" value={draft.from} onChange={(from) => update({ from })} />
          <Text label="To" type="time" value={draft.to} onChange={(to) => update({ to })} />
          <p className={styles.note}>Enters at the first second its conditions hold; no entry that day if they never do.</p>
        </>
      )}
      <Text label="Exit time" type="time" value={draft.exitTime} onChange={(exitTime) => update({ exitTime })} />
      <Text
        label="No re-entry after"
        type="time"
        value={draft.noReentryAfter}
        onChange={(noReentryAfter) => update({ noReentryAfter })}
      />
    </Section>
  )
}

function Filters({ draft, update, issues }: FormProps) {
  const wrongDates = notDates(draft.excludedDates)
  return (
    <Section title="Filters" prefix="/filters" issues={issues}>
      <p className={styles.note}>
        The run's base view: applied after the run, and changeable on its results without running it again.
      </p>
      <Chips label="DTE" all={DTES} chosen={draft.dte} onChange={(dte) => update({ dte })} disabled={draft.dteEvery} />
      <Text
        label="Further DTEs, 7 to 40"
        value={draft.dteMore}
        onChange={(dteMore) => update({ dteMore })}
        disabled={draft.dteEvery}
      />
      <div className={styles.row}>
        <button type="button" disabled={draft.dteEvery} onClick={() => update({ dte: [...DTES], dteMore: '' })}>
          0–6
        </button>
        <button type="button" disabled={draft.dteEvery} onClick={() => update({ dte: [0], dteMore: '' })}>
          Expiry day only
        </button>
        <label>
          <input
            type="checkbox"
            checked={draft.dteEvery}
            onChange={(event) => update({ dteEvery: event.target.checked })}
          />
          Every DTE
        </label>
      </div>
      <Chips label="Weekdays" all={WEEKDAYS} chosen={draft.weekdays} onChange={(weekdays) => update({ weekdays })} />
      <Choose
        label="VIX"
        value={draft.vixOp}
        options={[
          ['off', 'off'],
          ['above', 'above'],
          ['below', 'below'],
        ]}
        onChange={(vixOp) => update({ vixOp })}
      />
      {draft.vixOp !== 'off' && (
        <>
          <Text label="India VIX" value={draft.vixValue} onChange={(vixValue) => update({ vixValue })} />
          <Choose
            label="VIX read at"
            value={draft.vixAt}
            options={[
              ['entry', 'the entry'],
              ['day_open', "the day's open"],
            ]}
            onChange={(vixAt) => update({ vixAt })}
          />
        </>
      )}
      <Text label="Excluded dates" value={draft.excludedDates} onChange={(excludedDates) => update({ excludedDates })} />
      <p className={styles.note}>Each date as YYYY-MM-DD, separated by commas or spaces.</p>
      {wrongDates.length > 0 && (
        <p className={styles.problem}>{`Not a date: ${wrongDates.join(', ')}. Write each as YYYY-MM-DD.`}</p>
      )}
    </Section>
  )
}

function Overall({ draft, update, issues }: FormProps) {
  return (
    <Section title="Overall" prefix="/overall_risk" issues={issues}>
      <Text
        label="Overall stop-loss, ₹ of MTM loss"
        value={draft.overallStop}
        onChange={(overallStop) => update({ overallStop })}
      />
      <Choose
        label="A leg's stop or target squares off"
        value={draft.squareOff}
        options={[
          ['partial', 'that leg'],
          ['complete', 'every leg'],
        ]}
        onChange={(squareOff) => update({ squareOff })}
      />
    </Section>
  )
}

function Execution({ draft, update, issues }: FormProps) {
  return (
    <Section title="Execution" prefix="/slippage" issues={issues}>
      <Text label="Slippage, % of premium" value={draft.slippage} onChange={(slippage) => update({ slippage })} />
      <p className={styles.note}>
        {draft.slippage.trim() === '' ? 'Unset. ' : ''}Applied after the run; it moves no stop or target.
      </p>
      <Choose
        label="Strikes chosen by"
        value={draft.selectionPrice}
        options={[
          ['ltp', 'LTP'],
          ['mid', 'mid'],
        ]}
        onChange={(selectionPrice) => update({ selectionPrice })}
      />
      <Choose
        label="A leg that cannot be resolved"
        value={draft.onUnresolved}
        options={[
          ['skip_day', 'skips the day'],
          ['skip_leg', 'skips the leg'],
        ]}
        onChange={(onUnresolved) => update({ onUnresolved })}
      />
    </Section>
  )
}

export function BuilderForm(props: FormProps) {
  const { draft, update, issues } = props
  return (
    <div className={styles.form}>
      <Section title="Strategy" prefix="/name" issues={issues}>
        <Text label="Name" value={draft.name} onChange={(name) => update({ name })} />
        <Text label="Description" value={draft.description} onChange={(description) => update({ description })} />
      </Section>
      <Section title="Instrument" prefix="/underlying" issues={issues}>
        <UnderlyingPicker value={draft.underlying} onChange={(underlying) => update({ underlying })} />
      </Section>
      <Timing {...props} />
      <Filters {...props} />
      <LegRows draft={draft} update={update} issues={issues} />
      <Overall {...props} />
      <Execution {...props} />
    </div>
  )
}

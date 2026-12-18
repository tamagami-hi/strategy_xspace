import { useContext } from 'react'
import type { Problem } from '../api/types'
import styles from '../styles/builder.module.css'
import { DecisionBarsField } from './DecisionBarsField'
import { HelpLine, MoreOptions } from './Disclosure'
import { type Draft, straddle, waits } from './draft'
import { Choose, FieldContext, Numeric, SectionFor, Text } from './fields'
import { lastReentry } from './plainOverall'
import { said } from './plainParts'
import { sessionWords } from './plainWords'

export interface FormProps {
  draft: Draft
  update: (patch: Partial<Draft>) => void
  issues: Problem[]
}

const HOLDINGS = [
  ['intraday', 'intraday'],
  ['btst', 'BTST'],
  ['positional', 'positional'],
] as const

function Holding({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  return (
    <div className={styles.row}>
      <Choose
        label="Strategy type"
        value={draft.holding}
        options={HOLDINGS}
        onChange={(holding) => update({ holding })}
        path="/strategy_type"
      />
      {draft.holding === 'btst' && (
        <Numeric
          label="Exit next day at"
          type="time"
          value={draft.exitNextDayAt}
          onChange={(exitNextDayAt) => update({ exitNextDayAt })}
          path="/strategy_type/exit_next_day_at"
        />
      )}
      {draft.holding === 'positional' && (
        <>
          <Numeric label="Entry DTE" value={draft.entryDte} onChange={(entryDte) => update({ entryDte })} path="/strategy_type/entry_dte" />
          <Numeric label="Exit DTE" value={draft.exitDte} onChange={(exitDte) => update({ exitDte })} path="/strategy_type/exit_dte" />
          <Numeric
            label="Exits at"
            type="time"
            value={draft.exitAt}
            onChange={(exitAt) => update({ exitAt })}
            path="/strategy_type/exit_at"
          />
        </>
      )}
    </div>
  )
}

function EntrySwitch({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  const { sectionIds } = useContext(FieldContext)
  const name = `${sectionIds}-entry`
  return (
    <>
      <div role="radiogroup" aria-label="Entry" className={styles.row}>
        <label>
          <input type="radio" name={name} checked={draft.entry === 'at'} onChange={() => update({ entry: 'at' })} />
          At a time
        </label>
        <label>
          <input
            type="radio"
            name={name}
            checked={draft.entry === 'between'}
            onChange={() => update({ entry: 'between' })}
          />
          Within a range
        </label>
      </div>
    </>
  )
}

function EntryTimes({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  return draft.entry === 'at' ? (
    <Numeric label="Enters at" type="time" value={draft.at} onChange={(at) => update({ at })} path="/timing/entry/at" />
  ) : (
    <>
      <Numeric label="From" type="time" value={draft.from} onChange={(from) => update({ from })} path="/timing/entry/between/0" />
      <Numeric label="To" type="time" value={draft.to} onChange={(to) => update({ to })} path="/timing/entry/between/1" />
    </>
  )
}

function EntryHelp({ draft }: Pick<FormProps, 'draft'>) {
  return draft.entry === 'at' ? (
    <>
      <HelpLine
        about="entering at a time"
        short="At that second, or soon after it."
        rest="Enters at that second, or the first captured second within 60 s after it; otherwise no entry that day."
      />
      {waits(draft) && <p className={styles.problem}>E_ENTRY_WINDOW: an entry that waits needs a range.</p>}
    </>
  ) : (
    <HelpLine
      about="entering within a range"
      short="At the first second its conditions hold."
      rest="Enters at the first second its conditions hold; no entry that day if they never do."
    />
  )
}

function sessionChanged(draft: Draft) {
  const start = straddle()
  return (
    draft.sessionStart !== start.sessionStart || draft.sessionEnd !== start.sessionEnd || draft.noReentryAfter !== start.noReentryAfter
  )
}

export function TimingSection({ draft, update, issues }: FormProps) {
  return (
    <SectionFor of="timing" issues={issues}>
      <Holding draft={draft} update={update} />
      <EntrySwitch draft={draft} update={update} />
      <div className={styles.row}>
        <EntryTimes draft={draft} update={update} />
        {draft.holding === 'intraday' && (
          <Numeric
            label="Exit time"
            type="time"
            value={draft.exitTime}
            onChange={(exitTime) => update({ exitTime })}
            path="/timing/exit_time"
          />
        )}
      </div>
      <EntryHelp draft={draft} />
      <DecisionBarsField draft={draft} update={update} />
      <MoreOptions holds="the session's hours, no re-entry after" isSet={sessionChanged(draft)} says={said([sessionWords(draft), lastReentry(draft)])}>
        <div className={styles.row}>
          <Text
            label="Session starts"
            type="time"
            value={draft.sessionStart}
            onChange={(sessionStart) => update({ sessionStart })}
            path="/session/start"
          />
          <Text
            label="Session ends"
            type="time"
            value={draft.sessionEnd}
            onChange={(sessionEnd) => update({ sessionEnd })}
            path="/session/end"
          />
        </div>
        <Numeric
          label="No re-entry after"
          type="time"
          value={draft.noReentryAfter}
          onChange={(noReentryAfter) => update({ noReentryAfter })}
          path="/timing/no_reentry_after"
        />
      </MoreOptions>
    </SectionFor>
  )
}

import { useMemo } from 'react'
import styles from '../styles/builder.module.css'
import { EntrySection } from './EntrySection'
import { Choose, FieldContext, Section, Text } from './fields'
import { FiltersSection } from './FiltersSection'
import { LegRows } from './LegRows'
import { OverallSection } from './OverallSection'
import { ParametersSection } from './ParametersSection'
import { type FormProps, TimingSection } from './TimingSection'
import { UnderlyingPicker } from './UnderlyingPicker'
import { fractionOfPercent } from './values'

export type { FormProps } from './TimingSection'

function isRuinLevel(text: string) {
  const fraction = fractionOfPercent(text)
  return fraction === null || (typeof fraction === 'number' && fraction > 0 && fraction <= 1)
}

function Execution({ draft, update, issues }: FormProps) {
  return (
    <Section title="Execution" prefix={['/slippage', '/selection_price', '/on_unresolved_leg', '/ruin_level']} issues={issues}>
      <Text
        label="Slippage, % of premium"
        value={draft.slippage}
        onChange={(slippage) => update({ slippage })}
        path="/slippage/pct_of_premium"
      />
      <p className={styles.note}>
        {draft.slippage.trim() === '' ? 'Unset. ' : ''}Applied after the run; it moves no stop or target.
      </p>
      <Text
        label="Ruin level, % of capital lost"
        value={draft.ruinLevel}
        onChange={(ruinLevel) => update({ ruinLevel })}
        path="/ruin_level"
      />
      <p className={styles.note}>Empty means equity reaching zero. Measured after the run; it changes no trade.</p>
      {!isRuinLevel(draft.ruinLevel) && <p className={styles.problem}>Type a percentage above 0, at most 100.</p>}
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
  const names = draft.parameters.map((each) => each.name).filter((name) => name !== '')
  const parameters = names.join('\n')
  const fields = useMemo(() => ({ issues, parameters: parameters === '' ? [] : parameters.split('\n') }), [issues, parameters])
  return (
    <FieldContext value={fields}>
      <div className={styles.form}>
        <Section title="Strategy" prefix={['/name', '/description']} issues={issues}>
          <Text label="Name" value={draft.name} onChange={(name) => update({ name })} path="/name" />
          <Text label="Description" value={draft.description} onChange={(description) => update({ description })} path="/description" />
        </Section>
        <Section title="Instrument" prefix="/underlying" issues={issues}>
          <UnderlyingPicker
            value={draft.underlying}
            onChange={(underlying, underlyingKind) => update({ underlying, underlyingKind })}
          />
        </Section>
        <TimingSection {...props} />
        <FiltersSection {...props} />
        <EntrySection {...props} />
        <LegRows draft={draft} update={update} issues={issues} />
        <OverallSection {...props} />
        <ParametersSection {...props} />
        <Execution {...props} />
      </div>
    </FieldContext>
  )
}

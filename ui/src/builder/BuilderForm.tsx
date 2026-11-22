import { useMemo } from 'react'
import styles from '../styles/builder.module.css'
import { EntrySection } from './EntrySection'
import { ExecutionSection } from './ExecutionSection'
import { FieldContext, SectionFor, Text } from './fields'
import { FiltersSection } from './FiltersSection'
import { LegRows } from './LegRows'
import { OverallSection } from './OverallSection'
import { ParametersSection } from './ParametersSection'
import { type FormProps, TimingSection } from './TimingSection'
import { UnderlyingPicker } from './UnderlyingPicker'

export type { FormProps } from './TimingSection'

function Basics({ draft, update, issues }: FormProps) {
  return (
    <SectionFor of="basics" issues={issues}>
      <div className={styles.pair}>
        <Text label="Name" value={draft.name} onChange={(name) => update({ name })} path="/name" />
        <Text label="Description" value={draft.description} onChange={(description) => update({ description })} path="/description" />
      </div>
      <UnderlyingPicker value={draft.underlying} onChange={(underlying, underlyingKind) => update({ underlying, underlyingKind })} />
    </SectionFor>
  )
}

export function BuilderForm({ sectionIds = 'builder', ...props }: FormProps & { sectionIds?: string }) {
  const { draft, update, issues } = props
  const names = draft.parameters.map((each) => each.name).filter((name) => name !== '')
  const parameters = names.join('\n')
  const fields = useMemo(
    () => ({ issues, parameters: parameters === '' ? [] : parameters.split('\n'), sectionIds }),
    [issues, parameters, sectionIds],
  )
  return (
    <FieldContext value={fields}>
      <div className={styles.form}>
        <Basics {...props} />
        <TimingSection {...props} />
        <EntrySection {...props} />
        <LegRows draft={draft} update={update} issues={issues} />
        <OverallSection {...props} />
        <FiltersSection {...props} />
        <ParametersSection {...props} />
        <ExecutionSection {...props} />
      </div>
    </FieldContext>
  )
}

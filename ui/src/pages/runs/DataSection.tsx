import type { ReactNode } from 'react'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import { type ChoiceShown, DataChoiceField } from './DataFields'
import type { CandleForm } from './dataChoice'
import { type DataGroup, OTHER_DAYS, otherDaysNote, sideOf } from './dataGroups'
import { SetupSection } from './SetupSection'
import { SETUP_TITLES, setupId } from './setupSections'

interface PickProps {
  choice: ChoiceShown
  otherDays: boolean
  onChange: (change: Partial<CandleForm>) => void
  name?: string
  aside?: ReactNode
}

export function DataPick({ choice, otherDays, onChange, name, aside }: PickProps) {
  const side = sideOf(choice.data)
  return (
    <>
      <DataChoiceField choice={choice} onChange={onChange} name={name} />
      {choice.fills && side && (
        <>
          <label>
            <input type="checkbox" checked={otherDays} onChange={(event) => onChange({ otherDays: event.target.checked })} />
            {OTHER_DAYS[side]}
          </label>
          <p className={styles.note}>{otherDaysNote(side, otherDays)}</p>
        </>
      )}
      {aside}
    </>
  )
}

export function DataSection(props: PickProps) {
  return (
    <SetupSection title={SETUP_TITLES.data} id={setupId('data')}>
      <DataPick {...props} />
    </SetupSection>
  )
}

interface GroupsProps {
  groups: readonly DataGroup[]
  sectioned: boolean
  seconds: ReactNode
  minutes: ReactNode
}

export function DataGroups({ groups, sectioned, seconds, minutes }: GroupsProps) {
  return (
    <>
      {groups.map((group) => {
        const body = group.side === 'seconds' ? seconds : minutes
        if (sectioned) {
          return (
            <SetupSection key={group.side} title={group.title} id={setupId(group.side)}>
              {body}
            </SetupSection>
          )
        }
        return (
          <div key={group.side} role="group" aria-label={group.title} className={layout.field}>
            <p className={layout.legend} aria-hidden="true">
              {group.title}
            </p>
            {body}
          </div>
        )
      })}
    </>
  )
}

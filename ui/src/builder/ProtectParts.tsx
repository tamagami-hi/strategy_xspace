import { type ReactNode, useId } from 'react'
import styles from '../styles/builder.module.css'
import trail from '../styles/trail.module.css'
import { Choose } from './fields'
import { PROTECT_MODES, type ProtectMode, type TrailField, type TrailProblem } from './trail'

export function Unit({ unit, children }: { unit: string; children: ReactNode }) {
  return (
    <span className={trail.amount}>
      {children}
      <span className={trail.unit}>{unit}</span>
    </span>
  )
}

export function isWrong(problems: readonly TrailProblem[], field: TrailField) {
  return problems.some((each) => each.fields.includes(field))
}

interface GroupProps {
  title: string
  choice: string
  mode: ProtectMode
  onMode: (mode: ProtectMode) => void
  path: string
  problems: readonly TrailProblem[]
  says: string | null
  children: ReactNode
}

export function ProtectGroup({ title, choice, mode, onMode, path, problems, says, children }: GroupProps) {
  const id = useId()
  return (
    <div role="group" aria-labelledby={id} className={trail.group}>
      <p id={id} className={trail.title}>
        {title}
      </p>
      <div className={styles.row}>
        <Choose label={choice} value={mode} options={PROTECT_MODES} onChange={onMode} path={path} wrong={isWrong(problems, 'mode')} />
      </div>
      {children}
      {says !== null && <p className={trail.says}>{says}</p>}
      {problems.length > 0 && (
        <ul className={styles.issues} aria-label={`${title}: problems`}>
          {problems.map((each) => (
            <li key={each.message}>{each.message}</li>
          ))}
        </ul>
      )}
    </div>
  )
}

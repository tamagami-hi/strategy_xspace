import { useState } from 'react'
import styles from '../styles/builder.module.css'
import { Numeric } from './fields'
import { overallTrailSentence } from './plainTrail'
import { Amount, ProtectGroup, isWrong } from './ProtectParts'
import {
  type ProtectMode,
  type TrailField,
  type TrailProblem,
  hasLock,
  hasSteps,
  overallMode,
  overallModePatch,
  overallProblems,
} from './trail'
import type { FormProps } from './TimingSection'

const MTM = '₹ of MTM'
const RISK = '/overall_risk'

type AmountKey = 'overallTrailX' | 'overallTrailY' | 'overallLockAt' | 'overallLockProfit' | 'overallTrailEvery' | 'overallTrailBy'
type Field = readonly [key: AmountKey, label: string, path: string, field: TrailField]

const STEPS: readonly Field[] = [
  ['overallTrailX', "Each time the strategy's MTM rises by", `${RISK}/trailing/x_paise`, 'x'],
  ['overallTrailY', 'move the overall stop up by', `${RISK}/trailing/y_paise`, 'y'],
]

const LOCK: readonly Field[] = [
  ['overallLockAt', 'Once the strategy is in profit by', `${RISK}/lock_and_trail/lock_at_paise`, 'at'],
  ['overallLockProfit', 'set the stop to keep', `${RISK}/lock_and_trail/lock_profit_paise`, 'profit'],
  ['overallTrailEvery', 'then for every further', `${RISK}/lock_and_trail/trail_every_paise`, 'every'],
  ['overallTrailBy', 'keep more', `${RISK}/lock_and_trail/trail_by_paise`, 'by'],
]

interface AmountsProps extends Pick<FormProps, 'draft' | 'update'> {
  fields: readonly Field[]
  problems: readonly TrailProblem[]
}

function Amounts({ fields, draft, update, problems }: AmountsProps) {
  return (
    <div className={styles.row}>
      {fields.map(([key, label, path, field]) => (
        <Amount key={key}>
          <Numeric
            label={label}
            unit={MTM}
            value={draft[key]}
            onChange={(value) => update({ [key]: value })}
            path={path}
            wrong={isWrong(problems, field)}
          />
        </Amount>
      ))}
    </div>
  )
}

export function OverallProtect({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  const [chosen, setChosen] = useState<ProtectMode | null>(null)
  const mode = chosen ?? overallMode(draft)
  const problems = overallProblems(draft, mode)
  const choose = (next: ProtectMode) => {
    setChosen(next)
    update(overallModePatch(next))
  }
  return (
    <ProtectGroup
      title="Protect the strategy's profit"
      choice="Move the overall stop as the strategy profits"
      mode={mode}
      onMode={choose}
      path={`${RISK}/trailing`}
      problems={problems}
      says={overallTrailSentence(draft, mode)}
    >
      {mode !== 'none' && <p className={styles.note}>In ₹ of MTM (the whole strategy), not per unit.</p>}
      {hasSteps(mode) && <Amounts fields={STEPS} draft={draft} update={update} problems={problems} />}
      {hasLock(mode) && <Amounts fields={LOCK} draft={draft} update={update} problems={problems} />}
    </ProtectGroup>
  )
}

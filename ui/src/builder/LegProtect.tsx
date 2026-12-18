import { useState } from 'react'
import styles from '../styles/builder.module.css'
import type { LegDraft } from './draft'
import { Choose, Numeric } from './fields'
import { type StepKind, stepKinds } from './levelRules'
import { legTrailSentence } from './plainTrail'
import { Amount, ProtectGroup, isWrong } from './ProtectParts'
import { type ProtectMode, type TrailProblem, hasLock, hasSteps, legMode, legModePatch, legProblems } from './trail'

const UNIT_ORDER: readonly StepKind[] = ['points', 'pct', 'underlying']
const UNIT_WORDS: Record<StepKind, string> = { points: '₹ a unit', pct: '% of entry', underlying: 'underlying points' }
const PER_UNIT = '₹ a unit'

function unitsOf(draft: LegDraft) {
  const kinds = stepKinds(draft.stopKind)
  return UNIT_ORDER.filter((kind) => kinds.includes(kind)).map((kind) => [kind, UNIT_WORDS[kind]] as const)
}

interface PartProps {
  draft: LegDraft
  change: (patch: Partial<LegDraft>) => void
  path: string
  problems: readonly TrailProblem[]
}

function Steps({ draft, change, path, problems }: PartProps) {
  const at = `${path}/trailing`
  const xKind = draft.trailXKind === 'none' ? draft.trailYKind : draft.trailXKind
  return (
    <>
      <div className={styles.row}>
        <Choose
          label="Steps measured in"
          value={xKind}
          options={unitsOf(draft)}
          onChange={(kind) => change({ trailXKind: kind, trailYKind: kind })}
          path={`${at}/x/type`}
        />
        <Amount>
          <Numeric
            label={`Each time the ${xKind === 'underlying' ? 'underlying' : 'premium'} moves in my favour by`}
            unit={UNIT_WORDS[xKind]}
            value={draft.trailX}
            onChange={(trailX) => change({ trailX })}
            path={`${at}/x`}
            wrong={isWrong(problems, 'x')}
          />
        </Amount>
        <Amount>
          <Numeric
            label="move the stop closer by"
            unit={UNIT_WORDS[draft.trailYKind]}
            value={draft.trailY}
            onChange={(trailY) => change({ trailY })}
            path={`${at}/y`}
            wrong={isWrong(problems, 'y')}
          />
        </Amount>
      </div>
      {xKind !== draft.trailYKind && (
        <p className={styles.note}>
          As stored, the units differ: the premium's move is in {UNIT_WORDS[xKind]} and the stop's in {UNIT_WORDS[draft.trailYKind]}. Choosing
          a unit sets both.
        </p>
      )}
    </>
  )
}

function Lock({ draft, change, path, problems }: PartProps) {
  const at = `${path}/lock_and_trail`
  return (
    <div className={styles.row}>
      <Amount>
        <Numeric
          label="Once the premium is in my favour by"
          unit={PER_UNIT}
          value={draft.lockAt}
          onChange={(lockAt) => change({ lockAt })}
          path={`${at}/lock_at_paise`}
          wrong={isWrong(problems, 'at')}
        />
      </Amount>
      <Amount>
        <Numeric
          label="set the stop to keep"
          unit={PER_UNIT}
          value={draft.lockProfit}
          onChange={(lockProfit) => change({ lockProfit })}
          path={`${at}/lock_profit_paise`}
          wrong={isWrong(problems, 'profit')}
        />
      </Amount>
      <Amount>
        <Numeric
          label="then for every further"
          unit={PER_UNIT}
          value={draft.trailEvery}
          onChange={(trailEvery) => change({ trailEvery })}
          path={`${at}/trail_every_paise`}
          wrong={isWrong(problems, 'every')}
        />
      </Amount>
      <Amount>
        <Numeric
          label="keep more"
          unit={PER_UNIT}
          value={draft.trailBy}
          onChange={(trailBy) => change({ trailBy })}
          path={`${at}/trail_by_paise`}
          wrong={isWrong(problems, 'by')}
        />
      </Amount>
    </div>
  )
}

function Delay({ draft, change, path, problems }: PartProps) {
  return (
    <>
      <div className={styles.row}>
        <Amount>
          <Numeric
            label="Start only after"
            unit="from entry"
            value={draft.timedAfter}
            onChange={(timedAfter) => change({ timedAfter })}
            path={`${path}/timed_trailing`}
            wrong={isWrong(problems, 'after')}
          />
        </Amount>
      </div>
      <p className={styles.note}>A whole number and s, m or h, such as 90s, 5m or 2h; empty starts at entry.</p>
    </>
  )
}

export function LegProtect({ draft, change, path }: Omit<PartProps, 'problems'>) {
  const [chosen, setChosen] = useState<ProtectMode | null>(null)
  const mode = chosen ?? legMode(draft)
  const problems = legProblems(draft, mode)
  const parts = { draft, change, path, problems }
  const choose = (next: ProtectMode) => {
    setChosen(next)
    change(legModePatch(draft, next))
  }
  return (
    <ProtectGroup
      title="Protect profit"
      choice="Move the stop as the leg profits"
      mode={mode}
      onMode={choose}
      path={`${path}/trailing`}
      problems={problems}
      says={legTrailSentence(draft, mode)}
    >
      {hasSteps(mode) && <Steps {...parts} />}
      {hasLock(mode) && <Lock {...parts} />}
      {mode !== 'none' && <Delay {...parts} />}
    </ProtectGroup>
  )
}

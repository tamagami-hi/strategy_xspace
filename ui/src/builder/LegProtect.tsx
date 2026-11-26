import { useState } from 'react'
import styles from '../styles/builder.module.css'
import type { LegDraft, TrailKind } from './draft'
import { Choose, Numeric, Text } from './fields'
import { legTrailSentence } from './plainTrail'
import { ProtectGroup, Unit, isWrong } from './ProtectParts'
import { type ProtectMode, type TrailProblem, hasLock, hasSteps, legMode, legModePatch, legProblems } from './trail'

type StepKind = Exclude<TrailKind, 'none'>

const UNITS: readonly (readonly [StepKind, string])[] = [
  ['points', '₹ a unit'],
  ['pct', '% of entry'],
]

const UNIT_WORDS: Record<StepKind, string> = { points: '₹ a unit', pct: '% of entry' }
const PER_UNIT = '₹ a unit'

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
          options={UNITS}
          onChange={(kind) => change({ trailXKind: kind, trailYKind: kind })}
          path={`${at}/x/type`}
        />
        <Unit unit={UNIT_WORDS[xKind]}>
          <Numeric
            label="Each time the premium moves in my favour by"
            value={draft.trailX}
            onChange={(trailX) => change({ trailX })}
            path={`${at}/x`}
            wrong={isWrong(problems, 'x')}
          />
        </Unit>
        <Unit unit={UNIT_WORDS[draft.trailYKind]}>
          <Numeric
            label="move the stop closer by"
            value={draft.trailY}
            onChange={(trailY) => change({ trailY })}
            path={`${at}/y`}
            wrong={isWrong(problems, 'y')}
          />
        </Unit>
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
      <Unit unit={PER_UNIT}>
        <Numeric
          label="Once the premium is in my favour by"
          value={draft.lockAt}
          onChange={(lockAt) => change({ lockAt })}
          path={`${at}/lock_at_paise`}
          wrong={isWrong(problems, 'at')}
        />
      </Unit>
      <Unit unit={PER_UNIT}>
        <Numeric
          label="set the stop to keep"
          value={draft.lockProfit}
          onChange={(lockProfit) => change({ lockProfit })}
          path={`${at}/lock_profit_paise`}
          wrong={isWrong(problems, 'profit')}
        />
      </Unit>
      <Unit unit={PER_UNIT}>
        <Numeric
          label="then for every further"
          value={draft.trailEvery}
          onChange={(trailEvery) => change({ trailEvery })}
          path={`${at}/trail_every_paise`}
          wrong={isWrong(problems, 'every')}
        />
      </Unit>
      <Unit unit={PER_UNIT}>
        <Numeric
          label="keep more"
          value={draft.trailBy}
          onChange={(trailBy) => change({ trailBy })}
          path={`${at}/trail_by_paise`}
          wrong={isWrong(problems, 'by')}
        />
      </Unit>
    </div>
  )
}

function Delay({ draft, change, path, problems }: PartProps) {
  return (
    <>
      <div className={styles.row}>
        <Unit unit="from entry">
          <Text
            label="Start only after"
            figure
            value={draft.timedAfter}
            onChange={(timedAfter) => change({ timedAfter })}
            path={`${path}/timed_trailing`}
            wrong={isWrong(problems, 'after')}
          />
        </Unit>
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

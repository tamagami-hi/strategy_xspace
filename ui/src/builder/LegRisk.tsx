import styles from '../styles/builder.module.css'
import type { LegDraft, LevelKind } from './draft'
import { CheckOn, Choose, Numeric, Text } from './fields'

const LEVELS = [
  ['none', 'none'],
  ['pct', '% of entry'],
  ['points', '₹ points'],
  ['premium', '₹ premium level'],
  ['expr', 'an expression at entry'],
] as const

const TRAILS = [
  ['none', 'none'],
  ['pct', '% of entry'],
  ['points', '₹ points'],
] as const

const STEPS = [
  ['pct', '% of entry'],
  ['points', '₹ points'],
] as const

interface RiskProps {
  draft: LegDraft
  change: (patch: Partial<LegDraft>) => void
  path: string
}

function LevelValue({
  label,
  kind,
  value,
  onChange,
  path,
}: {
  label: string
  kind: LevelKind
  value: string
  onChange: (value: string) => void
  path: string
}) {
  if (kind === 'none') {
    return null
  }
  return kind === 'expr' ? (
    <Text label={label} value={value} onChange={onChange} path={path} />
  ) : (
    <Numeric label={label} value={value} onChange={onChange} path={path} />
  )
}

function Trailing({ draft, change, path }: RiskProps) {
  return (
    <div className={styles.row}>
      <Choose label="Trailing" value={draft.trailXKind} options={TRAILS} onChange={(trailXKind) => change({ trailXKind })} />
      {draft.trailXKind !== 'none' && (
        <>
          <Numeric label="For every move of" value={draft.trailX} onChange={(trailX) => change({ trailX })} path={`${path}/trailing/x`} />
          <Choose label="Stop moves in" value={draft.trailYKind} options={STEPS} onChange={(trailYKind) => change({ trailYKind })} />
          <Numeric label="Stop moves by" value={draft.trailY} onChange={(trailY) => change({ trailY })} path={`${path}/trailing/y`} />
          <Text label="Trailing starts after" figure value={draft.timedAfter} onChange={(timedAfter) => change({ timedAfter })} path={`${path}/timed_trailing`} />
        </>
      )}
    </div>
  )
}

function Lock({ draft, change, path }: RiskProps) {
  const at = `${path}/lock_and_trail`
  return (
    <div className={styles.row}>
      <Numeric label="Lock at, ₹" value={draft.lockAt} onChange={(lockAt) => change({ lockAt })} path={`${at}/lock_at_paise`} />
      <Numeric label="Lock profit, ₹" value={draft.lockProfit} onChange={(lockProfit) => change({ lockProfit })} path={`${at}/lock_profit_paise`} />
      <Numeric label="Then every, ₹" value={draft.trailEvery} onChange={(trailEvery) => change({ trailEvery })} path={`${at}/trail_every_paise`} />
      <Numeric label="Trail by, ₹" value={draft.trailBy} onChange={(trailBy) => change({ trailBy })} path={`${at}/trail_by_paise`} />
    </div>
  )
}

export function LegRisk({ draft, change, path }: RiskProps) {
  return (
    <>
      <div className={styles.row}>
        <Choose label="Stop-loss" value={draft.stopKind} options={LEVELS} onChange={(stopKind) => change({ stopKind })} path={`${path}/stop_loss`} />
        <LevelValue label="Stop-loss value" kind={draft.stopKind} value={draft.stopValue} onChange={(stopValue) => change({ stopValue })} path={`${path}/stop_loss`} />
        <Choose label="Target" value={draft.targetKind} options={LEVELS} onChange={(targetKind) => change({ targetKind })} path={`${path}/target`} />
        <LevelValue label="Target value" kind={draft.targetKind} value={draft.targetValue} onChange={(targetValue) => change({ targetValue })} path={`${path}/target`} />
        <CheckOn
          label="Checked on"
          kind={draft.checkOn}
          timeframe={draft.checkTimeframe}
          onKind={(checkOn) => change({ checkOn })}
          onTimeframe={(checkTimeframe) => change({ checkTimeframe })}
          path={`${path}/check_on`}
        />
      </div>
      <Trailing draft={draft} change={change} path={path} />
      <Lock draft={draft} change={change} path={path} />
    </>
  )
}

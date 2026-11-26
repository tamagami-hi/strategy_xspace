import styles from '../styles/builder.module.css'
import type { LegDraft, LevelKind } from './draft'
import { CheckOn, Choose, Numeric, Text } from './fields'
import { LegProtect } from './LegProtect'

const LEVELS = [
  ['none', 'none'],
  ['pct', '% of entry'],
  ['points', '₹ points'],
  ['premium', '₹ premium level'],
  ['expr', 'an expression at entry'],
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
      <LegProtect draft={draft} change={change} path={path} />
    </>
  )
}

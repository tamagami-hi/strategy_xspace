import type { Problem } from '../api/types'
import styles from '../styles/builder.module.css'
import { type Draft, type LegDraft, leg } from './draft'
import { Choose, Section, Text } from './fields'

const LEVELS = [
  ['none', 'none'],
  ['pct', '% of entry'],
  ['points', '₹ points'],
] as const

const STRIKES = [
  ['ATM', 'ATM'],
  ['ITM', 'ITM n'],
  ['OTM', 'OTM n'],
  ['exact', 'exact strike'],
] as const

const MOMENTA = [
  ['none', 'none'],
  ['pct_up', '% up'],
  ['pct_down', '% down'],
  ['points_up', '₹ up'],
  ['points_down', '₹ down'],
] as const

function LegRow({
  draft,
  number,
  change,
  remove,
}: {
  draft: LegDraft
  number: number
  change: (patch: Partial<LegDraft>) => void
  remove: () => void
}) {
  return (
    <div role="group" aria-label={`Leg ${number}`} className={styles.leg}>
      <Choose label="Action" value={draft.action} options={[['sell', 'sell'], ['buy', 'buy']]} onChange={(action) => change({ action })} />
      <Choose label="Option" value={draft.side} options={[['CE', 'CE'], ['PE', 'PE']]} onChange={(side) => change({ side })} />
      <Text label="Lots" value={draft.lots} onChange={(lots) => change({ lots })} />
      <Choose label="Strike" value={draft.strike} options={STRIKES} onChange={(strike) => change({ strike })} />
      {(draft.strike === 'ITM' || draft.strike === 'OTM') && (
        <Text label="Strikes away" value={draft.steps} onChange={(steps) => change({ steps })} />
      )}
      {draft.strike === 'exact' && (
        <Text label="Strike, ₹" value={draft.strikeRupees} onChange={(strikeRupees) => change({ strikeRupees })} />
      )}
      <Choose label="Stop-loss" value={draft.stopKind} options={LEVELS} onChange={(stopKind) => change({ stopKind })} />
      {draft.stopKind !== 'none' && (
        <Text label="Stop-loss value" value={draft.stopValue} onChange={(stopValue) => change({ stopValue })} />
      )}
      <Choose label="Target" value={draft.targetKind} options={LEVELS} onChange={(targetKind) => change({ targetKind })} />
      {draft.targetKind !== 'none' && (
        <Text label="Target value" value={draft.targetValue} onChange={(targetValue) => change({ targetValue })} />
      )}
      <Choose label="Checked on" value={draft.checkOn} options={[['ltp', 'LTP'], ['touch', 'touch']]} onChange={(checkOn) => change({ checkOn })} />
      <Text label="Re-entries at cost" value={draft.reentries} onChange={(reentries) => change({ reentries })} />
      <Choose label="Momentum" value={draft.momentum} options={MOMENTA} onChange={(momentum) => change({ momentum })} />
      {draft.momentum !== 'none' && (
        <Text label="Momentum value" value={draft.momentumValue} onChange={(momentumValue) => change({ momentumValue })} />
      )}
      <button type="button" onClick={remove}>
        Remove leg {number}
      </button>
    </div>
  )
}

export function LegRows({
  draft,
  update,
  issues,
}: {
  draft: Draft
  update: (patch: Partial<Draft>) => void
  issues: Problem[]
}) {
  const change = (index: number) => (patch: Partial<LegDraft>) => {
    const legs = draft.legs.map((each, at) => (at === index ? { ...each, ...patch } : each))
    const waits = patch.momentum !== undefined && patch.momentum !== 'none'
    update(waits ? { legs, entry: 'between' } : { legs })
  }
  const add = () => update({ legs: [...draft.legs, leg(`leg_${draft.legs.length + 1}`, 'CE')] })
  return (
    <Section title="Legs" prefix="/legs" issues={issues}>
      {draft.legs.map((each, index) => (
        <LegRow
          key={index}
          draft={each}
          number={index + 1}
          change={change(index)}
          remove={() => update({ legs: draft.legs.filter((_, at) => at !== index) })}
        />
      ))}
      <button type="button" onClick={add}>
        Add a leg
      </button>
    </Section>
  )
}

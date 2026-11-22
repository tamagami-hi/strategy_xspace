import styles from '../styles/builder.module.css'
import { MoreOptions } from './Disclosure'
import { type Draft, straddle } from './draft'
import { ExitConditions } from './ExitConditions'
import { CheckOn, Choose, Numeric, SectionFor } from './fields'
import { HybridStop } from './HybridStop'
import { REENTRIES, REENTRY_ON } from './LegRow'
import type { FormProps } from './TimingSection'

const STOP_UNITS = [
  ['mtm', '₹ of MTM'],
  ['premium_pct', '% of combined premium'],
] as const

const TARGETS = [['none', 'none'], ...STOP_UNITS] as const

const BREAKEVEN = [
  ['none', 'none'],
  ['all_legs', 'every leg'],
  ['sl_legs_only', 'legs with a stop'],
] as const

const SQUARE_OFF = [
  ['partial', 'that leg'],
  ['complete', 'every leg'],
] as const

function StopAndTarget({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  const stopLabel = draft.overallStopKind === 'mtm' ? 'Overall stop-loss, ₹ of MTM loss' : 'Overall stop-loss, % of combined premium'
  const targetLabel = draft.overallTargetKind === 'mtm' ? 'Overall target, ₹ of MTM profit' : 'Overall target, % of combined premium'
  return (
    <div className={styles.row}>
      <Choose label="Overall stop-loss in" value={draft.overallStopKind} options={STOP_UNITS} onChange={(overallStopKind) => update({ overallStopKind })} />
      <Numeric label={stopLabel} value={draft.overallStop} onChange={(overallStop) => update({ overallStop })} path="/overall_risk/stop_loss" />
      <Choose label="Overall target" value={draft.overallTargetKind} options={TARGETS} onChange={(overallTargetKind) => update({ overallTargetKind })} />
      {draft.overallTargetKind !== 'none' && (
        <Numeric label={targetLabel} value={draft.overallTarget} onChange={(overallTarget) => update({ overallTarget })} path="/overall_risk/target" />
      )}
    </div>
  )
}

function TrailAndLock({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  const lock = '/overall_risk/lock_and_trail'
  return (
    <>
      <div className={styles.row}>
        <Numeric label="MTM trail: for every, ₹" value={draft.overallTrailX} onChange={(overallTrailX) => update({ overallTrailX })} path="/overall_risk/trailing/x_paise" />
        <Numeric label="MTM trail: stop moves by, ₹" value={draft.overallTrailY} onChange={(overallTrailY) => update({ overallTrailY })} path="/overall_risk/trailing/y_paise" />
      </div>
      <div className={styles.row}>
        <Numeric label="MTM lock at, ₹" value={draft.overallLockAt} onChange={(overallLockAt) => update({ overallLockAt })} path={`${lock}/lock_at_paise`} />
        <Numeric label="MTM lock profit, ₹" value={draft.overallLockProfit} onChange={(overallLockProfit) => update({ overallLockProfit })} path={`${lock}/lock_profit_paise`} />
        <Numeric label="MTM then every, ₹" value={draft.overallTrailEvery} onChange={(overallTrailEvery) => update({ overallTrailEvery })} path={`${lock}/trail_every_paise`} />
        <Numeric label="MTM trail by, ₹" value={draft.overallTrailBy} onChange={(overallTrailBy) => update({ overallTrailBy })} path={`${lock}/trail_by_paise`} />
      </div>
    </>
  )
}

function Limits({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  return (
    <div className={styles.row}>
      <Numeric label="Daily max loss, ₹" value={draft.dailyMaxLoss} onChange={(dailyMaxLoss) => update({ dailyMaxLoss })} path="/overall_risk/daily_limits/max_loss_paise" />
      <Numeric label="Daily max profit, ₹" value={draft.dailyMaxProfit} onChange={(dailyMaxProfit) => update({ dailyMaxProfit })} path="/overall_risk/daily_limits/max_profit_paise" />
      <CheckOn
        label="MTM checked on"
        kind={draft.overallCheckOn}
        timeframe={draft.overallCheckTimeframe}
        onKind={(overallCheckOn) => update({ overallCheckOn })}
        onTimeframe={(overallCheckTimeframe) => update({ overallCheckTimeframe })}
        path="/overall_risk/check_on"
      />
    </div>
  )
}

function Reentry({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  return (
    <div className={styles.row}>
      <Choose
        label="Overall re-entry"
        value={draft.overallReentryKind}
        options={[['none', 'none'], ...REENTRIES]}
        onChange={(overallReentryKind) => update({ overallReentryKind })}
        path="/overall_reentry/type"
      />
      {draft.overallReentryKind !== 'none' && (
        <>
          <Choose label="Overall re-enters after" value={draft.overallReentryOn} options={REENTRY_ON} onChange={(overallReentryOn) => update({ overallReentryOn })} />
          <Numeric label="Overall re-entries" value={draft.overallReentries} onChange={(overallReentries) => update({ overallReentries })} path="/overall_reentry/max_count" />
        </>
      )}
    </div>
  )
}

const MORE_FIELDS: readonly (keyof Draft)[] = [
  'overallTrailX',
  'overallTrailY',
  'overallLockAt',
  'overallLockProfit',
  'overallTrailEvery',
  'overallTrailBy',
  'hybridMode',
  'dailyMaxLoss',
  'dailyMaxProfit',
  'overallCheckOn',
  'overallReentryKind',
  'squareOff',
  'trailToBreakeven',
]

function moreSet(draft: Draft) {
  const start = straddle()
  return MORE_FIELDS.some((field) => draft[field] !== start[field])
}

export function OverallSection({ draft, update, issues }: FormProps) {
  return (
    <SectionFor of="exits" issues={issues}>
      <StopAndTarget draft={draft} update={update} />
      <ExitConditions draft={draft} update={update} />
      <MoreOptions holds="trailing, the hybrid stop, daily limits, re-entry, square-off" isSet={moreSet(draft)}>
        <TrailAndLock draft={draft} update={update} />
        <HybridStop draft={draft} update={update} />
        <Limits draft={draft} update={update} />
        <Reentry draft={draft} update={update} />
        <div className={styles.row}>
          <Choose label="A leg's stop or target squares off" value={draft.squareOff} options={SQUARE_OFF} onChange={(squareOff) => update({ squareOff })} />
          <Choose label="Trail to breakeven" value={draft.trailToBreakeven} options={BREAKEVEN} onChange={(trailToBreakeven) => update({ trailToBreakeven })} />
        </div>
      </MoreOptions>
    </SectionFor>
  )
}

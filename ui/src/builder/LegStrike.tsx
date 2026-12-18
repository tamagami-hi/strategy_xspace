import styles from '../styles/builder.module.css'
import type { FloorKind, LegDraft, StrikeKind } from './draft'
import { Choose, Numeric, Text } from './fields'

const STRIKES: readonly (readonly [StrikeKind, string])[] = [
  ['ATM', 'ATM'],
  ['offset', 'ATM ± n'],
  ['ITM', 'ITM n'],
  ['OTM', 'OTM n'],
  ['premium_range', 'premium range'],
  ['closest_premium', 'closest premium'],
  ['premium_gte', 'premium ≥'],
  ['premium_lte', 'premium ≤'],
  ['straddle_width', 'straddle width'],
  ['closest_delta', 'closest delta'],
  ['delta_range', 'delta range'],
  ['exact', 'exact strike'],
]

const PICKED = ['chain', 'picked on the chain'] as const

const FLOORS: readonly (readonly [FloorKind, string])[] = [
  ['none', 'None'],
  ['rupees', '₹'],
]

const DIRECTIONS = [
  ['up', 'up'],
  ['down', 'down'],
] as const

interface StrikeProps {
  draft: LegDraft
  change: (patch: Partial<LegDraft>) => void
  path: string
}

function Picked({ draft, change, path }: StrikeProps) {
  return (
    <>
      {draft.chainMode === 'offset' ? (
        <Numeric label="Strikes from ATM" value={draft.offset} onChange={(offset) => change({ offset })} path={`${path}/steps`} />
      ) : (
        <Numeric label="Strike, ₹" value={draft.strikeRupees} onChange={(strikeRupees) => change({ strikeRupees })} path={`${path}/strike_paise`} />
      )}
      <p className={styles.note}>Picked at {draft.pickedOn.replace('T', ' ')}</p>
    </>
  )
}

function Premium({ draft, change, path }: StrikeProps) {
  return draft.strike === 'premium_range' ? (
    <>
      <Numeric label="Premium from, ₹" value={draft.premiumFrom} onChange={(premiumFrom) => change({ premiumFrom })} path={`${path}/lower_paise`} />
      <Numeric label="Premium to, ₹" value={draft.premiumTo} onChange={(premiumTo) => change({ premiumTo })} path={`${path}/upper_paise`} />
    </>
  ) : (
    <>
      <Numeric label="Premium, ₹" value={draft.premiumRupees} onChange={(premiumRupees) => change({ premiumRupees })} path={path} />
      {draft.strike === 'closest_premium' && (
        <Numeric
          label="Allowed difference, ₹ (optional)"
          value={draft.premiumDeviation}
          onChange={(premiumDeviation) => change({ premiumDeviation })}
          path={`${path}/max_deviation_paise`}
        />
      )}
    </>
  )
}

function Rule(props: StrikeProps) {
  const { draft, change, path } = props
  switch (draft.strike) {
    case 'ITM':
    case 'OTM':
      return <Text label="Strikes away" figure value={draft.steps} onChange={(steps) => change({ steps })} path={`${path}/selection`} />
    case 'offset':
      return <Text label="Strikes from ATM" figure value={draft.offset} onChange={(offset) => change({ offset })} path={`${path}/selection`} />
    case 'premium_range':
    case 'closest_premium':
    case 'premium_gte':
    case 'premium_lte':
      return <Premium {...props} />
    case 'straddle_width':
      return (
        <>
          <Numeric label="Width multiplier" value={draft.widthMultiplier} onChange={(widthMultiplier) => change({ widthMultiplier })} path={`${path}/multiplier`} />
          <Choose label="Direction" value={draft.widthDirection} options={DIRECTIONS} onChange={(widthDirection) => change({ widthDirection })} />
        </>
      )
    case 'closest_delta':
      return <Numeric label="Delta" value={draft.delta} onChange={(delta) => change({ delta })} path={`${path}/target`} />
    case 'delta_range':
      return (
        <>
          <Numeric label="Delta from" value={draft.deltaFrom} onChange={(deltaFrom) => change({ deltaFrom })} path={`${path}/lower`} />
          <Numeric label="Delta to" value={draft.deltaTo} onChange={(deltaTo) => change({ deltaTo })} path={`${path}/upper`} />
        </>
      )
    case 'exact':
      return <Numeric label="Strike, ₹" value={draft.strikeRupees} onChange={(strikeRupees) => change({ strikeRupees })} path={`${path}/strike_paise`} />
    case 'chain':
      return <Picked {...props} />
    default:
      return null
  }
}

export function LegStrike({ draft, change, path }: StrikeProps) {
  const strikes = draft.strike === 'chain' ? [...STRIKES, PICKED] : STRIKES
  return (
    <>
      <Choose label="Strike" value={draft.strike} options={strikes} onChange={(strike) => change({ strike })} path={path} />
      <Rule draft={draft} change={change} path={path} />
      <Choose label="Minimum premium" value={draft.floorKind} options={FLOORS} onChange={(floorKind) => change({ floorKind })} />
      {draft.floorKind === 'rupees' && (
        <Numeric
          label="Minimum premium, ₹"
          value={draft.floorRupees}
          onChange={(floorRupees) => change({ floorRupees })}
          path={`${path}/min_premium_paise`}
        />
      )}
    </>
  )
}

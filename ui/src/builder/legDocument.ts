import type { CheckKind, LegDraft, LevelKind, StrikeKind, TrailKind } from './draft'
import { isBlank, numberOr, paiseOr, spanOr } from './values'

export function checkOf(kind: CheckKind, timeframe: string) {
  return kind === 'candle_close' ? { type: kind, timeframe } : { type: kind }
}

export function lockOf(lockAt: string, lockProfit: string, trailEvery: string, trailBy: string) {
  if (isBlank(lockAt, lockProfit, trailEvery, trailBy)) {
    return null
  }
  return {
    lock_at_paise: paiseOr(lockAt),
    lock_profit_paise: paiseOr(lockProfit),
    trail_every_paise: paiseOr(trailEvery),
    trail_by_paise: paiseOr(trailBy),
  }
}

function level(kind: LevelKind, value: string) {
  switch (kind) {
    case 'pct':
      return { type: 'pct', value: numberOr(value) }
    case 'points':
      return { type: 'points', value_paise: paiseOr(value) }
    case 'premium':
      return { type: 'premium', level_paise: paiseOr(value) }
    case 'expr':
      return { type: 'expr_at_entry', expr: value, as: 'points' }
    case 'underlying':
      return { type: 'underlying', value_paise: paiseOr(value) }
    case 'delta':
      return { type: 'delta', value: numberOr(value) }
    default:
      return null
  }
}

function step(kind: TrailKind, value: string) {
  if (kind === 'pct') {
    return { type: 'pct', value: numberOr(value) }
  }
  return { type: kind === 'underlying' ? 'underlying' : 'points', value_paise: paiseOr(value) }
}

function trailingOf(draft: LegDraft) {
  if (draft.trailXKind === 'none') {
    return null
  }
  return { x: step(draft.trailXKind, draft.trailX), y: step(draft.trailYKind, draft.trailY) }
}

function timedOf(draft: LegDraft) {
  const locks = !isBlank(draft.lockAt, draft.lockProfit, draft.trailEvery, draft.trailBy)
  const moves = draft.trailXKind !== 'none' || locks
  return moves && !isBlank(draft.timedAfter) ? { start_after: spanOr(draft.timedAfter) } : null
}

function offsetSelection(draft: LegDraft) {
  const text = draft.offset.trim()
  const steps = Number(text)
  if (text === '' || !Number.isInteger(steps)) {
    return text
  }
  if (steps === 0) {
    return 'ATM'
  }
  const kind = steps > 0 === (draft.side === 'CE') ? 'OTM' : 'ITM'
  return `${kind}${Math.abs(steps)}`
}

function chainRule(draft: LegDraft) {
  const picked = { picked_on: draft.pickedOn }
  return draft.chainMode === 'offset'
    ? { type: 'chain_pick', mode: 'offset', steps: numberOr(draft.offset), ...picked }
    : { type: 'chain_pick', mode: 'exact', strike_paise: paiseOr(draft.strikeRupees), ...picked }
}

const STRIKE_RULES: Record<StrikeKind, (draft: LegDraft) => object> = {
  ATM: () => ({ type: 'strike_type', selection: 'ATM' }),
  ITM: (draft) => ({ type: 'strike_type', selection: `ITM${draft.steps.trim()}` }),
  OTM: (draft) => ({ type: 'strike_type', selection: `OTM${draft.steps.trim()}` }),
  offset: (draft) => ({ type: 'strike_type', selection: offsetSelection(draft) }),
  premium_range: (draft) => ({
    type: 'premium_range',
    lower_paise: paiseOr(draft.premiumFrom),
    upper_paise: paiseOr(draft.premiumTo),
  }),
  closest_premium: (draft) => ({
    type: 'closest_premium',
    target_paise: paiseOr(draft.premiumRupees),
    ...(draft.premiumDeviation.trim() === '' ? {} : { max_deviation_paise: paiseOr(draft.premiumDeviation) }),
  }),
  premium_gte: (draft) => ({ type: 'premium_gte', threshold_paise: paiseOr(draft.premiumRupees) }),
  premium_lte: (draft) => ({ type: 'premium_lte', threshold_paise: paiseOr(draft.premiumRupees) }),
  straddle_width: (draft) => ({
    type: 'straddle_width',
    multiplier: numberOr(draft.widthMultiplier),
    direction: draft.widthDirection,
  }),
  closest_delta: (draft) => ({ type: 'closest_delta', target: numberOr(draft.delta) }),
  delta_range: (draft) => ({ type: 'delta_range', lower: numberOr(draft.deltaFrom), upper: numberOr(draft.deltaTo) }),
  exact: (draft) => ({ type: 'exact_strike', strike_paise: paiseOr(draft.strikeRupees) }),
  chain: chainRule,
}

function floorOf(draft: LegDraft) {
  return draft.floorKind === 'rupees' ? { min_premium_paise: paiseOr(draft.floorRupees) ?? '' } : {}
}

function instrumentOf(draft: LegDraft) {
  if (draft.instrument === 'future') {
    return { type: 'future', slot: draft.slot }
  }
  return draft.instrument === 'equity' ? { type: 'equity' } : { type: 'option', side: draft.side }
}

function momentumOf(draft: LegDraft) {
  if (draft.momentum === 'none') {
    return null
  }
  const points = draft.momentum.startsWith('points')
  return { type: draft.momentum, value: points ? paiseOr(draft.momentumValue) : numberOr(draft.momentumValue) }
}

function reentryOf(draft: LegDraft) {
  if (draft.reentryKind === 'none') {
    return null
  }
  return { on: draft.reentryOn, type: draft.reentryKind, max_count: numberOr(draft.reentries) }
}

export function legOf(draft: LegDraft) {
  return {
    id: draft.id,
    instrument: instrumentOf(draft),
    action: draft.action,
    lots: numberOr(draft.lots),
    strike: draft.instrument === 'option' ? { ...STRIKE_RULES[draft.strike](draft), ...floorOf(draft) } : null,
    risk: {
      stop_loss: level(draft.stopKind, draft.stopValue),
      target: level(draft.targetKind, draft.targetValue),
      trailing: trailingOf(draft),
      timed_trailing: timedOf(draft),
      lock_and_trail: lockOf(draft.lockAt, draft.lockProfit, draft.trailEvery, draft.trailBy),
      check_on: checkOf(draft.checkOn, draft.checkTimeframe),
    },
    reentry: reentryOf(draft),
    momentum: momentumOf(draft),
    on_stop_loss: { open_lazy: draft.onStopLazy },
    on_target: { open_lazy: draft.onTargetLazy },
  }
}

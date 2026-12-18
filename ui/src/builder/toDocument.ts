import { type BreakoutDraft, type Draft, type ParameterDraft, type SideDraft, WEEKDAYS } from './draft'
import { checkOf, legOf, lockOf } from './legDocument'
import { fractionOfPercent, isBlank, number, numberOr, paise, paiseOr, seconds, timeOr, words } from './values'

function datesOf(text: string) {
  const dates = [...new Set(words(text))].sort()
  return dates.length === 0 ? null : dates
}

function dteOf(draft: Draft) {
  if (draft.dteEvery) {
    return null
  }
  const typed = words(draft.dteMore).map(number)
  const chosen = new Set([...draft.dte, ...typed.filter((each) => typeof each === 'number')])
  const others = new Set(typed.filter((each) => typeof each === 'string'))
  return [...[...chosen].sort((left, right) => left - right), ...others]
}

function vixOf(draft: Draft) {
  if (draft.vixOp === 'off') {
    return null
  }
  return { op: draft.vixOp, value_x100: paise(draft.vixValue), at: draft.vixAt }
}

function regimesOf(draft: Draft) {
  const kept = Object.entries(draft.regimes).filter(([, labels]) => labels.length > 0)
  return kept.length === 0 ? null : Object.fromEntries(kept)
}

function strategyTypeOf(draft: Draft) {
  if (draft.holding === 'btst') {
    return { type: 'btst', exit_next_day_at: timeOr(draft.exitNextDayAt) }
  }
  if (draft.holding === 'positional') {
    return {
      type: 'positional',
      entry_dte: numberOr(draft.entryDte),
      exit_dte: numberOr(draft.exitDte),
      exit_at: timeOr(draft.exitAt),
    }
  }
  return { type: 'intraday' }
}

function sourceOf(breakout: BreakoutDraft) {
  if (breakout.source === 'future') {
    return { future: breakout.sourceSlot }
  }
  return breakout.source === 'leg' ? { leg: breakout.sourceLeg } : 'spot'
}

function bufferOf(breakout: BreakoutDraft) {
  if (breakout.bufferKind === 'none') {
    return null
  }
  return breakout.bufferKind === 'pct'
    ? { type: 'pct', value: numberOr(breakout.buffer) }
    : { type: 'points', value_paise: paiseOr(breakout.buffer) }
}

function breakoutOf(breakout: BreakoutDraft) {
  return {
    type: 'range_breakout',
    kind: breakout.kind,
    ...(breakout.kind === 'positional' ? { range_days: numberOr(breakout.rangeDays) } : {}),
    source: sourceOf(breakout),
    range_start: timeOr(breakout.start),
    range_end: timeOr(breakout.end),
    breakout: breakout.side,
    buffer: bufferOf(breakout),
    on_high: { open: breakout.onHigh },
    on_low: { open: breakout.onLow },
    stop_loss_at_range: breakout.stopAtRange ? 'opposite_end' : null,
    check_on: checkOf(breakout.checkOn, breakout.checkTimeframe),
  }
}

function sideOf(perSide: boolean) {
  return ({ expr, open, maxEntries, exits, stopKind, stop }: SideDraft) => {
    const ownStop = stopOf(stopKind, stop)
    return {
      expr,
      open,
      ...(perSide && !isBlank(maxEntries) ? { max_entries: numberOr(maxEntries) } : {}),
      ...(perSide && exits.length > 0 ? { exit_conditions: exits } : {}),
      ...(perSide && ownStop !== null ? { stop_loss: ownStop } : {}),
    }
  }
}

function sidesOf(draft: Draft) {
  const perSide = draft.books === 'per_side'
  return {
    type: 'condition_sides',
    max_entries: numberOr(draft.maxEntries),
    ...(perSide ? { books: draft.books } : {}),
    sides: draft.sides.map(sideOf(perSide)),
  }
}

function entryOf(draft: Draft) {
  switch (draft.entryKind) {
    case 'overall_momentum':
      return {
        type: 'overall_momentum',
        on: 'combined_premium',
        move: draft.overallMove,
        value_paise: paiseOr(draft.overallMoveRupees),
      }
    case 'range_breakout':
      return breakoutOf(draft.breakout)
    case 'condition':
      return { type: 'condition', expr: draft.expr, max_entries: numberOr(draft.maxEntries) }
    case 'condition_sides':
      return sidesOf(draft)
    default:
      return { type: 'at_time' }
  }
}

function stopOf(kind: Draft['overallStopKind'], text: string) {
  if (kind === 'none' || isBlank(text)) {
    return null
  }
  if (kind === 'premium_pct') {
    return { type: 'premium_pct', value: numberOr(text) }
  }
  const stop = paiseOr(text)
  return { type: 'mtm', value_paise: typeof stop === 'number' ? -stop : stop }
}

function overallTargetOf(draft: Draft) {
  if (draft.overallTargetKind === 'none') {
    return null
  }
  return draft.overallTargetKind === 'mtm'
    ? { type: 'mtm', value_paise: paiseOr(draft.overallTarget) }
    : { type: 'premium_pct', value: numberOr(draft.overallTarget) }
}

function hybridOf(draft: Draft) {
  const { hybridMode: mode, hybridTrail: trails } = draft
  if (mode === 'none') {
    return null
  }
  return {
    mode,
    activation_decay_percent: numberOr(draft.hybridActivation),
    base_sl: paiseOr(draft.hybridBase),
    hard_sl: paiseOr(draft.hybridHard),
    ...(mode === 'cut_loss' ? { scaling_factor: paiseOr(draft.hybridScaling) } : {}),
    trail_down_with_profit: trails,
    ...(trails ? { trail_distance_paise: paiseOr(draft.hybridTrailDistance) } : {}),
  }
}

function overallRiskOf(draft: Draft) {
  const { overallTrailX: x, overallTrailY: y, dailyMaxLoss: loss, dailyMaxProfit: profit } = draft
  return {
    stop_loss: stopOf(draft.overallStopKind, draft.overallStop),
    target: overallTargetOf(draft),
    trailing: isBlank(x, y) ? null : { x_paise: paiseOr(x), y_paise: paiseOr(y) },
    lock_and_trail: lockOf(draft.overallLockAt, draft.overallLockProfit, draft.overallTrailEvery, draft.overallTrailBy),
    daily_limits: isBlank(loss, profit) ? null : { max_loss_paise: paiseOr(loss), max_profit_paise: paiseOr(profit) },
    hybrid_stop_loss: hybridOf(draft),
    check_on: checkOf(draft.overallCheckOn, draft.overallCheckTimeframe),
  }
}

function overallReentryOf(draft: Draft) {
  if (draft.overallReentryKind === 'none') {
    return null
  }
  return { on: draft.overallReentryOn, type: draft.overallReentryKind, max_count: numberOr(draft.overallReentries) }
}

function sweepOf(each: ParameterDraft) {
  if (each.sweep === 'values') {
    return { values: words(each.values).map(number) }
  }
  return each.sweep === 'range' ? { from: number(each.from), to: number(each.to), step: number(each.step) } : null
}

function parametersOf(draft: Draft) {
  return Object.fromEntries(draft.parameters.map((each) => [each.name, { value: number(each.value), sweep: sweepOf(each) }]))
}

function underlyingOf(draft: Draft) {
  return draft.underlyingKind === 'stock'
    ? { type: 'stock', symbol: draft.underlying }
    : { type: 'index', name: draft.underlying }
}

function unfilledCancelOf({ unfilledCancel }: Draft) {
  return isBlank(unfilledCancel) ? {} : { unfilled_entry_cancel_seconds: numberOr(unfilledCancel) }
}

function oneAtATimeOf({ oneAtATime, onePick, oneMaxEntries }: Draft) {
  return oneAtATime ? { one_at_a_time: { pick: onePick, max_entries: numberOr(oneMaxEntries) } } : {}
}

function ruinLevelOf({ ruinLevel }: Draft) {
  const fraction = fractionOfPercent(ruinLevel)
  return fraction === null ? {} : { ruin_level: fraction }
}

export function toDocument(draft: Draft) {
  const entry = draft.entry === 'at' ? { at: timeOr(draft.at) } : { between: [timeOr(draft.from), timeOr(draft.to)] }
  return {
    schema_version: 1,
    name: draft.name,
    description: draft.description,
    kind: 'builder',
    underlying: underlyingOf(draft),
    session: { start: seconds(draft.sessionStart), end: seconds(draft.sessionEnd) },
    strategy_type: strategyTypeOf(draft),
    capital: { source: 'run' },
    selection_price: draft.selectionPrice,
    on_unresolved_leg: draft.onUnresolved,
    ...unfilledCancelOf(draft),
    parameters: parametersOf(draft),
    timing: {
      entry,
      exit_time: draft.holding === 'intraday' ? timeOr(draft.exitTime) : null,
      no_reentry_after: isBlank(draft.noReentryAfter) ? null : timeOr(draft.noReentryAfter),
      ...(draft.decideOnBars === 'none' ? {} : { decide_on_bars: draft.decideOnBars }),
    },
    filters: {
      dte: dteOf(draft),
      weekdays: draft.weekdays.length === WEEKDAYS.length ? null : WEEKDAYS.filter((day) => draft.weekdays.includes(day)),
      vix: vixOf(draft),
      regimes: regimesOf(draft),
      excluded_dates: datesOf(draft.excludedDates),
    },
    legs: draft.legs.map(legOf),
    lazy_legs: draft.lazyLegs.map(legOf),
    leg_settings: {
      square_off: draft.squareOff,
      trail_to_breakeven: draft.trailToBreakeven === 'none' ? null : { mode: draft.trailToBreakeven },
    },
    overall_risk: overallRiskOf(draft),
    overall_reentry: overallReentryOf(draft),
    entry: entryOf(draft),
    exit_conditions: draft.exits,
    slippage: { pct_of_premium: numberOr(draft.slippage) },
    ...ruinLevelOf(draft),
    ...(draft.dteBasis === 'session' ? { dte_basis: 'session' } : {}),
    ...oneAtATimeOf(draft),
  }
}

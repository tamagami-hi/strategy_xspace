import type { DecisionBars } from './decisionBars'

export { bound, boundName, notDates, number, paise, seconds } from './values'
export { toDocument } from './toDocument'

export type Weekday = 'mon' | 'tue' | 'wed' | 'thu' | 'fri'
export const WEEKDAYS: Weekday[] = ['mon', 'tue', 'wed', 'thu', 'fri']
export const DTES = [0, 1, 2, 3, 4, 5, 6]

export type LevelKind = 'none' | 'pct' | 'points' | 'premium' | 'expr' | 'underlying' | 'delta'
export type StrikeKind =
  | 'ATM'
  | 'ITM'
  | 'OTM'
  | 'offset'
  | 'premium_range'
  | 'closest_premium'
  | 'premium_gte'
  | 'premium_lte'
  | 'straddle_width'
  | 'closest_delta'
  | 'delta_range'
  | 'exact'
  | 'chain'
export type MomentumKind = 'none' | 'pct_up' | 'pct_down' | 'points_up' | 'points_down'
export type LegInstrument = 'option' | 'future' | 'equity'
export type FutureSlot = 'current' | 'mid' | 'far'
export type CheckKind = 'ltp' | 'touch' | 'candle_close'
export type TrailKind = 'none' | 'pct' | 'points' | 'underlying'
export type FloorKind = 'none' | 'rupees'
export type ReentryKind = 're_asap' | 're_asap_reverse' | 're_cost' | 're_cost_reverse' | 're_momentum' | 're_momentum_reverse'
export type ReentryOn = 'stop_loss' | 'target' | 'both'
export type Holding = 'intraday' | 'btst' | 'positional'
export type EntryKind = 'at_time' | 'momentum' | 'overall_momentum' | 'range_breakout' | 'condition' | 'condition_sides'
export type OverallKind = 'mtm' | 'premium_pct'
export type Books = 'shared' | 'per_side'

export interface LegDraft {
  id: string
  action: 'sell' | 'buy'
  instrument: LegInstrument
  side: 'CE' | 'PE'
  slot: FutureSlot
  lots: string
  strike: StrikeKind
  steps: string
  offset: string
  strikeRupees: string
  premiumRupees: string
  premiumDeviation: string
  premiumFrom: string
  premiumTo: string
  widthMultiplier: string
  widthDirection: 'up' | 'down'
  delta: string
  deltaFrom: string
  deltaTo: string
  chainMode: 'offset' | 'exact'
  pickedOn: string
  floorKind: FloorKind
  floorRupees: string
  stopKind: LevelKind
  stopValue: string
  targetKind: LevelKind
  targetValue: string
  trailXKind: TrailKind
  trailX: string
  trailYKind: Exclude<TrailKind, 'none'>
  trailY: string
  timedAfter: string
  lockAt: string
  lockProfit: string
  trailEvery: string
  trailBy: string
  checkOn: CheckKind
  checkTimeframe: string
  reentries: string
  reentryKind: 'none' | ReentryKind
  reentryOn: ReentryOn
  momentum: MomentumKind
  momentumValue: string
  onStopLazy: string[]
  onTargetLazy: string[]
}

export interface BreakoutDraft {
  kind: Holding
  rangeDays: string
  source: 'spot' | 'future' | 'leg'
  sourceSlot: FutureSlot
  sourceLeg: string
  start: string
  end: string
  side: 'high' | 'low' | 'either'
  bufferKind: 'none' | 'points' | 'pct'
  buffer: string
  onHigh: string[]
  onLow: string[]
  stopAtRange: boolean
  checkOn: CheckKind
  checkTimeframe: string
}

export interface SideDraft {
  id: string
  expr: string
  open: string[]
  maxEntries: string
  exits: ExitDraft[]
  stopKind: 'none' | OverallKind
  stop: string
}

export interface ExitDraft {
  expr: string
  exit: string
}

export interface ParameterDraft {
  name: string
  value: string
  sweep: 'none' | 'values' | 'range'
  values: string
  from: string
  to: string
  step: string
}

export interface Draft {
  name: string
  description: string
  underlying: string
  underlyingKind: 'index' | 'stock'
  sessionStart: string
  sessionEnd: string
  holding: Holding
  exitNextDayAt: string
  entryDte: string
  exitDte: string
  exitAt: string
  entry: 'at' | 'between'
  at: string
  from: string
  to: string
  exitTime: string
  noReentryAfter: string
  decideOnBars: DecisionBars
  dte: number[]
  dteEvery: boolean
  dteMore: string
  dteBasis: 'calendar' | 'session'
  weekdays: Weekday[]
  vixOp: 'off' | 'above' | 'below'
  vixValue: string
  vixAt: 'entry' | 'day_open'
  regimes: Record<string, string[]>
  excludedDates: string
  entryKind: EntryKind
  overallMove: 'points_up' | 'points_down'
  overallMoveRupees: string
  breakout: BreakoutDraft
  expr: string
  maxEntries: string
  books: Books
  sides: SideDraft[]
  exits: ExitDraft[]
  legs: LegDraft[]
  lazyLegs: LegDraft[]
  overallStopKind: 'none' | OverallKind
  overallStop: string
  overallTargetKind: 'none' | OverallKind
  overallTarget: string
  overallTrailX: string
  overallTrailY: string
  overallLockAt: string
  overallLockProfit: string
  overallTrailEvery: string
  overallTrailBy: string
  dailyMaxLoss: string
  dailyMaxProfit: string
  overallCheckOn: CheckKind
  overallCheckTimeframe: string
  overallReentryKind: 'none' | ReentryKind
  overallReentryOn: ReentryOn
  overallReentries: string
  trailToBreakeven: 'none' | 'all_legs' | 'sl_legs_only'
  parameters: ParameterDraft[]
  hybridMode: 'none' | 'protect_profit' | 'cut_loss'
  hybridActivation: string
  hybridBase: string
  hybridHard: string
  hybridScaling: string
  hybridTrail: boolean
  hybridTrailDistance: string
  slippage: string
  ruinLevel: string
  selectionPrice: 'ltp' | 'mid'
  onUnresolved: 'skip_day' | 'skip_leg'
  unfilledCancel: string
  squareOff: 'partial' | 'complete'
  oneAtATime: boolean
  onePick: 'highest_premium'
  oneMaxEntries: string
}

export function leg(id: string, side: 'CE' | 'PE'): LegDraft {
  return {
    id,
    action: 'sell',
    instrument: 'option',
    side,
    slot: 'current',
    lots: '1',
    strike: 'ATM',
    steps: '1',
    offset: '0',
    strikeRupees: '',
    premiumRupees: '',
    premiumDeviation: '',
    premiumFrom: '',
    premiumTo: '',
    widthMultiplier: '',
    widthDirection: 'up',
    delta: '',
    deltaFrom: '',
    deltaTo: '',
    chainMode: 'offset',
    pickedOn: '',
    floorKind: 'none',
    floorRupees: '',
    stopKind: 'pct',
    stopValue: '25',
    targetKind: 'none',
    targetValue: '',
    trailXKind: 'none',
    trailX: '',
    trailYKind: 'pct',
    trailY: '',
    timedAfter: '',
    lockAt: '',
    lockProfit: '',
    trailEvery: '',
    trailBy: '',
    checkOn: 'ltp',
    checkTimeframe: '1m',
    reentries: '',
    reentryKind: 'none',
    reentryOn: 'stop_loss',
    momentum: 'none',
    momentumValue: '',
    onStopLazy: [],
    onTargetLazy: [],
  }
}

export function parameter(): ParameterDraft {
  return { name: '', value: '', sweep: 'none', values: '', from: '', to: '', step: '' }
}

function noBreakout(): BreakoutDraft {
  return {
    kind: 'intraday',
    rangeDays: '',
    source: 'spot',
    sourceSlot: 'current',
    sourceLeg: '',
    start: '',
    end: '',
    side: 'either',
    bufferKind: 'none',
    buffer: '',
    onHigh: [],
    onLow: [],
    stopAtRange: false,
    checkOn: 'ltp',
    checkTimeframe: '1m',
  }
}

export function straddle(): Draft {
  return {
    name: 'NIFTY 09:20 short straddle',
    description: '',
    underlying: 'NIFTY',
    underlyingKind: 'index',
    sessionStart: '09:15:00',
    sessionEnd: '15:30:00',
    holding: 'intraday',
    exitNextDayAt: '',
    entryDte: '',
    exitDte: '',
    exitAt: '',
    entry: 'at',
    at: '09:20:00',
    from: '09:20:00',
    to: '09:30:00',
    exitTime: '15:15:00',
    noReentryAfter: '',
    decideOnBars: 'none',
    dte: [...DTES],
    dteEvery: false,
    dteMore: '',
    dteBasis: 'calendar',
    weekdays: [...WEEKDAYS],
    vixOp: 'off',
    vixValue: '',
    vixAt: 'entry',
    regimes: {},
    excludedDates: '',
    entryKind: 'at_time',
    overallMove: 'points_down',
    overallMoveRupees: '',
    breakout: noBreakout(),
    expr: '',
    maxEntries: '',
    books: 'shared',
    sides: [],
    exits: [],
    legs: [leg('ce_short', 'CE'), leg('pe_short', 'PE')],
    lazyLegs: [],
    overallStopKind: 'mtm',
    overallStop: '6000',
    overallTargetKind: 'none',
    overallTarget: '',
    overallTrailX: '',
    overallTrailY: '',
    overallLockAt: '',
    overallLockProfit: '',
    overallTrailEvery: '',
    overallTrailBy: '',
    dailyMaxLoss: '',
    dailyMaxProfit: '',
    overallCheckOn: 'ltp',
    overallCheckTimeframe: '1m',
    overallReentryKind: 'none',
    overallReentryOn: 'stop_loss',
    overallReentries: '',
    trailToBreakeven: 'none',
    parameters: [],
    hybridMode: 'none',
    hybridActivation: '',
    hybridBase: '',
    hybridHard: '',
    hybridScaling: '',
    hybridTrail: false,
    hybridTrailDistance: '',
    slippage: '',
    ruinLevel: '',
    selectionPrice: 'ltp',
    onUnresolved: 'skip_day',
    unfilledCancel: '',
    oneAtATime: false,
    onePick: 'highest_premium',
    oneMaxEntries: '',
    squareOff: 'partial',
  }
}

export function blank(): Draft {
  return { ...straddle(), name: '', underlying: '' }
}

export function waits(draft: Draft) {
  return draft.entryKind !== 'at_time'
}

export function nextLegId(draft: Draft, prefix: string) {
  const taken = new Set([...draft.legs, ...draft.lazyLegs].map((each) => each.id))
  const first = draft.legs.length + draft.lazyLegs.length + 1
  const free = Array.from({ length: taken.size + 1 }, (_, index) => `${prefix}_${first + index}`)
  return free.find((id) => !taken.has(id)) ?? `${prefix}_${first}`
}

export function nextSideId(sides: readonly SideDraft[]) {
  const taken = new Set(sides.map((each) => each.id))
  const free = Array.from({ length: taken.size + 1 }, (_, index) => `side-${index + 1}`)
  return free.find((id) => !taken.has(id)) ?? `side-${taken.size + 1}`
}

export function withoutLeg(draft: Draft, id: string): Partial<Draft> {
  const unlinked = (each: LegDraft) => ({
    ...each,
    onStopLazy: each.onStopLazy.filter((link) => link !== id),
    onTargetLazy: each.onTargetLazy.filter((link) => link !== id),
  })
  const { breakout } = draft
  return {
    legs: draft.legs.filter((each) => each.id !== id).map(unlinked),
    lazyLegs: draft.lazyLegs.filter((each) => each.id !== id).map(unlinked),
    breakout: {
      ...breakout,
      onHigh: breakout.onHigh.filter((link) => link !== id),
      onLow: breakout.onLow.filter((link) => link !== id),
      sourceLeg: breakout.sourceLeg === id ? '' : breakout.sourceLeg,
    },
    sides: draft.sides.map((side) => ({ ...side, open: side.open.filter((link) => link !== id) })),
  }
}

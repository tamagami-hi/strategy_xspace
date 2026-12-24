import type { LevelStepRow, ReplayFill } from '../../api/types/replay'
import { type LevelBook, defOf, stepsOf } from '../levelBook'

const PAISE_PER_RUPEE = 100
const RATIO_PLACES = 100

export interface BoxEdge {
  from: number
  to: number
  price: number
}

export interface BoxExit {
  ts: number
  decision: number | null
  reason: string
}

export interface PositionBox {
  key: string
  leg: number | null
  short: boolean
  qty: number
  entry: number
  from: number
  to: number
  open: boolean
  stops: BoxEdge[]
  targets: BoxEdge[]
  best: BoxEdge[]
  exit: BoxExit | null
  steps: number
  initialStop: number | null
}

export type Reading =
  | { kind: 'ratio'; ratio: number; risk: number; reward: number }
  | { kind: 'no_risk'; kept: number }
  | { kind: 'no_target' }
  | { kind: 'no_stop' }

export interface RiskReward {
  atEntry: Reading
  now: Reading
}

function rupees(paise: number) {
  return paise / PAISE_PER_RUPEE
}

function inForce(steps: readonly LevelStepRow[], ts: number): number | null {
  const last = steps.findLast((step) => step.ts <= ts)
  return last?.value ?? null
}

export function edgesOf(steps: readonly LevelStepRow[], from: number, to: number): BoxEdge[] {
  const starts = [from, ...steps.filter((step) => step.ts > from && step.ts <= to).map((step) => step.ts)]
  return starts.flatMap((start, at) => {
    const value = inForce(steps, start)
    const end = starts[at + 1] ?? to
    return value === null ? [] : [{ from: start, to: end, price: rupees(value) }]
  })
}

export function bestEdges(seconds: readonly number[], values: readonly (number | null)[], from: number, to: number, base: number): BoxEdge[] {
  const highs: { ts: number; value: number }[] = []
  for (let at = 0; at < seconds.length && seconds[at] <= to; at += 1) {
    const value = values[at]
    if (seconds[at] >= from && value !== null && value !== undefined && value > (highs.at(-1)?.value ?? base)) {
      highs.push({ ts: seconds[at], value })
    }
  }
  return highs.map((high, at) => ({ from: high.ts, to: highs[at + 1]?.ts ?? to, price: rupees(high.value) }))
}

function exitOf(fill: ReplayFill | undefined): BoxExit | null {
  return fill === undefined ? null : { ts: fill.ts, decision: fill.decision_ts ?? null, reason: fill.reason }
}

interface Held {
  entry: ReplayFill
  exit: ReplayFill | undefined
}

function heldBy(fills: readonly ReplayFill[]): Held[] {
  const legs = [...new Set(fills.map((fill) => fill.leg))]
  return legs.flatMap((leg) => {
    const own = fills.filter((fill) => fill.leg === leg).toSorted((left, right) => left.ts - right.ts)
    return own.flatMap((entry, at) => (at % 2 === 0 ? [{ entry, exit: own.at(at + 1) }] : []))
  })
}

export function legBoxes(fills: readonly ReplayFill[], book: LevelBook, position: number): PositionBox[] {
  return heldBy(fills).map(({ entry, exit }) => {
    const { leg } = entry
    const to = exit?.ts ?? position
    const stops = edgesOf(stepsOf(book, `leg:${leg}:stop`), entry.ts, to)
    return {
      key: `leg:${leg}:${entry.ts}`,
      leg,
      short: entry.side === 'sell',
      qty: entry.qty,
      entry: rupees(entry.price_paise),
      from: entry.ts,
      to,
      open: exit === undefined,
      stops,
      targets: edgesOf(stepsOf(book, `leg:${leg}:target`), entry.ts, to),
      best: [],
      exit: exitOf(exit),
      steps: Math.max(0, stops.length - 1),
      initialStop: stops[0]?.price ?? null,
    }
  })
}

interface Cycle {
  base: number
  from: number
  ended: number | null
  exit: ReplayFill | undefined
}

function lastExit(held: readonly Held[], after: number, before: number): ReplayFill | undefined {
  const own = held.filter(({ entry }) => entry.ts >= after && entry.ts < before)
  const exits = own.flatMap(({ exit }) => (exit === undefined ? [] : [exit]))
  return exits.length < own.length ? undefined : exits.toSorted((left, right) => left.ts - right.ts).at(-1)
}

function ruledCycles(bases: readonly LevelStepRow[], fills: readonly ReplayFill[]): Cycle[] {
  const held = heldBy(fills)
  return bases.flatMap((base, at) => {
    if (base.value === null) {
      return []
    }
    const next = bases.at(at + 1)
    const after = bases.slice(0, at).findLast((step) => step.value === null)?.ts ?? Number.NEGATIVE_INFINITY
    const exit = next?.value === null ? lastExit(held, after, next.ts) : undefined
    return [{ base: base.value, from: base.ts, ended: next?.ts ?? null, exit }]
  })
}

function tradedCycles(fills: readonly ReplayFill[]): Cycle[] {
  const held = new Set<number>()
  const cycles: Cycle[] = []
  let from = 0
  for (const fill of fills.toSorted((left, right) => left.ts - right.ts)) {
    if (held.size === 0) {
      from = fill.ts
    }
    if (!held.delete(fill.leg)) {
      held.add(fill.leg)
    } else if (held.size === 0) {
      cycles.push({ base: 0, from, ended: fill.ts, exit: fill })
    }
  }
  return held.size === 0 ? cycles : [...cycles, { base: 0, from, ended: null, exit: undefined }]
}

export function bookBoxes(fills: readonly ReplayFill[], book: LevelBook, position: number): PositionBox[] {
  const bases = stepsOf(book, 'book:base')
  const ruled = bases.length > 0 || defOf(book, 'book:base') !== undefined
  const [stopSteps, targetSteps] = [stepsOf(book, 'book:stop'), stepsOf(book, 'book:target')]
  const mtm = book.lines['book:mtm'] ?? []
  return (ruled ? ruledCycles(bases, fills) : tradedCycles(fills)).map(({ base, from, ended, exit }) => {
    const to = ended ?? position
    const stops = edgesOf(stopSteps, from, to)
    return {
      key: `book:${from}`,
      leg: null,
      short: false,
      qty: 1,
      entry: rupees(base),
      from,
      to,
      open: ended === null,
      stops,
      targets: edgesOf(targetSteps, from, to),
      best: bestEdges(book.seconds, mtm, from, Math.min(to, position), base),
      exit: exitOf(exit),
      steps: Math.max(0, stops.length - 1),
      initialStop: stops[0]?.price ?? null,
    }
  })
}

function priceAt(edges: readonly BoxEdge[], ts: number): number | null {
  return edges.findLast((edge) => edge.from <= ts && ts <= edge.to)?.price ?? null
}

function reading(box: PositionBox, stop: number | null, target: number | null): Reading {
  if (stop === null) {
    return { kind: 'no_stop' }
  }
  const risk = box.short ? stop - box.entry : box.entry - stop
  if (risk <= 0) {
    return { kind: 'no_risk', kept: -risk }
  }
  if (target === null) {
    return { kind: 'no_target' }
  }
  const reward = box.short ? box.entry - target : target - box.entry
  return { kind: 'ratio', ratio: Math.round((reward / risk) * RATIO_PLACES) / RATIO_PLACES, risk, reward }
}

export function riskReward(box: PositionBox, ts: number): RiskReward {
  const now = Math.min(ts, box.to)
  return {
    atEntry: reading(box, priceAt(box.stops, box.from), priceAt(box.targets, box.from)),
    now: reading(box, priceAt(box.stops, now), priceAt(box.targets, now)),
  }
}

export function distances(box: PositionBox, ts: number, price: number) {
  const now = Math.min(ts, box.to)
  const stop = priceAt(box.stops, now)
  const target = priceAt(box.targets, now)
  return {
    toTarget: target === null ? null : Math.abs(price - target),
    toStop: stop === null ? null : Math.abs(stop - price),
  }
}

const MONEY = new Intl.NumberFormat('en-IN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })

export function levelWords(box: PositionBox, ts: number): string {
  const now = Math.min(ts, box.to)
  const stop = priceAt(box.stops, now)
  const target = priceAt(box.targets, now)
  const read = riskReward(box, ts)
  const stopText = stop === null ? 'no stop' : `stop ₹${MONEY.format(stop)}`
  const targetText = target === null ? 'no target' : `target ₹${MONEY.format(target)}`
  const ratio = read.now.kind === 'ratio' ? boxReading(box, read.now) : null
  const told = ratio === null && read.now.kind === 'no_risk' ? boxReading(box, read.now) : ratio
  return [stopText, targetText, told].filter((part) => part !== null).join(', ')
}

function unitOf(box: PositionBox) {
  return box.leg === null ? 'of MTM' : 'a unit'
}

export function boxReading(box: PositionBox, read: Reading): string {
  return readingText(read, unitOf(box))
}

export function readingText(read: Reading, unit = 'a unit'): string {
  switch (read.kind) {
    case 'ratio':
      return `R:R ${read.ratio.toFixed(2)}`
    case 'no_risk':
      return `no risk left: the stop keeps ₹${MONEY.format(read.kept)} ${unit}`
    case 'no_target':
      return 'no target'
    case 'no_stop':
      return 'no stop'
  }
}

function unitAndQty(price: number, qty: number) {
  return `₹${MONEY.format(price)} a unit, ₹${MONEY.format(price * qty)} for ${qty}`
}

export function boxLines(box: PositionBox, ts: number, price: number | null): string[] {
  const now = Math.min(ts, box.to)
  const stop = priceAt(box.stops, now)
  const target = priceAt(box.targets, now)
  const read = riskReward(box, ts)
  const book = box.leg === null
  const money = (value: number) => (book ? `₹${MONEY.format(value)} ${unitOf(box)}` : unitAndQty(value, box.qty))
  const trailed = box.steps > 0 && box.initialStop !== null ? `, trailed ${box.steps} step${box.steps === 1 ? '' : 's'} from ₹${MONEY.format(box.initialStop)}` : ''
  const away = price === null || book ? null : distances(box, ts, price)
  const lines = [
    book ? 'The book, on Strategy MTM' : `Leg ${(box.leg ?? 0) + 1}, ${box.short ? 'sold' : 'bought'} ${box.qty}`,
    book ? `base ₹${MONEY.format(box.entry)}` : `entry ₹${MONEY.format(box.entry)}`,
    stop === null ? 'no stop' : `stop ${money(stop)}${trailed}`,
    target === null ? 'no target' : `target ${money(target)}`,
    `${boxReading(box, read.atEntry)} at entry, ${boxReading(box, read.now)} now`,
  ]
  const best = priceAt(box.best, now)
  if (best !== null) {
    lines.splice(4, 0, `best ${money(best)} so far`)
  }
  if (away !== null && (away.toTarget !== null || away.toStop !== null)) {
    const parts = [
      away.toTarget === null ? null : `₹${MONEY.format(away.toTarget)} to the target`,
      away.toStop === null ? null : `₹${MONEY.format(away.toStop)} to the stop`,
    ]
    lines.push(parts.filter((part) => part !== null).join(', '))
  }
  if (box.exit !== null) {
    lines.push(`closed with ${box.exit.reason.replaceAll('_', ' ')}`)
  }
  return lines
}

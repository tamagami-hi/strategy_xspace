import type { LevelStepRow, ReplayFill } from '../../api/types/replay'
import { type LevelBook, stepsOf } from '../levelBook'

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

export function legBoxes(fills: readonly ReplayFill[], book: LevelBook, position: number): PositionBox[] {
  const legs = [...new Set(fills.map((fill) => fill.leg))]
  return legs.flatMap((leg) => {
    const own = fills.filter((fill) => fill.leg === leg).toSorted((left, right) => left.ts - right.ts)
    const stops = stepsOf(book, `leg:${leg}:stop`)
    const targets = stepsOf(book, `leg:${leg}:target`)
    const boxes: PositionBox[] = []
    for (let at = 0; at < own.length; at += 2) {
      const entry = own[at]
      const exit = own[at + 1]
      const to = exit?.ts ?? position
      const stopEdges = edgesOf(stops, entry.ts, to)
      boxes.push({
        key: `leg:${leg}:${entry.ts}`,
        leg,
        short: entry.side === 'sell',
        qty: entry.qty,
        entry: rupees(entry.price_paise),
        from: entry.ts,
        to,
        open: exit === undefined,
        stops: stopEdges,
        targets: edgesOf(targets, entry.ts, to),
        best: [],
        exit: exitOf(exit),
        steps: Math.max(0, stopEdges.length - 1),
        initialStop: stopEdges[0]?.price ?? null,
      })
    }
    return boxes
  })
}

export function bookBoxes(fills: readonly ReplayFill[], book: LevelBook, position: number): PositionBox[] {
  const bases = stepsOf(book, 'book:base')
  const [stopSteps, targetSteps] = [stepsOf(book, 'book:stop'), stepsOf(book, 'book:target')]
  const mtm = book.lines['book:mtm'] ?? []
  return bases.flatMap((base, at) => {
    if (base.value === null) {
      return []
    }
    const ending = bases.find((step, after) => after > at && step.value === null)
    const to = ending?.ts ?? position
    const exit = ending === undefined ? undefined : fills.findLast((fill) => fill.ts <= to + 1_000 && fill.ts >= base.ts)
    const stops = edgesOf(stopSteps, base.ts, to)
    return [
      {
        key: `book:${base.ts}`,
        leg: null,
        short: false,
        qty: 1,
        entry: rupees(base.value),
        from: base.ts,
        to,
        open: ending === undefined,
        stops,
        targets: edgesOf(targetSteps, base.ts, to),
        best: bestEdges(book.seconds, mtm, base.ts, Math.min(to, position), base.value),
        exit: exitOf(exit),
        steps: Math.max(0, stops.length - 1),
        initialStop: stops[0]?.price ?? null,
      },
    ]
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
  const ratio = read.now.kind === 'ratio' ? readingText(read.now) : null
  const told = ratio === null && read.now.kind === 'no_risk' ? readingText(read.now) : ratio
  return [stopText, targetText, told].filter((part) => part !== null).join(', ')
}

export function readingText(read: Reading): string {
  switch (read.kind) {
    case 'ratio':
      return `R:R ${read.ratio.toFixed(2)}`
    case 'no_risk':
      return `no risk left: the stop keeps ₹${MONEY.format(read.kept)} a unit`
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
  const money = (value: number) => (book ? `₹${MONEY.format(value)} of MTM` : unitAndQty(value, box.qty))
  const trailed = box.steps > 0 && box.initialStop !== null ? `, trailed ${box.steps} step${box.steps === 1 ? '' : 's'} from ₹${MONEY.format(box.initialStop)}` : ''
  const away = price === null || book ? null : distances(box, ts, price)
  const lines = [
    book ? 'The book, on Strategy MTM' : `Leg ${(box.leg ?? 0) + 1}, ${box.short ? 'sold' : 'bought'} ${box.qty}`,
    book ? `base ₹${MONEY.format(box.entry)}` : `entry ₹${MONEY.format(box.entry)}`,
    stop === null ? 'no stop' : `stop ${money(stop)}${trailed}`,
    target === null ? 'no target' : `target ${money(target)}`,
    `${readingText(read.atEntry)} at entry, ${readingText(read.now)} now`,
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

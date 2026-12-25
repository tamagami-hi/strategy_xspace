import type { ClosedTrade, ReplayEvent, ReplayFill, ReplayGapEvent } from '../api/types/replay'
import { readableDetail } from '../format/detail'
import { eventName } from '../format/events'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'
import { reasonName } from '../format/reasons'
import { shortName } from './instrumentLabel'
import type { InstrumentsOf } from './instrumentsOf'

export const KINDS = [
  ['trade', 'Trades'],
  ['strategy', 'Strategy'],
  ['data', 'Data'],
  ['order', 'Orders'],
] as const

export type Kind = (typeof KINDS)[number][0]
export type Mood = 'buy' | 'sell' | 'alert' | 'plain'

export interface Happening {
  key: string
  ts: number
  kind: Kind
  mood: Mood
  title: string
  detail: string
  pnl: number | null | undefined
}

const ENTRIES: readonly string[] = ['entry', 're_entry']
const SENTENCES: Record<string, string> = {
  adjustment: 'A stop or target opened a lazy leg',
  breakout: 'The range broke',
  chain_unread: 'The option chain is not read: rules on it wait',
  decisions_held: 'A source read is over 5 s old: decisions wait',
  decisions_held_to_close: 'Decisions waited until the close',
  decisions_resumed: 'A fresh frame: decisions go on',
  entry_delayed: 'Entry later than its time',
  exit_awaits_price: 'A level on the underlying was reached where the leg had no price: it closes at its next price',
  floor_wait_ended: "A leg's wait for its minimum premium ended unopened",
  lazy_armed: 'A lazy leg is armed',
  level_unknown: 'A stop or target level is not known',
  lot_disagreement: 'Two lot sizes disagree',
  no_risk_free_rate: 'No repo rate for the Greeks',
  overall_reentry_armed: 'The whole strategy waits to enter again',
  overall_risk_resumed: 'The overall stops judge again',
  overall_risk_suspended: 'A leg has no price: the overall stops wait',
  priced_at_last_trade: 'No later price in the data before the close: the exit takes the last one',
  range_unknown: "The range's earlier days are not known",
  seen_price_unknown: 'The price at the decision was not seen',
  skip_day: 'The strategy stays out today',
  spot_unknown: "The underlying's own price is not known: rules on it wait",
  square_off: 'Squared off',
  trail_to_breakeven: 'The stop moved to the entry price',
  under_min_premium: 'A leg is priced under its minimum premium: it waits',
  unresolved_leg: 'A leg could not be chosen',
  volume_unknown: 'The traded volume is not known: rules on it wait',
}
const ALERTS: readonly string[] = [
  'decisions_held',
  'entry_missed',
  'entry_unfilled',
  'exit_awaits_price',
  'holding_unclosed',
  'level_unknown',
  'order_lapsed',
  'order_refused',
  'overall_risk_suspended',
  'seen_price_unknown',
  'skip_day',
  'skip_filter',
  'unfilled_at_close',
  'unresolved_leg',
  'warning',
]

function parsed(detail: string): unknown {
  try {
    return JSON.parse(detail)
  } catch {
    return detail
  }
}

function legText(leg: number | null) {
  return leg === null ? null : `Leg ${leg + 1}`
}

function joined(parts: readonly (string | null)[]) {
  return parts.filter((part) => part !== null && part !== '').join(', ')
}

function closedBy(fill: ReplayFill, closed: readonly ClosedTrade[]) {
  return closed.find((trade) => trade.leg === fill.leg && trade.key === fill.key && trade.exit_ts === fill.ts)
}

function ofFill(fill: ReplayFill, closed: readonly ClosedTrade[], instruments: InstrumentsOf): Happening {
  const { ts, leg, side, qty, price_paise: price, reason, key: id } = fill
  const entry = ENTRIES.includes(reason)
  const verb = side === 'buy' ? (entry ? 'Bought' : 'Bought back') : entry ? 'Sold' : 'Sold out'
  return {
    key: `fill ${ts} ${leg} ${id} ${side}`,
    ts,
    kind: 'trade',
    mood: side,
    title: `${verb} ${qty} ${shortName(instruments.get(id))} at ${formatRupees(price)}`,
    detail: joined([legText(leg), reasonName(reason)]),
    pnl: entry ? undefined : closedBy(fill, closed)?.pnl_paise,
  }
}

function ofEvent({ ts, kind, leg, key: id, detail }: ReplayEvent, at: number, instruments: InstrumentsOf): Happening {
  const instrument = id === null ? null : shortName(instruments.get(id))
  return {
    key: `event ${ts} ${kind} ${leg} ${id} ${at}`,
    ts,
    kind: kind === 'order' ? 'order' : 'strategy',
    mood: ALERTS.includes(kind) ? 'alert' : 'plain',
    title: SENTENCES[kind] ?? eventName(kind),
    detail: joined([legText(leg), instrument, readableDetail(parsed(detail))]),
    pnl: undefined,
  }
}

function ofGap({ from_ts: ts, to_ts: to }: ReplayGapEvent): Happening {
  return { key: `gap ${ts}`, ts, kind: 'data', mood: 'alert', title: 'No data captured', detail: `until ${istSeconds(to)}`, pnl: undefined }
}

export function happenings(
  fills: readonly ReplayFill[],
  events: readonly ReplayEvent[],
  gaps: readonly ReplayGapEvent[],
  closed: readonly ClosedTrade[],
  instruments: InstrumentsOf,
): Happening[] {
  const all = [
    ...gaps.map(ofGap),
    ...events.map((event, at) => ofEvent(event, at, instruments)),
    ...fills.map((fill) => ofFill(fill, closed, instruments)),
  ]
  return all.toSorted((left, right) => right.ts - left.ts)
}

export function byMinute(rows: readonly Happening[]): [string, Happening[]][] {
  const minutes = new Map<string, Happening[]>()
  for (const row of rows) {
    const minute = istSeconds(row.ts).slice(0, 5)
    minutes.set(minute, [...(minutes.get(minute) ?? []), row])
  }
  return [...minutes]
}

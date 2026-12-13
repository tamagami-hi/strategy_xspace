import type { Metric } from '../api/types'
import type { Cause, PlanGap, Unknowns } from '../api/types/unknowns'
import { counted } from './counts'
import { UNDEFINED_FOR } from './undefinedFor'

export const NOT_DEFINED = 'not defined for this sample'

const PARTS: Record<string, string> = {
  stt: 'STT',
  stt_on_exercise: 'STT on exercise',
  exchange_txn: 'exchange charges',
  sebi_fee: 'SEBI fee',
  stamp_duty: 'stamp duty',
  ipft: 'IPFT',
  clearing: 'clearing',
  brokerage: 'brokerage',
  gst: 'GST',
  exit_price: 'exit price',
  gross_pnl: 'gross P&L',
  measured_slippage: 'measured slippage',
}

const KINDS: Record<string, string> = {
  index_option: 'index options',
  index_future: 'index futures',
  stock_future: 'stock futures',
  stock_option: 'stock options',
  equity: 'equity',
  equity_intraday: 'intraday equity',
  equity_delivery: 'delivery equity',
}

const ENGINE: Record<string, string> = {
  run_ended_without_exit: 'the run ended with the position open',
  no_expiry_session: 'no session on its expiry day',
  no_session_price: 'no price for a held position at the close',
  missing_session: 'a session missing while a position was held',
  no_settlement_spot: 'no spot to settle the expiry at',
  unfilled_at_close: 'an exit unfilled by the close with no price seen',
}

const EXIT = 'exit_price'
const GROSS = 'gross_pnl'
const SLIPPAGE = 'measured_slippage'

const CELLS: Record<string, (part: string) => boolean> = {
  net: (part) => part !== SLIPPAGE,
  gross: (part) => part === EXIT || part === GROSS,
  charges: (part) => part !== SLIPPAGE && part !== GROSS,
  slippage: (part) => part === EXIT || part === SLIPPAGE,
  exit: (part) => part === EXIT,
}

function spaced(key: string) {
  return key.replaceAll('_', ' ')
}

export function partName(part: string) {
  return PARTS[part] ?? spaced(part)
}

function capitalised(text: string) {
  return text.charAt(0).toUpperCase() + text.slice(1)
}

function between(cause: Cause) {
  return cause.first_day === cause.last_day
    ? `on ${cause.first_day}`
    : `from ${cause.first_day} to ${cause.last_day}`
}

function reach(cause: Cause) {
  if (cause.fills !== undefined) {
    const days = cause.days === 1 ? `on ${cause.first_day}` : `over ${cause.days} days, ${cause.first_day} to ${cause.last_day}`
    return `${counted(cause.fills, 'fills')} ${days}`
  }
  if (cause.part === EXIT) {
    return `${counted(cause.trades, 'trades')} entered ${between(cause)}`
  }
  const range = cause.days === 1 ? ` (${cause.first_day})` : `, ${cause.first_day} to ${cause.last_day}`
  return `${counted(cause.days, 'days')}${range}`
}

export function kindName(kind: string) {
  return KINDS[kind] ?? spaced(kind)
}

function gapText(gap: PlanGap) {
  const kind = kindName(gap.instrument_kind)
  return gap.from === null
    ? `${gap.plan} has no row for ${kind}`
    : `${gap.plan} has no row in force for ${kind} before ${gap.from}`
}

export function causeText(cause: Cause) {
  const said = `${capitalised(partName(cause.part))} unknown on ${reach(cause)}`
  const reasons = [
    ...(cause.no_plan_row ?? []).map(gapText),
    ...(cause.engine ?? []).map((code) => ENGINE[code] ?? spaced(code)),
  ]
  return reasons.length === 0 ? said : `${said}: ${reasons.join('; ')}`
}

export function linesOf(causes: Cause[]) {
  const parts = new Set(causes.map((cause) => cause.part))
  const follows = (cause: Cause) => cause.follows !== undefined && parts.has(cause.follows)
  const roots = causes.filter((cause) => !follows(cause)).map(causeText)
  const followers = causes
    .filter(follows)
    .map((cause) => `${partName(cause.part)} unknown with ${partName(cause.follows ?? '')}`)
  return [...roots, ...followers].join('; ')
}

export function causesOf(unknown: Unknowns | undefined, key: string): string | null {
  const places = unknown?.metrics[key] ?? []
  const causes = places.map((place) => unknown?.causes[place]).filter((cause) => cause !== undefined)
  return causes.length === 0 ? null : linesOf(causes)
}

export function causesLine(unknown: Unknowns | undefined, key: string): string | null {
  return unknown === undefined ? null : (causesOf(unknown, key) ?? UNDEFINED_FOR[key] ?? NOT_DEFINED)
}

export function undefinedWhy(
  key: string,
  { value, needs }: Pick<Metric, 'value' | 'needs'>,
  unknown: Unknowns | undefined,
): string | null {
  if (value !== null || needs !== undefined || unknown === undefined || causesOf(unknown, key) !== null) {
    return null
  }
  return UNDEFINED_FOR[key] ?? null
}

export function cellParts(parts: string[], cell: string): string[] {
  const reads = CELLS[cell] ?? (() => true)
  return parts.filter(reads)
}

export function partsText(parts: string[]) {
  return parts.map(partName).join(', ')
}

import type { Instrument } from '../../api/types/replay'
import { instrumentName } from '../../format/instrument'
import { strikeText } from '../../format/strike'

export type StrikeKind = 'ce' | 'pe' | 'straddle' | 'ce_iv' | 'pe_iv'

export interface StrikeSource {
  kind: StrikeKind
  strike: number
}

export interface BookSource {
  kind: 'strategy_mtm'
  side: number
}

export type ChartSource =
  | { kind: 'spot' | 'vix' | 'atm_straddle' | 'atm_iv' | 'strategy_mtm' }
  | BookSource
  | StrikeSource
  | { kind: 'security' | 'future'; security: Instrument }
  | { kind: 'candle_future'; expiry: string }
  | { kind: 'condition'; key: string; label: string }

export const STRIKE_WORDS: Record<StrikeKind, string> = { ce: 'CE', pe: 'PE', straddle: 'straddle', ce_iv: 'CE IV', pe_iv: 'PE IV' }
const IV_KINDS: readonly string[] = ['atm_iv', 'ce_iv', 'pe_iv']
const STRIKE_KINDS: readonly string[] = Object.keys(STRIKE_WORDS)

export function isStrikeKind(kind: string): kind is StrikeKind {
  return STRIKE_KINDS.includes(kind)
}

export function isBookSource(source: ChartSource): source is BookSource {
  return source.kind === 'strategy_mtm' && 'side' in source
}

export function isIv(source: ChartSource) {
  return IV_KINDS.includes(source.kind)
}

export function sourceName(source: ChartSource, underlying: string) {
  switch (source.kind) {
    case 'spot':
      return `${underlying} spot`
    case 'vix':
      return 'India VIX'
    case 'atm_straddle':
      return `${underlying} ATM straddle`
    case 'atm_iv':
      return `${underlying} ATM IV`
    case 'strategy_mtm':
      return isBookSource(source) ? `Strategy MTM, gross, side ${source.side + 1}'s book` : 'Strategy MTM, gross'
    case 'condition':
      return source.label
    case 'security':
    case 'future':
      return instrumentName(source.security)
    case 'candle_future':
      return `${underlying} future ${source.expiry}`
    default:
      return `${underlying} ${strikeText(source.strike)} ${STRIKE_WORDS[source.kind]}`
  }
}

export function sourceKey(source: ChartSource) {
  if (source.kind === 'security' || source.kind === 'future') {
    return `${source.kind} ${source.security.key}`
  }
  if (source.kind === 'condition') {
    return `condition ${source.key}`
  }
  if (source.kind === 'candle_future') {
    return `candle_future ${source.expiry}`
  }
  if (isBookSource(source)) {
    return `strategy_mtm side ${source.side}`
  }
  return 'strike' in source ? `${source.kind} ${source.strike}` : source.kind
}

export function sameSource(left: ChartSource, right: ChartSource) {
  return sourceKey(left) === sourceKey(right)
}

export function legSource({ kind, option_type: side, strike_paise: strike }: Instrument): StrikeSource | null {
  if (kind !== 'OPT' || strike === null || side === null) {
    return null
  }
  return { kind: side === 'CE' ? 'ce' : 'pe', strike }
}

export function ivSource(instrument: Instrument): StrikeSource | null {
  const leg = legSource(instrument)
  return leg === null ? null : { kind: leg.kind === 'ce' ? 'ce_iv' : 'pe_iv', strike: leg.strike }
}

export function nearestStrike(strikes: readonly number[], spot: number | null): number | null {
  if (spot === null || strikes.length === 0) {
    return strikes.at(Math.floor(strikes.length / 2)) ?? null
  }
  return strikes.reduce((best, strike) => (Math.abs(strike - spot) < Math.abs(best - spot) ? strike : best))
}

export function holds(source: ChartSource, instrument: Instrument) {
  if (source.kind === 'security' || source.kind === 'future') {
    return source.security.key === instrument.key
  }
  if (isIv(source) || source.kind === 'strategy_mtm' || source.kind === 'condition' || source.kind === 'candle_future') {
    return false
  }
  if (!('strike' in source)) {
    return true
  }
  const leg = legSource(instrument)
  return leg?.strike === source.strike && (source.kind === 'straddle' || leg.kind === source.kind)
}

export function readsServerSeries(source: ChartSource) {
  return source.kind !== 'strategy_mtm' && source.kind !== 'condition'
}

export function hasOwnPrice(source: ChartSource) {
  return source.kind !== 'condition'
}

export function isPnl(source: ChartSource) {
  return source.kind === 'strategy_mtm'
}

export function isOneSecurity(source: ChartSource) {
  return source.kind === 'ce' || source.kind === 'pe' || source.kind === 'security' || source.kind === 'future' || source.kind === 'candle_future'
}

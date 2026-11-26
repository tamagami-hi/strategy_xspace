import type { Instrument } from '../../api/types/replay'
import { instrumentName } from '../../format/instrument'
import { strikeText } from '../../format/strike'

export type StrikeKind = 'ce' | 'pe' | 'straddle'

export interface StrikeSource {
  kind: StrikeKind
  strike: number
}

export type ChartSource =
  | { kind: 'spot' | 'vix' | 'atm_straddle' }
  | StrikeSource
  | { kind: 'security' | 'future'; security: Instrument }

export const CHAIN_KINDS: readonly string[] = ['atm_straddle', 'straddle', 'ce', 'pe']

const STRIKE_WORDS: Record<StrikeKind, string> = { ce: 'CE', pe: 'PE', straddle: 'straddle' }
const STRIKE_KINDS: readonly string[] = Object.keys(STRIKE_WORDS)

export function isStrikeKind(kind: string): kind is StrikeKind {
  return STRIKE_KINDS.includes(kind)
}

export function sourceName(source: ChartSource, underlying: string) {
  switch (source.kind) {
    case 'spot':
      return `${underlying} spot`
    case 'vix':
      return 'India VIX'
    case 'atm_straddle':
      return `${underlying} ATM straddle`
    case 'security':
    case 'future':
      return instrumentName(source.security)
    default:
      return `${underlying} ${strikeText(source.strike)} ${STRIKE_WORDS[source.kind]}`
  }
}

export function sourceKey(source: ChartSource) {
  if (source.kind === 'security' || source.kind === 'future') {
    return `${source.kind} ${source.security.security_id}`
  }
  return 'strike' in source ? `${source.kind} ${source.strike}` : source.kind
}

export function needsChain(source: ChartSource) {
  return CHAIN_KINDS.includes(source.kind)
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

export function nearestStrike(strikes: readonly number[], spot: number | null): number | null {
  if (spot === null || strikes.length === 0) {
    return strikes.at(Math.floor(strikes.length / 2)) ?? null
  }
  return strikes.reduce((best, strike) => (Math.abs(strike - spot) < Math.abs(best - spot) ? strike : best))
}

export function holds(source: ChartSource, instrument: Instrument) {
  if (source.kind === 'security' || source.kind === 'future') {
    return source.security.security_id === instrument.security_id
  }
  if (!('strike' in source)) {
    return true
  }
  const leg = legSource(instrument)
  return leg?.strike === source.strike && (source.kind === 'straddle' || leg.kind === source.kind)
}

export function isOneSecurity(source: ChartSource) {
  return source.kind === 'ce' || source.kind === 'pe' || source.kind === 'security' || source.kind === 'future'
}

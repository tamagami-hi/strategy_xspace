import type { UnderlyingEntry } from './types'

export function hasOptionChain({ kind, instruments }: Pick<UnderlyingEntry, 'kind' | 'instruments'>): boolean {
  return kind === 'index' && instruments.some((each) => each.instrument === 'options')
}

export const MINUTES_ONLY = 'minutes_only'

export function minutesOnly({ reasons }: Pick<UnderlyingEntry, 'reasons'>): boolean {
  return reasons.some((reason) => reason.code === MINUTES_ONLY)
}

export function underlyingLabel(entry: Pick<UnderlyingEntry, 'name' | 'reasons'>): string {
  return minutesOnly(entry) ? `${entry.name}, minutes only` : entry.name
}

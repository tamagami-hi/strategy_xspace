import type { UnderlyingEntry } from './types'

export function hasOptionChain({ kind, instruments }: Pick<UnderlyingEntry, 'kind' | 'instruments'>): boolean {
  return kind === 'index' && instruments.some((each) => each.instrument === 'options')
}

export type SplitEvent = 'rights' | 'demerger'

export interface SplitRatio {
  symbol: string
  first_day: string
  new_shares: number
  old_shares: number
  kind: 'split' | 'bonus' | null
  event?: SplitEvent | null
}

const FACTOR_PLACES = 6

export const EVENTS: Record<SplitEvent, string> = { rights: 'rights issue', demerger: 'demerger' }

export function kindText({ kind, event }: Pick<SplitRatio, 'kind' | 'event'>) {
  return event ? EVENTS[event] : (kind ?? 'split or bonus')
}

export function factorOf({ new_shares, old_shares }: Pick<SplitRatio, 'new_shares' | 'old_shares'>) {
  return String(Number((new_shares / old_shares).toFixed(FACTOR_PLACES)))
}

export function ratioText(split: SplitRatio) {
  const { new_shares, old_shares, kind, event } = split
  if (event) {
    return `× ${factorOf(split)} ${kindText(split)}`
  }
  return kind === 'bonus' && new_shares > old_shares
    ? `${new_shares - old_shares}:${old_shares} bonus`
    : `${new_shares}-for-${old_shares} ${kindText(split)}`
}

export function splitText(split: SplitRatio) {
  return `${split.event ? kindText(split) : ratioText(split)} of ${split.first_day}`
}

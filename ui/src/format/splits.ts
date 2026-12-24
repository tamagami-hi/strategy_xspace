export interface SplitRatio {
  symbol: string
  first_day: string
  new_shares: number
  old_shares: number
  kind: 'split' | 'bonus' | null
}

export function kindText(kind: SplitRatio['kind']) {
  return kind ?? 'split or bonus'
}

export function ratioText({ new_shares, old_shares, kind }: SplitRatio) {
  return kind === 'bonus' && new_shares > old_shares
    ? `${new_shares - old_shares}:${old_shares} bonus`
    : `${new_shares}-for-${old_shares} ${kindText(kind)}`
}

export function splitText(split: SplitRatio) {
  return `${ratioText(split)} of ${split.first_day}`
}

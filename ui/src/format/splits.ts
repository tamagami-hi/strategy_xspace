export interface SplitRatio {
  symbol: string
  first_day: string
  new_shares: number
  old_shares: number
  kind: 'split' | 'bonus'
}

export function ratioText({ new_shares, old_shares, kind }: SplitRatio) {
  return kind === 'bonus' && new_shares > old_shares
    ? `${new_shares - old_shares}:${old_shares} bonus`
    : `${new_shares}-for-${old_shares} ${kind}`
}

export function splitText(split: SplitRatio) {
  return `${ratioText(split)} of ${split.first_day}`
}

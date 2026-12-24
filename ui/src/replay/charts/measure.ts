import { priceText } from './paneChart'

export interface Anchor {
  logical: number
  price: number
}

export interface Measured {
  change: number
  percent: number | null
  bars: number
  seconds: number
  rising: boolean
}

const MINUTE = 60
const HOUR = 3_600
const HUNDRED = 100

export function measured(from: Anchor, to: Anchor, width: number, pnl = false): Measured {
  const change = to.price - from.price
  const percent = pnl || from.price === 0 ? null : (change / Math.abs(from.price)) * HUNDRED
  const bars = Math.abs(Math.round(to.logical - from.logical))
  return { change, percent, bars, seconds: bars * width, rising: change >= 0 }
}

function signed(value: number, text: string) {
  return `${value < 0 ? '-' : '+'}${text}`
}

export function spanText(seconds: number) {
  const hours = Math.floor(seconds / HOUR)
  const minutes = Math.floor((seconds % HOUR) / MINUTE)
  const rest = seconds % MINUTE
  if (hours > 0) {
    return minutes === 0 ? `${hours}h` : `${hours}h ${String(minutes).padStart(2, '0')}m`
  }
  if (minutes > 0) {
    return rest === 0 ? `${minutes}m` : `${minutes}m ${rest}s`
  }
  return `${rest}s`
}

export function measureLines({ change, percent, bars, seconds }: Measured): [string, string] {
  const moved = signed(change, priceText(Math.abs(change)))
  const share = percent === null ? '' : ` (${signed(percent, `${Math.abs(percent).toFixed(2)}%`)})`
  return [`${moved}${share}`, `${bars} ${bars === 1 ? 'bar' : 'bars'}, ${spanText(seconds)}`]
}

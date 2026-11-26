const HUNDRED = 100
const EVEN = 50
const TYPICAL_PARTS = 3

export interface Band {
  mid: number
  upper: number
  lower: number
}

export interface VolumeBar {
  high: number
  low: number
  close: number
  volume: number | null
}

function mean(values: readonly number[]) {
  return values.reduce((sum, value) => sum + value, 0) / values.length
}

export function ema(values: readonly number[], n: number): (number | null)[] {
  const alpha = 2 / (n + 1)
  let last: number | null = null
  return values.map((value, at) => {
    if (at < n - 1) {
      return null
    }
    last = last === null ? mean(values.slice(0, n)) : alpha * value + (1 - alpha) * last
    return last
  })
}

function strength(gain: number, loss: number) {
  if (loss === 0) {
    return gain === 0 ? EVEN : HUNDRED
  }
  return HUNDRED - HUNDRED / (1 + gain / loss)
}

export function rsi(values: readonly number[], n: number): (number | null)[] {
  const changes = values.slice(1).map((value, at) => value - values[at])
  let gain = 0
  let loss = 0
  return values.map((_, at) => {
    if (at < n) {
      return null
    }
    if (at === n) {
      const first = changes.slice(0, n)
      gain = mean(first.map((change) => Math.max(change, 0)))
      loss = mean(first.map((change) => Math.max(-change, 0)))
    } else {
      const change = changes[at - 1]
      gain = (gain * (n - 1) + Math.max(change, 0)) / n
      loss = (loss * (n - 1) + Math.max(-change, 0)) / n
    }
    return strength(gain, loss)
  })
}

export function bollinger(values: readonly number[], n: number, k: number): (Band | null)[] {
  return values.map((_, at) => {
    if (at < n - 1) {
      return null
    }
    const window = values.slice(at - n + 1, at + 1)
    const mid = mean(window)
    const spread = k * Math.sqrt(mean(window.map((value) => (value - mid) ** 2)))
    return { mid, upper: mid + spread, lower: mid - spread }
  })
}

export function vwap(bars: readonly VolumeBar[]): (number | null)[] {
  let weighted = 0
  let traded = 0
  let lost = false
  return bars.map(({ high, low, close, volume }) => {
    lost ||= volume === null
    if (lost || volume === null) {
      return null
    }
    weighted += ((high + low + close) / TYPICAL_PARTS) * volume
    traded += volume
    return traded === 0 ? null : weighted / traded
  })
}

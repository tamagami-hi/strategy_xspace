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

interface Seed {
  sum: number
  count: number
  value: number | null
}

const UNSEEDED: Seed = { sum: 0, count: 0, value: null }

function seeded(seed: Seed, sample: number | null, n: number, weight: number): Seed {
  if (sample === null) {
    return UNSEEDED
  }
  if (seed.value !== null) {
    return { ...seed, value: weight * sample + (1 - weight) * seed.value }
  }
  const sum = seed.sum + sample
  const count = seed.count + 1
  return { sum, count, value: count === n ? sum / n : null }
}

function isKnown(value: number | null): value is number {
  return value !== null
}

function mean(values: readonly number[]) {
  return values.reduce((sum, value) => sum + value, 0) / values.length
}

export function ema(values: readonly (number | null)[], n: number): (number | null)[] {
  const alpha = 2 / (n + 1)
  let seed = UNSEEDED
  return values.map((value) => {
    seed = seeded(seed, value, n, alpha)
    return seed.value
  })
}

function strength(gain: number, loss: number) {
  if (loss === 0) {
    return gain === 0 ? EVEN : HUNDRED
  }
  return HUNDRED - HUNDRED / (1 + gain / loss)
}

export function rsi(values: readonly (number | null)[], n: number): (number | null)[] {
  let previous: number | null = null
  let gain = UNSEEDED
  let loss = UNSEEDED
  return values.map((value) => {
    if (value === null || previous === null) {
      previous = value
      gain = UNSEEDED
      loss = UNSEEDED
      return null
    }
    const change = value - previous
    previous = value
    gain = seeded(gain, Math.max(change, 0), n, 1 / n)
    loss = seeded(loss, Math.max(-change, 0), n, 1 / n)
    return gain.value === null || loss.value === null ? null : strength(gain.value, loss.value)
  })
}

export function bollinger(values: readonly (number | null)[], n: number, k: number): (Band | null)[] {
  return values.map((_, at) => {
    const window = values.slice(Math.max(at - n + 1, 0), at + 1).filter(isKnown)
    if (window.length < n) {
      return null
    }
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

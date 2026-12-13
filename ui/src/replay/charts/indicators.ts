const HUNDRED = 100
const EVEN = 50

export interface Band {
  mid: number
  upper: number
  lower: number
}

export interface Stepped<S, V> {
  state: S
  value: V | null
}

export interface Stepper<S, T, V> {
  start: S
  step: (state: S, sample: T) => Stepped<S, V>
}

interface Seed {
  sum: number
  count: number
  value: number | null
}

interface Strength {
  previous: number | null
  gain: Seed
  loss: Seed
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

function strength(gain: number, loss: number) {
  if (loss === 0) {
    return gain === 0 ? EVEN : HUNDRED
  }
  return HUNDRED - HUNDRED / (1 + gain / loss)
}

function fold<S, T, V>({ start, step }: Stepper<S, T, V>, samples: readonly T[]): (V | null)[] {
  let state = start
  return samples.map((sample) => {
    const next = step(state, sample)
    state = next.state
    return next.value
  })
}

export function emaStepper(n: number): Stepper<Seed, number | null, number> {
  const alpha = 2 / (n + 1)
  return {
    start: UNSEEDED,
    step: (seed, sample) => {
      const state = seeded(seed, sample, n, alpha)
      return { state, value: state.value }
    },
  }
}

export function ladderStepper(lengths: readonly number[], factor: number): Stepper<readonly Seed[], number | null, readonly (number | null)[]> {
  const steppers = lengths.map(emaStepper)
  return {
    start: steppers.map((each) => each.start),
    step: (seeds, sample) => {
      const next = steppers.map((each, at) => each.step(seeds[at], sample))
      const values = next.map((each) => each.value)
      const longest = values.findLast(isKnown) ?? null
      return { state: next.map((each) => each.state), value: [...values, longest === null ? null : longest * factor] }
    },
  }
}

export function rsiStepper(n: number): Stepper<Strength, number | null, number> {
  return {
    start: { previous: null, gain: UNSEEDED, loss: UNSEEDED },
    step: ({ previous, gain, loss }, sample) => {
      if (sample === null || previous === null) {
        return { state: { previous: sample, gain: UNSEEDED, loss: UNSEEDED }, value: null }
      }
      const change = sample - previous
      const state = { previous: sample, gain: seeded(gain, Math.max(change, 0), n, 1 / n), loss: seeded(loss, Math.max(-change, 0), n, 1 / n) }
      return { state, value: state.gain.value === null || state.loss.value === null ? null : strength(state.gain.value, state.loss.value) }
    },
  }
}

export function bollingerStepper(n: number, k: number): Stepper<readonly (number | null)[], number | null, Band> {
  return {
    start: [],
    step: (window, sample) => {
      const state = [...window, sample].slice(-n)
      const known = state.filter(isKnown)
      if (known.length < n) {
        return { state, value: null }
      }
      const mid = mean(known)
      const spread = k * Math.sqrt(mean(known.map((value) => (value - mid) ** 2)))
      return { state, value: { mid, upper: mid + spread, lower: mid - spread } }
    },
  }
}

export function ema(values: readonly (number | null)[], n: number): (number | null)[] {
  return fold(emaStepper(n), values)
}

export function rsi(values: readonly (number | null)[], n: number): (number | null)[] {
  return fold(rsiStepper(n), values)
}

export function bollinger(values: readonly (number | null)[], n: number, k: number): (Band | null)[] {
  return fold(bollingerStepper(n, k), values)
}

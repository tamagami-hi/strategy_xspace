import type { LevelKind, TrailKind } from './draft'

export type StepKind = Exclude<TrailKind, 'none'>

const PREMIUM_STEPS: readonly StepKind[] = ['pct', 'points']
const UNDERLYING_STEPS: readonly StepKind[] = ['underlying']
const NO_STEPS: readonly StepKind[] = []

export function trails(stop: LevelKind): boolean {
  return stop !== 'delta'
}

export function stepKinds(stop: LevelKind): readonly StepKind[] {
  if (!trails(stop)) {
    return NO_STEPS
  }
  return stop === 'underlying' ? UNDERLYING_STEPS : PREMIUM_STEPS
}

export function takesDelta(instrument: string): boolean {
  return instrument === 'option'
}

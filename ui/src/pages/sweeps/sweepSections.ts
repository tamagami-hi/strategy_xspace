import type { IndexEntry, SectionMark } from '../../components/SectionIndex'
import type { DataGroup } from '../runs/dataGroups'
import { type MarkedSetup, setupEntries, setupMarks } from '../runs/setupSections'
import type { Plan } from './parameters'
import { type SweepForm, parameterProblems, searchProblems, windowProblems } from './sweepForm'

export type SweepKey = 'parameters' | 'search' | 'walk-forward'

export const SWEEP_TITLES: Record<SweepKey, string> = {
  parameters: 'The parameters',
  search: 'The search',
  'walk-forward': 'Walk-forward',
}

const NO_BENCHMARK = { text: '', problem: null }

export function sweepId(key: SweepKey): string {
  return `sweep-${key}`
}

export interface MarkedSweep {
  form: SweepForm
  plan: Plan
  days: number | null
  embargo: number | null
}

function problemMark(problems: readonly string[]): SectionMark {
  return problems.length > 0 ? 'wrong' : 'done'
}

export function sweepMarks({ form, plan, days, embargo }: MarkedSweep): Record<SweepKey, SectionMark> {
  return {
    parameters: problemMark(parameterProblems(plan)),
    search: problemMark(searchProblems(form, plan)),
    'walk-forward': form.walkForward ? problemMark(windowProblems(form, days, embargo)) : 'unset',
  }
}

export function sweepEntries(setup: Omit<MarkedSetup, 'benchmark'>, groups: readonly DataGroup[], sweep: MarkedSweep): IndexEntry[] {
  const shared = setupEntries({ ...setupMarks({ ...setup, benchmark: NO_BENCHMARK }), benchmark: undefined }, groups)
  const marks = sweepMarks(sweep)
  const own = (Object.keys(SWEEP_TITLES) as SweepKey[]).map((key) => ({ id: sweepId(key), title: SWEEP_TITLES[key], mark: marks[key] }))
  return [...shared, ...own]
}

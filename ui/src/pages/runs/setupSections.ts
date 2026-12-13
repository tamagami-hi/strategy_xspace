import type { IndexEntry, SectionMark } from '../../components/SectionIndex'
import { type RunForm, capitalOf, delayOf } from './setup'
import { type DataChoice, candleProblems, candlesUntouched, readsMinutes, readsSeconds } from './dataChoice'
import type { DteQuestion } from './useSetup'

export type SetupKey = 'range' | 'run' | 'benchmark' | 'base' | 'dte'

export const SETUP_TITLES: Record<SetupKey, string> = {
  range: 'The range',
  run: 'The run',
  benchmark: 'The benchmark',
  base: 'The base view',
  dte: 'The DTE filter',
}

export function setupId(key: SetupKey) {
  return `setup-${key}`
}

export function dteMark(question: DteQuestion): SectionMark {
  if (question.choice === 'continue') {
    return 'done'
  }
  return question.choice === 'stop' ? 'wrong' : 'warned'
}

export function setupEntries(marks: Partial<Record<SetupKey, SectionMark>>): IndexEntry[] {
  const keys = (Object.keys(SETUP_TITLES) as SetupKey[]).filter((key) => marks[key] !== undefined)
  return keys.map((key) => ({ id: setupId(key), title: SETUP_TITLES[key], mark: marks[key] }))
}

export function runWrong(form: RunForm, data: DataChoice | null, oneMinuteOnly: string | null | undefined, fills = false) {
  const candlesAsked = readsMinutes(data) || (fills && data === 'seconds' && !candlesUntouched(form))
  return (
    data === null ||
    capitalOf(form.capital).problem !== null ||
    ((readsSeconds(data) || fills) && delayOf(form).problem !== null) ||
    (candlesAsked && candleProblems(form, oneMinuteOnly).length > 0)
  )
}

export interface MarkedSetup {
  reasons: string[]
  runWrong: boolean
  benchmark: { text: string; problem: string | null }
  dte: DteQuestion | null
}

export function setupMarks({ reasons, runWrong, benchmark, dte }: MarkedSetup): Partial<Record<SetupKey, SectionMark>> {
  const benchmarkMark: SectionMark = benchmark.problem ? 'wrong' : benchmark.text.trim() === '' ? 'unset' : 'done'
  return {
    range: reasons.length > 0 ? 'wrong' : 'done',
    run: runWrong ? 'wrong' : 'done',
    benchmark: benchmarkMark,
    base: 'done',
    ...(dte ? { dte: dteMark(dte) } : {}),
  }
}

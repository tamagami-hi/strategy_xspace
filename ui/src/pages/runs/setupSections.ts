import type { IndexEntry, SectionMark } from '../../components/SectionIndex'
import { type RunForm, capitalOf, delayOf } from './setup'
import { type DataChoice, candleProblems } from './dataChoice'
import { type DataGroup, shows } from './dataGroups'
import type { DteQuestion } from './useSetup'

export type SetupKey = 'data' | 'range' | 'seconds' | 'minutes' | 'run' | 'benchmark' | 'base' | 'dte'

export const SETUP_TITLES: Record<SetupKey, string> = {
  data: 'The data',
  range: 'The range',
  seconds: 'Per second',
  minutes: 'On minute candles',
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

export function setupEntries(marks: Partial<Record<SetupKey, SectionMark>>, groups: readonly DataGroup[]): IndexEntry[] {
  const order: SetupKey[] = ['data', 'range', ...groups.map((group) => group.side), 'run', 'benchmark', 'base', 'dte']
  const titleOf = (key: SetupKey) => groups.find((group) => group.side === key)?.title ?? SETUP_TITLES[key]
  return order.filter((key) => marks[key] !== undefined).map((key) => ({ id: setupId(key), title: titleOf(key), mark: marks[key] }))
}

export interface RunWrong {
  data: boolean
  seconds: boolean
  minutes: boolean
  run: boolean
}

export function wrongParts(
  form: RunForm,
  data: DataChoice | null,
  groups: readonly DataGroup[],
  oneMinuteOnly: string | null | undefined,
): RunWrong {
  return {
    data: data === null,
    seconds: shows(groups, 'seconds') && delayOf(form).problem !== null,
    minutes: shows(groups, 'minutes') && candleProblems(form, oneMinuteOnly).length > 0,
    run: capitalOf(form.capital).problem !== null,
  }
}

export function isWrong(wrong: RunWrong) {
  return wrong.data || wrong.seconds || wrong.minutes || wrong.run
}

export interface MarkedSetup {
  reasons: string[]
  wrong: RunWrong
  benchmark: { text: string; problem: string | null }
  dte: DteQuestion | null
}

function markOf(wrong: boolean): SectionMark {
  return wrong ? 'wrong' : 'done'
}

export function setupMarks({ reasons, wrong, benchmark, dte }: MarkedSetup): Partial<Record<SetupKey, SectionMark>> {
  const benchmarkMark: SectionMark = benchmark.problem ? 'wrong' : benchmark.text.trim() === '' ? 'unset' : 'done'
  return {
    data: markOf(wrong.data),
    range: markOf(reasons.length > 0),
    seconds: markOf(wrong.seconds),
    minutes: markOf(wrong.minutes),
    run: markOf(wrong.run),
    benchmark: benchmarkMark,
    base: 'done',
    ...(dte ? { dte: dteMark(dte) } : {}),
  }
}

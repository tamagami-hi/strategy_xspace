import type { Problem } from '../api/types'
import type { SectionMark } from '../components/SectionIndex'
import { type Draft, type ParameterDraft, WEEKDAYS, notDates, waits } from './draft'
import { missingBasics } from './missing'
import { hasOverallStop, isMoreOverallSet } from './overallSet'
import { legsWithProblems, overallMode, overallProblems } from './trail'
import { fractionOfPercent } from './values'

export type SectionKey = 'basics' | 'timing' | 'entry' | 'legs' | 'exits' | 'filters' | 'parameters' | 'execution'

export interface BuilderSection {
  key: SectionKey
  title: string
  prefixes: readonly string[]
}

export const SECTIONS: readonly BuilderSection[] = [
  { key: 'basics', title: 'Basics and instrument', prefixes: ['/name', '/description', '/underlying'] },
  { key: 'timing', title: 'Timing', prefixes: ['/timing', '/session', '/strategy_type'] },
  { key: 'entry', title: 'Entry', prefixes: ['/entry', '/one_at_a_time'] },
  { key: 'legs', title: 'Legs', prefixes: ['/legs', '/lazy_legs'] },
  { key: 'exits', title: 'Exits and risk', prefixes: ['/overall_risk', '/overall_reentry', '/leg_settings', '/exit_conditions'] },
  { key: 'filters', title: 'Filters', prefixes: ['/filters', '/dte_basis'] },
  { key: 'parameters', title: 'Parameters', prefixes: ['/parameters'] },
  { key: 'execution', title: 'Execution', prefixes: ['/slippage', '/selection_price', '/on_unresolved_leg', '/unfilled_entry_cancel_seconds', '/ruin_level'] },
]

export function sectionOf(key: SectionKey): BuilderSection {
  return SECTIONS.find((each) => each.key === key) ?? SECTIONS[0]
}

export function isWarning(issue: Problem) {
  return (issue.code ?? issue.problem ?? '').startsWith('W_')
}

export function ownIssues(issues: readonly Problem[], prefixes: readonly string[]) {
  return issues.filter((issue) => prefixes.some((each) => issue.path?.startsWith(each)))
}

export function isRuinLevel(text: string) {
  const fraction = fractionOfPercent(text)
  return fraction === null || (typeof fraction === 'number' && fraction > 0 && fraction <= 1)
}

export function repeatedNames(list: readonly ParameterDraft[]) {
  const names = list.map((each) => each.name).filter((name) => name !== '')
  return [...new Set(names.filter((name, index) => names.indexOf(name) !== index))]
}

type Check = (draft: Draft) => boolean

const WRONG_HERE: Partial<Record<SectionKey, Check>> = {
  timing: (draft) => waits(draft) && draft.entry === 'at',
  legs: (draft) => legsWithProblems([...draft.legs, ...draft.lazyLegs]),
  exits: (draft) => overallProblems(draft).length > 0,
  filters: (draft) => notDates(draft.excludedDates).length > 0,
  parameters: (draft) => repeatedNames(draft.parameters).length > 0,
  execution: (draft) => !isRuinLevel(draft.ruinLevel),
}

const WARNED_HERE: Partial<Record<SectionKey, Check>> = {
  basics: (draft) => missingBasics(draft) !== null,
  execution: (draft) => draft.slippage.trim() === '',
}

function keepsEveryDay(draft: Draft) {
  const regimes = Object.values(draft.regimes).every((kept) => kept.length === 0)
  return draft.dteEvery && draft.weekdays.length === WEEKDAYS.length && draft.vixOp === 'off' && regimes && draft.excludedDates.trim() === ''
}

const NOTHING_SET: Partial<Record<SectionKey, Check>> = {
  filters: keepsEveryDay,
  parameters: (draft) => draft.parameters.length === 0,
  exits: (draft) =>
    !hasOverallStop(draft) &&
    draft.overallTargetKind === 'none' &&
    draft.exits.length === 0 &&
    overallMode(draft) === 'none' &&
    !isMoreOverallSet(draft),
}

export function sectionMark(section: BuilderSection, draft: Draft, issues: readonly Problem[]): SectionMark {
  const own = ownIssues(issues, section.prefixes)
  if (own.some((issue) => !isWarning(issue)) || WRONG_HERE[section.key]?.(draft)) {
    return 'wrong'
  }
  if (own.some(isWarning) || WARNED_HERE[section.key]?.(draft)) {
    return 'warned'
  }
  return NOTHING_SET[section.key]?.(draft) ? 'unset' : 'done'
}

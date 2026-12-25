import { usePlanChoices, useStrategy, useVersion, useWarnings } from '../../api/queries/runs'
import { isFirstRead } from '../../api/queries/firstRead'
import { useMarketStatus } from '../../api/queries/session'
import { useUnderlyings } from '../../api/queries/strategies'
import type { SetupSpec } from '../../api/types/runs'
import { istTime } from '../../format/time'
import { dropKept, useKept } from '../shell/kept'
import {
  EMPTY_FORM,
  type RunForm,
  benchmarkOf,
  capitalOf,
  needsDteAnswer,
  withPlansKnown,
} from './setup'
import { chosenData, fillsOther, minutesWhyNot, timeframeOf } from './dataChoice'
import { dataGroups, isHybrid, shows } from './dataGroups'
import { lockNotes } from './rangeLocks'
import { isOpen } from './rangeYears'
import { runParts } from './runBodies'
import { isWrong, wrongParts } from './setupSections'
import { ownOf, useSetupRange } from './useSetupRange'

const DTE_WARNING = 'W_DTE_NO_EXPIRY'
const DTE_FALLBACK = 'An equity has no expiry, so this DTE filter cannot apply'

export interface DteQuestion {
  message: string
  choice: 'continue' | 'stop' | null
  choose: (choice: 'continue' | 'stop') => void
}

export type SetupPage = 'runs' | 'sweeps'

export interface SetupSearch {
  strategy: string
  version?: number
}

export function setupKey(page: SetupPage, search: SetupSearch) {
  return `${page}:new:${search.strategy}:${search.version ?? 'latest'}`
}

function useDteQuestion(place: string, strategy: string, version: number | undefined, spec: SetupSpec | undefined): DteQuestion | null {
  const asks = needsDteAnswer(spec)
  const warnings = useWarnings([strategy, version], spec, asks)
  const [choice, choose] = useKept<DteQuestion['choice']>(`${place}:dte`, null)
  if (!asks) {
    return null
  }
  const warning = warnings.data?.warnings.find((each) => each.code === DTE_WARNING)
  return { message: warning?.message ?? DTE_FALLBACK, choice, choose }
}

export function useSetup(search: SetupSearch, page: SetupPage) {
  const place = setupKey(page, search)
  const strategy = useStrategy(search.strategy)
  const version = useVersion(search.strategy, search.version ?? strategy.data?.latest_version)
  const spec = version.data?.spec
  const everything = useUnderlyings()
  const plans = usePlanChoices()
  const [kept, setForm] = useKept<RunForm>(`${place}:form`, EMPTY_FORM)
  const form = withPlansKnown(kept, plans.data?.items)
  const oneMinuteOnly = version.data?.one_minute_only
  const timeframe = timeframeOf(form, oneMinuteOnly)
  const ranged = useSetupRange({ spec, form, everything: everything.data, withBoth: page === 'runs', timeframe })
  const { range, problem, asked, found, offer, waiting } = ranged
  const settled = (current: RunForm) => {
    const own = ownOf(current, spec)
    return own !== null && isOpen(own) && !waiting && range !== null ? { range: { ...own, ...range } } : {}
  }
  const onChange = (change: Partial<RunForm>) =>
    setForm((current) => ({ ...withPlansKnown(current, plans.data?.items), ...settled(current), ...change }))
  const dte = useDteQuestion(place, search.strategy, version.data?.version, spec)
  const market = useMarketStatus(true)
  const capital = capitalOf(form.capital)
  const benchmark = benchmarkOf(form.benchmark)
  const data = chosenData(form.data, offer, page === 'runs')
  const fills = fillsOther(offer, spec)
  const hybrid = isHybrid(data, fills, form.otherDays)
  const groups = dataGroups(data, hybrid)
  const secondsWhy = data === null || shows(groups, 'seconds') ? found.reasons : []
  const minutes = data === null && asked.data ? [minutesWhyNot(asked.data, spec) ?? ''] : []
  const locks = lockNotes(strategy.data?.locked_holdouts, search.strategy, waiting ? null : range)
  const reasons = [
    ...(problem && !everything.isPending && !waiting ? [problem] : []),
    ...locks,
    ...[everything.error, asked.error].flatMap((error) => (error ? [error.message] : [])),
    ...secondsWhy,
    ...minutes.map((why) => `Minutes: ${why}`),
  ]
  const wrong = wrongParts(form, data, groups, oneMinuteOnly)
  const ready =
    problem === null &&
    locks.length === 0 &&
    !ranged.settling &&
    !isWrong(wrong) &&
    benchmark.problem === null &&
    (dte === null || dte.choice === 'continue')
  return {
    strategy,
    version,
    spec,
    form,
    onChange,
    benchmark,
    range,
    ranged,
    timeframe,
    found,
    offer,
    data,
    oneMinuteOnly,
    fills,
    hybrid,
    groups,
    wrong,
    locks,
    reasons: [...new Set(reasons)],
    dte,
    plans: plans.data?.items ?? [],
    plansError: plans.error,
    ready,
    closes: market.data?.work_held && market.data.closes_ts !== null ? istTime(market.data.closes_ts) : null,
    parts: () => (range ? runParts(data, form, { range, capital: capital.paise, oneMinuteOnly, hybrid }) : []),
    started: () => dropKept(place),
    trouble: strategy.error ?? version.error,
    reading: [everything, asked, plans, market].some(isFirstRead),
  }
}

import { useCatalogue, usePlanChoices, useStrategy, useVersion, useWarnings } from '../../api/queries/runs'
import { isFirstRead } from '../../api/queries/firstRead'
import { useMarketStatus } from '../../api/queries/session'
import { useUnderlyings } from '../../api/queries/strategies'
import type { SetupSpec } from '../../api/types/runs'
import { istTime } from '../../format/time'
import { dropKept, useKept } from '../shell/kept'
import {
  EMPTY_FORM,
  type RunForm,
  backing,
  benchmarkOf,
  capitalOf,
  needsDteAnswer,
  rangeProblem,
  wholeRange,
  withPlansKnown,
} from './setup'
import { chosenData, dataOffer, fillsOther, minutesWhyNot, offerOver, timeframeOf } from './dataChoice'
import { dataGroups, isHybrid, shows, sidesRanged, sidesRead } from './dataGroups'
import { defaultRange } from './rangeYears'
import { runParts } from './runBodies'
import { isWrong, wrongParts } from './setupSections'
import { useRangeDays } from './useRangeDays'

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
  const onChange = (change: Partial<RunForm>) => setForm((current) => ({ ...withPlansKnown(current, plans.data?.items), ...change }))
  const oneMinuteOnly = version.data?.one_minute_only
  const whole = backing(everything.data, spec)
  const archive = wholeRange(whole)
  const own = dataOffer(everything.data, spec, whole)
  const ownData = chosenData(form.data, own, page === 'runs')
  const ownHybrid = isHybrid(ownData, fillsOther(own, spec), form.otherDays)
  const timeframe = timeframeOf(form, oneMinuteOnly)
  const days = useRangeDays({ spec, archive, sides: sidesRanged(ownData, ownHybrid), timeframe })
  const waiting = form.range === null && days.waiting
  const range = form.range ?? defaultRange(days.offered, days.weeklyStart, archive)
  const problem = rangeProblem(range)
  const asked = useCatalogue(problem === null ? range : null, form.includeUntrusted)
  const found = backing(asked.data, spec)
  const dte = useDteQuestion(place, search.strategy, version.data?.version, spec)
  const market = useMarketStatus(true)
  const capital = capitalOf(form.capital)
  const benchmark = benchmarkOf(form.benchmark)
  const settling = form.range === null && (range === null || days.waiting || asked.isPlaceholderData)
  const judged = settling ? own : dataOffer(asked.data, spec, found)
  const offer = form.range === null ? offerOver(judged, own, sidesRead(ownData, ownHybrid)) : judged
  const data = chosenData(form.data, offer, page === 'runs')
  const fills = fillsOther(offer, spec)
  const hybrid = isHybrid(data, fills, form.otherDays)
  const groups = dataGroups(data, hybrid)
  const secondsWhy = data === null || shows(groups, 'seconds') ? found.reasons : []
  const minutes = data === null && asked.data ? [minutesWhyNot(asked.data, spec) ?? ''] : []
  const reasons = [
    ...(problem && !everything.isPending && !waiting ? [problem] : []),
    ...[everything.error, asked.error].flatMap((error) => (error ? [error.message] : [])),
    ...secondsWhy,
    ...minutes.map((why) => `Minutes: ${why}`),
  ]
  const wrong = wrongParts(form, data, groups, oneMinuteOnly)
  const ready =
    problem === null &&
    !settling &&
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
    archive,
    timeframe,
    found,
    offer,
    data,
    oneMinuteOnly,
    fills,
    hybrid,
    groups,
    wrong,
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

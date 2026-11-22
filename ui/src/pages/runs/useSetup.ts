import { useState } from 'react'
import { useCatalogue, usePlanChoices, useStrategy, useVersion, useWarnings } from '../../api/queries/runs'
import { isFirstRead } from '../../api/queries/firstRead'
import { useMarketStatus } from '../../api/queries/session'
import { useUnderlyings } from '../../api/queries/strategies'
import type { SetupSpec } from '../../api/types/runs'
import { istTime } from '../../format/time'
import {
  EMPTY_FORM,
  type RunForm,
  backing,
  benchmarkOf,
  capitalOf,
  delayOf,
  fieldsOf,
  needsDteAnswer,
  rangeProblem,
  wholeRange,
} from './setup'

const DTE_WARNING = 'W_DTE_NO_EXPIRY'
const DTE_FALLBACK = 'An equity has no expiry, so this DTE filter cannot apply'

export interface DteQuestion {
  message: string
  choice: 'continue' | 'stop' | null
  choose: (choice: 'continue' | 'stop') => void
}

function useDteQuestion(strategy: string, version: number | undefined, spec: SetupSpec | undefined): DteQuestion | null {
  const asks = needsDteAnswer(spec)
  const warnings = useWarnings([strategy, version], spec, asks)
  const [choice, choose] = useState<DteQuestion['choice']>(null)
  if (!asks) {
    return null
  }
  const warning = warnings.data?.warnings.find((each) => each.code === DTE_WARNING)
  return { message: warning?.message ?? DTE_FALLBACK, choice, choose }
}

export function useSetup(search: { strategy: string; version?: number }) {
  const strategy = useStrategy(search.strategy)
  const version = useVersion(search.strategy, search.version ?? strategy.data?.latest_version)
  const spec = version.data?.spec
  const everything = useUnderlyings()
  const [form, setForm] = useState<RunForm>(EMPTY_FORM)
  const onChange = (change: Partial<RunForm>) => setForm((current) => ({ ...current, ...change }))
  const range = form.range ?? wholeRange(backing(everything.data, spec))
  const problem = rangeProblem(range)
  const asked = useCatalogue(problem === null ? range : null, form.includeUntrusted)
  const found = backing(asked.data, spec)
  const dte = useDteQuestion(search.strategy, version.data?.version, spec)
  const plans = usePlanChoices()
  const market = useMarketStatus(true)
  const capital = capitalOf(form.capital)
  const benchmark = benchmarkOf(form.benchmark)
  const reasons = [
    ...(problem && !everything.isPending ? [problem] : []),
    ...[everything.error, asked.error].flatMap((error) => (error ? [error.message] : [])),
    ...found.reasons,
  ]
  const ready =
    problem === null &&
    found.backtestable &&
    capital.problem === null &&
    delayOf(form).problem === null &&
    benchmark.problem === null &&
    (form.dataMode === 'per_second' || form.barTimeframe !== '') &&
    (dte === null || dte.choice === 'continue')
  return {
    strategy,
    version,
    spec,
    form,
    onChange,
    benchmark,
    range,
    found,
    reasons: [...new Set(reasons)],
    dte,
    plans: plans.data?.items ?? [],
    plansError: plans.error,
    ready,
    closes: market.data?.session_open && market.data.closes_ts !== null ? istTime(market.data.closes_ts) : null,
    fields: () => (range ? fieldsOf(form, range, capital.paise) : null),
    trouble: strategy.error ?? version.error,
    reading: [everything, asked, plans, market].some(isFirstRead),
  }
}

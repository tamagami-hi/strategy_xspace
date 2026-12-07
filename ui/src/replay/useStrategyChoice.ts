import { useState } from 'react'
import { useRunToAttach } from '../api/queries/replay'
import { usePlanChoices, useStrategy, useVersion } from '../api/queries/runs'
import { useMarketStatus } from '../api/queries/session'
import { useStrategies } from '../api/queries/strategies'
import type { FillModel } from '../api/types'
import type { ReplayStrategy, RunToAttach } from '../api/types/replay'
import { paise } from '../builder/draft'
import { istTime } from '../format/time'
import { kindsTraded } from '../pages/runs/planCover'
import { delayOf, specialChosen } from '../pages/runs/setup'

export interface Picked {
  strategy: string
  version: number | null
  fillModel: FillModel
  fillDelay: string
  capital: string
  plan: string
}

export interface Attachment {
  strategy: ReplayStrategy | null
  name: string | null
  ready: boolean
}

const NOTHING_PICKED: Picked = {
  strategy: '',
  version: null,
  fillModel: 'next_touch',
  fillDelay: '1',
  capital: '',
  plan: '',
}
export const NOTHING_ATTACHED: Attachment = { strategy: null, name: null, ready: true }

export function closeText(closesTs: number | null | undefined) {
  return closesTs === null || closesTs === undefined ? 'the close' : `the close, ${istTime(closesTs)}`
}

function planOf(plan: string) {
  return plan === '' ? {} : { brokerage_plan_id: Number(plan) }
}

function runPlan(run: RunToAttach | undefined) {
  const plan = run?.brokerage_plan_id
  return plan === null || plan === undefined ? '' : String(plan)
}

function runAttachment(run: RunToAttach | undefined): Attachment {
  if (!run) {
    return { strategy: null, name: null, ready: false }
  }
  const { strategy, fill_model: fillModel, fill_delay_seconds: delay, capital_paise: capital } = run
  return {
    strategy: {
      strategy_id: strategy.id,
      strategy_version: strategy.version,
      fill_model: fillModel,
      fill_delay_seconds: delay,
      capital_paise: capital,
      ...planOf(runPlan(run)),
      include_untrusted_days: run.include_untrusted_days,
      ...specialChosen(run.special_sessions ?? 'include'),
    },
    name: `${strategy.name}, version ${strategy.version}`,
    ready: true,
  }
}

function pickedAttachment(picked: Picked, name: string | undefined, latest: number | undefined): Attachment {
  if (picked.strategy === '') {
    return NOTHING_ATTACHED
  }
  const version = picked.version ?? latest
  const capital = paise(picked.capital)
  const delay = delayOf(picked)
  if (version === undefined || typeof capital === 'string' || delay.problem !== null) {
    return { strategy: null, name: null, ready: false }
  }
  return {
    strategy: {
      strategy_id: picked.strategy,
      strategy_version: version,
      fill_model: picked.fillModel,
      fill_delay_seconds: delay.seconds,
      capital_paise: capital,
      ...planOf(picked.plan),
    },
    name: `${name}, version ${version}`,
    ready: true,
  }
}

function usePlanCovering(runId: string | undefined, run: RunToAttach | undefined, picked: Picked, latest?: number) {
  const plan = runId ? runPlan(run) : picked.plan
  const plans = usePlanChoices(runId ? plan !== '' : picked.strategy !== '')
  const strategy = runId ? (run?.strategy.id ?? '') : picked.strategy
  const version = runId ? run?.strategy.version : (picked.version ?? latest)
  const legs = useVersion(strategy, plan === '' ? undefined : version)
  const rows = plans.data?.items ?? []
  const name = rows.find((row) => String(row.id) === plan)?.name ?? null
  return { plan, plans, rows, name, legs, kinds: legs.data ? kindsTraded(legs.data.spec) : [] }
}

export function tradesIt(underlyings: readonly string[], underlying: string) {
  return underlying === '' || underlyings.includes(underlying)
}

function usePicked(underlying: string) {
  const strategies = useStrategies()
  const [asked, setAsked] = useState(NOTHING_PICKED)
  const row = strategies.data?.items.find((each) => each.id === asked.strategy)
  const strategy = row && tradesIt(row.underlyings, underlying) ? asked.strategy : ''
  const detail = useStrategy(strategy)
  const versions = (detail.data?.versions ?? []).filter((each) => underlying === '' || each.underlying === underlying)
  const version = versions.some((each) => each.version === asked.version) ? asked.version : null
  const latest = versions.length === 0 ? undefined : Math.max(...versions.map((each) => each.version))
  return { strategies, detail, versions, latest, picked: { ...asked, strategy, version }, onPicked: setAsked }
}

export function useStrategyChoice(runId: string | undefined, underlying: string) {
  const market = useMarketStatus(true)
  const run = useRunToAttach(runId)
  const { strategies, detail, versions, latest, picked, onPicked } = usePicked(underlying)
  const covering = usePlanCovering(runId, run.data, picked, latest)
  const held = market.data?.work_held !== false
  const attached = () => {
    if (held) {
      return NOTHING_ATTACHED
    }
    return runId ? runAttachment(run.data) : pickedAttachment(picked, detail.data?.name, latest)
  }
  return {
    held,
    statusKnown: market.data !== undefined,
    closes: closeText(market.data?.closes_ts),
    run,
    strategies,
    picked,
    onPicked,
    versions,
    latest: latest ?? null,
    covering,
    attachment: attached(),
  }
}

export type StrategyChoice = ReturnType<typeof useStrategyChoice>

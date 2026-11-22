import { useState } from 'react'
import { useRunToAttach } from '../api/queries/replay'
import { useStrategy } from '../api/queries/runs'
import { useMarketStatus } from '../api/queries/session'
import type { FillModel } from '../api/types'
import type { ReplayStrategy, RunToAttach } from '../api/types/replay'
import { paise } from '../builder/draft'
import { istTime } from '../format/time'
import { delayOf } from '../pages/runs/setup'

export interface Picked {
  strategy: string
  version: number | null
  fillModel: FillModel
  fillDelay: string
  capital: string
}

export interface Attachment {
  strategy: ReplayStrategy | null
  name: string | null
  ready: boolean
}

const NOTHING_PICKED: Picked = { strategy: '', version: null, fillModel: 'next_touch', fillDelay: '1', capital: '' }
const NOTHING_ATTACHED: Attachment = { strategy: null, name: null, ready: true }

export function closeText(closesTs: number | null | undefined) {
  return closesTs === null || closesTs === undefined ? 'the close' : `the close, ${istTime(closesTs)}`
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
    },
    name: `${name}, version ${version}`,
    ready: true,
  }
}

export function useStrategyChoice(runId: string | undefined) {
  const market = useMarketStatus(true)
  const run = useRunToAttach(runId)
  const [picked, setPicked] = useState(NOTHING_PICKED)
  const detail = useStrategy(picked.strategy)
  const held = market.data?.session_open !== false
  const attached = () => {
    if (held) {
      return NOTHING_ATTACHED
    }
    return runId ? runAttachment(run.data) : pickedAttachment(picked, detail.data?.name, detail.data?.latest_version)
  }
  return {
    held,
    statusKnown: market.data !== undefined,
    closes: closeText(market.data?.closes_ts),
    run,
    picked,
    onPicked: setPicked,
    versions: detail.data?.versions ?? [],
    latest: detail.data?.latest_version ?? null,
    attachment: attached(),
  }
}

export type StrategyChoice = ReturnType<typeof useStrategyChoice>

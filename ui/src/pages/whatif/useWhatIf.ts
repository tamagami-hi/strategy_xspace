import { useState } from 'react'
import { ApiError } from '../../api/client'
import { useReplayControl } from '../../api/queries/replay'
import { usePutWhatIf } from '../../api/queries/whatif'
import type { WhatIfAsked, WhatIfRefusedReason } from '../../api/types/whatif'
import { istTime } from '../../format/time'
import { type KeptReplay, replayStore } from '../../replay/replayStore'
import { type ReplaySession, useReplaySession } from '../../replay/useReplaySession'
import { type Question, startOf } from '../../whatif/address'
import { BEGAN_ANEW, CLOSED_TODAY } from '../../whatif/live/liveWords'
import { isSaidByTheLines, refusalOf, refusedWords } from '../../whatif/words'

function isOf(kept: KeptReplay | null, { date, underlying }: Question): kept is KeptReplay {
  return kept !== null && kept.session.date === date && kept.session.underlying === underlying
}

export function wouldClose(kept: KeptReplay | null, question: Question | null): string | null {
  if (kept === null || kept.session.live !== undefined) {
    return null
  }
  const { date, underlying, attached, whatIf, source = 'seconds' } = kept.session
  const legs = kept.view.state?.book?.legs.length ?? 0
  const isTheSameDay = question !== null && isOf(kept, question) && question.source === source
  if (attached === null && legs === 0 && (whatIf !== undefined || isTheSameDay)) {
    return null
  }
  const held = attached !== null ? ` with ${attached}` : legs > 0 ? ' with the trades you placed by hand' : ''
  return `Your replay of ${date}, ${underlying},${held} is open. Starting here closes it.`
}

function inWords(error: Error | null) {
  const isClosed = error instanceof ApiError && error.code === 'live_not_open' && error.details.at(0)?.code === 'closed'
  return isClosed ? new Error(CLOSED_TODAY) : error
}

function isOfTheDay(one: ReplaySession, other: ReplaySession) {
  return one.date === other.date && one.underlying === other.underlying
}

export function useWhatIf() {
  const replay = useReplaySession()
  const control = useReplayControl()
  const put = usePutWhatIf()
  const [problem, setProblem] = useState<Error | null>(null)
  const [refused, setRefused] = useState<WhatIfRefusedReason | null>(null)
  const [starting, setStarting] = useState(false)
  const session = replay.session ?? replay.live

  const begin = async (question: Question, seed: number | undefined, olderRule: number | null) => {
    const { date, underlying, source } = question
    await replay.open({ replay: { date, underlying, ...(source === 'candles' ? { source } : {}) }, attached: null, plan: null })
    const kept = replayStore.kept()
    const ts = startOf(question)
    if (!isOf(kept, question) || ts === null) {
      return
    }
    const { id, grid } = kept.session
    if (ts < grid.first_ts || ts >= grid.last_ts) {
      throw new Error(`This day runs from ${istTime(grid.first_ts)} to ${istTime(grid.last_ts)}, so nothing starts at ${question.minute}.`)
    }
    await control.mutateAsync({ id, control: { action: 'seek', ts } })
    const setting = await put.mutateAsync({ id, asked: seed === undefined ? {} : { seed } })
    replayStore.begin(id, { question, setting, olderRule })
  }

  const said = (reason: WhatIfRefusedReason, question: Question, wish: string) =>
    new Error(`${wish} ${question.date} at ${question.minute}: ${refusedWords(reason)}.`)

  const run = async (work: () => Promise<void>, toProblem: (error: unknown) => Error | null) => {
    setProblem(null)
    setRefused(null)
    setStarting(true)
    try {
      await work()
    } catch (error) {
      setProblem(toProblem(error))
    } finally {
      setStarting(false)
    }
  }

  const start = (question: Question, seed?: number, olderRule: number | null = null) =>
    run(
      () => begin(question, seed, olderRule),
      (error) => {
        const reason = refusalOf(error)
        return reason === null ? (error as Error) : said(reason, question, 'Nothing starts on')
      },
    )

  const follow = ({ underlying, date }: Pick<Question, 'underlying' | 'date'>) =>
    run(
      async () => {
        const before = replayStore.kept()?.session
        await replay.open({ replay: { date, underlying, source: 'live' }, attached: null, plan: null })
        const opened = replayStore.kept()?.session
        if (opened?.live === undefined || opened.underlying !== underlying || opened.date !== date) {
          return
        }
        const setting = opened.live.what_if ?? (await put.mutateAsync({ id: opened.id, asked: {} }))
        const question: Question = { underlying, date, minute: istTime(setting.start_ts), source: 'seconds' }
        replayStore.begin(opened.id, { question, setting, olderRule: null })
        if (before?.live?.snapshot === false && before.id !== opened.id && isOfTheDay(before, opened)) {
          replayStore.say(BEGAN_ANEW)
        }
      },
      (error) => {
        const reason = refusalOf(error)
        if (reason === 'too_early') {
          return null
        }
        return reason === null ? (error as Error) : new Error(`Nothing is drawn for ${underlying} yet: ${refusedWords(reason)}.`)
      },
    )

  const ask = async (asked: WhatIfAsked) => {
    const begun = session?.whatIf
    if (session === null || begun === undefined) {
      return
    }
    setProblem(null)
    try {
      const setting = await put.mutateAsync({ id: session.id, asked })
      setRefused(null)
      replayStore.begin(session.id, { ...begun, setting })
    } catch (error) {
      const reason = refusalOf(error)
      setRefused(reason)
      setProblem(reason === null ? (error as Error) : isSaidByTheLines(reason) ? null : said(reason, begun.question, 'Nothing new is drawn on'))
    }
  }

  return {
    session: replay.session,
    begun: replay.session?.whatIf ?? null,
    live: replay.live,
    note: replay.note,
    problem: inWords(replay.problem ?? problem),
    refused,
    busy: starting || replay.busy,
    asking: put.isPending && !starting,
    start,
    follow,
    ask,
  }
}

export type WhatIf = ReturnType<typeof useWhatIf>

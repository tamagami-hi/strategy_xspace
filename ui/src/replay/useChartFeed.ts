import { useCallback, useEffect, useRef, useState } from 'react'
import { readBars, readSeries, readSpot } from '../api/queries/replay'
import type { BarRow, Instrument, Timeframe } from '../api/types/replay'
import type { LinePoint, PriceChartHandle } from '../charts/PriceChart'
import { fieldOf, seriesLine, splitAt } from './chartData'
import type { Frame } from './stream'
import type { ReplaySession } from './useReplaySession'

export interface ChartChoice {
  security: Instrument | null
  timeframe: Timeframe | 'second'
}

export type Drawn = { points: LinePoint[] } | { bars: BarRow[]; source: string; timeframe: Timeframe }

type Follows = 'stream' | 'tail' | 'nothing'

function followsOf({ security, timeframe }: ChartChoice): Follows {
  if (timeframe !== 'second') {
    return 'nothing'
  }
  return security === null ? 'stream' : 'tail'
}

export function useChartFeed(session: ReplaySession, choice: ChartChoice) {
  const handle = useRef<PriceChartHandle>(null)
  const [drawn, setDrawn] = useState<Drawn>({ points: [] })
  const chosen = useRef(choice)
  const tail = useRef<LinePoint[]>([])
  const follows = useRef<Follows>('stream')
  useEffect(() => {
    chosen.current = choice
  })

  const drawLine = useCallback(
    async (security: Instrument, position: number) => {
      const { grid, date } = session
      const toTs = chosen.current.security === null ? position : grid.last_ts
      const field = fieldOf(security)
      const reply = await readSeries({ security: security.security_id, date, field, fromTs: grid.first_ts, toTs })
      const [shown, rest] = splitAt(seriesLine(reply, field, grid.gaps), position)
      tail.current = rest
      setDrawn({ points: shown })
    },
    [session],
  )

  const reload = useCallback(
    async (position: number) => {
      const { security, timeframe } = chosen.current
      tail.current = []
      follows.current = followsOf(chosen.current)
      try {
        const shown = security ?? (await readSpot(session.underlying, session.spotKind, session.date))
        if (timeframe === 'second') {
          await drawLine(shown, position)
        } else {
          const { bars, source } = await readBars(shown.security_id, session.date, timeframe)
          setDrawn({ bars, source, timeframe })
        }
      } catch (error) {
        follows.current = follows.current === 'tail' ? 'nothing' : follows.current
        setDrawn({ points: [] })
        throw error
      }
    },
    [drawLine, session],
  )

  const takeFrame = useCallback(({ view, points }: Frame) => {
    if (view.chartHeld) {
      return
    }
    if (follows.current === 'stream') {
      handle.current?.append(points)
    }
    if (follows.current === 'tail' && view.state) {
      const [due, rest] = splitAt(tail.current, view.state.ts)
      tail.current = rest
      handle.current?.append(due)
    }
  }, [])

  return { handle, drawn, reload, takeFrame }
}

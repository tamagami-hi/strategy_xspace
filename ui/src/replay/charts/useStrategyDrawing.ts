import { type RefObject, useEffect, useMemo } from 'react'
import type { ChartTheme } from '../../charts/chartTheme'
import type { LevelBook } from '../levelBook'
import { candleStart } from './candles'
import { lineColour } from './conditionLayer'
import { conditionLinesOf, conditionMarksOf, placedMarks } from './conditionLines'
import { freeLevelsOf } from './freeLevels'
import { lastAtOrBefore } from './sorted'
import type { Layers, Style } from './layouts'
import type { PaneChart } from './paneChart'
import type { PaneLevels } from './paneLevels'

export interface LegendLine {
  key: string
  title: string
  colour: string
  value: number | null
  live: boolean
}

interface Drawing {
  chart: RefObject<PaneChart | null>
  book: LevelBook
  levels: PaneLevels
  position: number
  origin: number
  width: number
  layers: Layers
  shown: ReadonlySet<string>
  style: Style
  theme: ChartTheme
  shownAt: number | null
}

export function useStrategyDrawing({ chart, book, levels, position, origin, width, layers, shown, style, theme, shownAt }: Drawing): LegendLine[] {
  const lines = useMemo(
    () => conditionLinesOf(book, levels.lines, position, (ts) => candleStart(ts, origin, width), shown),
    [book, levels.lines, position, origin, width, shown],
  )

  useEffect(() => {
    const startOf = (ts: number) => candleStart(ts, origin, width)
    const free = layers.levels ? freeLevelsOf(book, levels.free, position, startOf) : []
    const boxes = layers.boxes ? levels.boxes : []
    const marks = placedMarks(conditionMarksOf(book, levels.lines, lines, position), startOf)
    chart.current?.setStrategy({ boxes, free, position, origin, width, showBoxes: layers.boxes, lines, marks, pnl: levels.pnl })
  }, [lines, levels, book, position, origin, width, layers.boxes, layers.levels, style])

  return useMemo(
    () =>
      lines.flatMap((line) => {
        if (line.role === 'rung') {
          return []
        }
        const point = shownAt === null ? line.points.at(-1) : lastAtOrBefore(line.points, shownAt, (each) => each.ts)
        return [{ key: line.key, title: line.label, colour: lineColour(theme, line.slot), value: point?.value ?? null, live: point?.live ?? false }]
      }),
    [lines, theme, shownAt],
  )
}

import { type IChartApi, type ISeriesApi, LineSeries, type SeriesMarker, type Time } from 'lightweight-charts'
import type { ChartTheme } from '../../charts/chartTheme'
import { chartTime } from '../../charts/chartTime'
import type { ConditionLine, ConditionMark } from './conditionLines'

const FIRST_SLOT = 6
const RUNG_SLOT = 1
const LINE_WIDTH = 2
const RUNG_WIDTH = 1

export interface ConditionLayer {
  draw: (lines: readonly ConditionLine[]) => void
  setTheme: (theme: ChartTheme) => void
}

export function lineColour(theme: ChartTheme, at: number) {
  return theme.series[(FIRST_SLOT + at) % theme.series.length]
}

export function rungColour(theme: ChartTheme, rung: number) {
  return theme.series[(RUNG_SLOT + rung) % theme.series.length]
}

function datum(point: ConditionLine['points'][number], colour: string, theme: ChartTheme) {
  const time = chartTime(point.ts)
  const shown = point.rung === undefined ? colour : rungColour(theme, point.rung)
  return point.value === null ? { time } : { time, value: point.value, color: point.live ? shown : theme.muted }
}

export function conditionMarkers(marks: readonly ConditionMark[], theme: ChartTheme): SeriesMarker<Time>[] {
  return marks.map((mark) => ({
    time: chartTime(mark.ts) as Time,
    position: 'atPriceMiddle' as const,
    price: mark.value,
    shape: 'circle' as const,
    color: mark.spent ? theme.muted : theme.accent,
  }))
}

export function createConditionLayer(chart: IChartApi, theme: ChartTheme): ConditionLayer {
  let held = new Map<string, ISeriesApi<'Line'>>()
  let drawn: readonly ConditionLine[] = []
  let colours = theme

  function data(line: ConditionLine, at: number, points: ConditionLine['points']) {
    const colour = line.role === 'rung' ? colours.muted : lineColour(colours, at)
    return points.map((point) => datum(line.role === 'rung' ? { ...point, live: true } : point, colour, colours))
  }

  function paint(lines: readonly ConditionLine[], before: ReadonlyMap<string, ConditionLine>) {
    lines.forEach((line, at) => {
      const series = held.get(line.key)
      const last = before.get(line.key)?.points ?? []
      const from = last.length - 1
      if (series !== undefined && from >= 0 && line.points.length > from && line.points[from].ts === last[from].ts) {
        data(line, at, line.points.slice(from)).forEach((point) => series.update(point))
        return
      }
      series?.applyOptions({ color: line.role === 'rung' ? colours.muted : lineColour(colours, at) })
      series?.setData(data(line, at, line.points))
    })
  }

  return {
    draw(lines) {
      const wanted = new Set(lines.map((line) => line.key))
      for (const [key, series] of held) {
        if (!wanted.has(key)) {
          chart.removeSeries(series)
        }
      }
      held = new Map(
        lines.map((line) => {
          const series =
            held.get(line.key) ??
            chart.addSeries(LineSeries, {
              lineWidth: line.role === 'rung' ? RUNG_WIDTH : LINE_WIDTH,
              priceLineVisible: false,
              lastValueVisible: line.role !== 'line' && line.role !== 'level',
              crosshairMarkerVisible: false,
              title: line.label,
            })
          return [line.key, series]
        }),
      )
      const before = new Map(drawn.map((line) => [line.key, line]))
      drawn = lines
      paint(lines, before)
    },
    setTheme(next) {
      colours = next
      paint(drawn, new Map())
    },
  }
}

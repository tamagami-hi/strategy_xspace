import { type IChartApi, type ISeriesApi, LineSeries, type SeriesMarker, type Time } from 'lightweight-charts'
import type { ChartTheme } from '../../charts/chartTheme'
import { chartTime } from '../../charts/chartTime'
import type { ConditionLine, ConditionMark } from './conditionLines'

const FIRST_SLOT = 6
const LINE_WIDTH = 2

export interface ConditionLayer {
  draw: (lines: readonly ConditionLine[]) => void
  setTheme: (theme: ChartTheme) => void
}

export function lineColour(theme: ChartTheme, at: number) {
  return theme.series[(FIRST_SLOT + at) % theme.series.length]
}

function datum(point: ConditionLine['points'][number], colour: string, muted: string) {
  const time = chartTime(point.ts)
  return point.value === null ? { time } : { time, value: point.value, color: point.live ? colour : muted }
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

  function paint(lines: readonly ConditionLine[]) {
    lines.forEach((line, at) => {
      const series = held.get(line.key)
      const colour = lineColour(colours, at)
      series?.applyOptions({ color: colour })
      series?.setData(line.points.map((point) => datum(point, colour, colours.muted)))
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
              lineWidth: LINE_WIDTH,
              priceLineVisible: false,
              lastValueVisible: line.role === 'trailing_line' || line.role === 'entry_line',
              crosshairMarkerVisible: false,
              title: line.label,
            })
          return [line.key, series]
        }),
      )
      drawn = lines
      paint(lines)
    },
    setTheme(next) {
      colours = next
      paint(drawn)
    },
  }
}

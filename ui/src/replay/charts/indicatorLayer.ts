import { type IChartApi, type IPriceLine, type ISeriesApi, LineSeries, LineStyle } from 'lightweight-charts'
import type { ChartTheme } from '../../charts/chartTheme'
import { chartTime } from '../../charts/chartTime'
import type { LineAt } from './candles'
import { type IndicatorLine, LADDER_TITLE, VWAP_TITLE, isLadderEma, ladderShade } from './indicatorLines'

const OVERSOLD = 30
const OVERBOUGHT = 70
const OSCILLATOR_SHARE = 0.28
const OSCILLATOR_RANGE = { priceRange: { minValue: 0, maxValue: 100 } }
const OSCILLATOR_MARGINS = { scaleMargins: { top: 0.04, bottom: 0.04 } }
const LINE_WIDTH = 1
const LADDER_WIDTH = 2

interface Held {
  series: ISeriesApi<'Line'>
  slot: number
  sent: number
  lastTs: number | null
  levels: readonly IPriceLine[]
}

function datum({ ts, value }: LineAt) {
  return value === null ? { time: chartTime(ts) } : { time: chartTime(ts), value }
}

function carriesOn({ sent, lastTs }: Held, points: readonly LineAt[]) {
  return sent > 0 && points.length >= sent && points[sent - 1].ts === lastTs
}

function styleOf(title: string) {
  if (isLadderEma(title)) {
    return LineStyle.Dotted
  }
  return title.startsWith('BB ') && !title.endsWith('mid') ? LineStyle.Dashed : LineStyle.Solid
}

function colourOf(title: string, slot: number, theme: ChartTheme) {
  return ladderShade(title, theme.sequential) ?? theme.series[slot % theme.series.length]
}

function lineOptions(line: IndicatorLine, theme: ChartTheme) {
  return {
    title: line.title,
    color: colourOf(line.title, line.slot, theme),
    lineWidth: (line.title === LADDER_TITLE ? LADDER_WIDTH : LINE_WIDTH) as 1 | 2,
    lineStyle: styleOf(line.title),
    lastValueVisible: line.pane === 1 || line.title === VWAP_TITLE,
    priceLineVisible: false,
    crosshairMarkerVisible: false,
    ...(line.pane === 1 ? { autoscaleInfoProvider: () => OSCILLATOR_RANGE } : {}),
  }
}

export function createIndicatorLayer(chart: IChartApi, box: HTMLElement, theme: ChartTheme) {
  const held = new Map<string, Held>()
  let colours = theme

  function added(line: IndicatorLine): Held {
    const series = chart.addSeries(LineSeries, lineOptions(line, colours), line.pane)
    if (line.pane === 0) {
      return { series, slot: line.slot, sent: 0, lastTs: null, levels: [] }
    }
    series.priceScale().applyOptions(OSCILLATOR_MARGINS)
    const levels = [OVERSOLD, OVERBOUGHT].map((price) =>
      series.createPriceLine({ price, color: colours.muted, lineWidth: 1, lineStyle: LineStyle.Dotted, axisLabelVisible: true, title: '' }),
    )
    const height = Math.round(box.clientHeight * OSCILLATOR_SHARE)
    if (height > 0) {
      chart.panes()[1]?.setHeight(height)
    }
    return { series, slot: line.slot, sent: 0, lastTs: null, levels }
  }

  function draw(lines: readonly IndicatorLine[], fresh: boolean) {
    const wanted = new Set(lines.map((line) => line.title))
    for (const [title, each] of held) {
      if (!wanted.has(title)) {
        chart.removeSeries(each.series)
        held.delete(title)
      }
    }
    for (const line of lines) {
      const known = held.get(line.title)
      const each = known ?? added(line)
      if (fresh || known === undefined || !carriesOn(known, line.points)) {
        each.series.setData(line.points.map(datum))
      } else {
        line.points.slice(each.sent - 1).forEach((point) => each.series.update(datum(point)))
      }
      held.set(line.title, { ...each, sent: line.points.length, lastTs: line.points.at(-1)?.ts ?? null })
    }
  }

  function setTheme(next: ChartTheme) {
    colours = next
    for (const [title, each] of held) {
      each.series.applyOptions({ color: colourOf(title, each.slot, next) })
      each.levels.forEach((level) => level.applyOptions({ color: next.muted }))
    }
  }

  return { draw, setTheme }
}

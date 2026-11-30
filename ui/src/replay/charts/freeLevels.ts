import { type IChartApi, type ISeriesApi, LineSeries, LineType } from 'lightweight-charts'
import type { LevelDef } from '../../api/types/replay'
import type { ChartTheme } from '../../charts/chartTheme'
import { chartTime } from '../../charts/chartTime'
import { type LevelBook, stepsOf } from '../levelBook'

const PAISE_PER_RUPEE = 100
const FREE_ROLES: readonly string[] = [
  'judged',
  'reentry',
  'noted',
  'momentum',
  'range_stop',
  'range_high',
  'range_low',
  'high_trigger',
  'low_trigger',
  'max_loss',
  'max_profit',
  'hybrid',
]
const FIRST_SLOT = 4

export interface FreeLevel {
  key: string
  title: string
  points: { ts: number; value: number | null }[]
}

export function isFree(def: LevelDef) {
  return FREE_ROLES.includes(def.role)
}

export function freeLevelsOf(book: LevelBook, defs: readonly LevelDef[], position: number, startOf: (ts: number) => number): FreeLevel[] {
  return defs.flatMap((def) => {
    const steps = stepsOf(book, def.key).filter((step) => step.ts <= position)
    if (steps.length === 0) {
      return []
    }
    const byStart = new Map<number, number | null>()
    for (const step of steps) {
      byStart.set(startOf(step.ts), step.value === null ? null : step.value / PAISE_PER_RUPEE)
    }
    const last = steps.at(-1)?.value
    const end = startOf(position)
    if (last !== null && last !== undefined && !byStart.has(end)) {
      byStart.set(end, last / PAISE_PER_RUPEE)
    }
    const points = [...byStart].map(([ts, value]) => ({ ts, value })).toSorted((left, right) => left.ts - right.ts)
    return [{ key: def.key, title: def.label, points }]
  })
}

export interface FreeLevelLayer {
  draw: (levels: readonly FreeLevel[]) => void
  setTheme: (theme: ChartTheme) => void
}

export function createFreeLevels(chart: IChartApi, theme: ChartTheme): FreeLevelLayer {
  let held = new Map<string, ISeriesApi<'Line'>>()
  let colours = theme
  const colourAt = (at: number) => colours.series[(FIRST_SLOT + at) % colours.series.length]

  return {
    draw(levels) {
      const wanted = new Set(levels.map((level) => level.key))
      for (const [key, series] of held) {
        if (!wanted.has(key)) {
          chart.removeSeries(series)
        }
      }
      held = new Map(
        levels.map((level, at) => {
          const series =
            held.get(level.key) ??
            chart.addSeries(LineSeries, {
              lineType: LineType.WithSteps,
              lineWidth: 1,
              priceLineVisible: false,
              lastValueVisible: false,
              crosshairMarkerVisible: false,
              title: level.title,
            })
          series.applyOptions({ color: colourAt(at) })
          series.setData(level.points.map(({ ts, value }) => (value === null ? { time: chartTime(ts) } : { time: chartTime(ts), value })))
          return [level.key, series]
        }),
      )
    },
    setTheme(next) {
      colours = next
      ;[...held.values()].forEach((series, at) => series.applyOptions({ color: colourAt(at) }))
    },
  }
}

import type { IPrimitivePaneRenderer } from 'lightweight-charts'
import type { ChartTheme } from '../../charts/chartTheme'
import { rootFontPixels } from '../../charts/figures'
import type { PathLineName } from '../../api/types/whatif'
import type { LevelLook, TimedLevels } from './levels'

type Target = Parameters<IPrimitivePaneRenderer['draw']>[0]
export type Scope = Parameters<Parameters<Target['useMediaCoordinateSpace']>[0]>[0]
export type Point = { x: number; y: number } | null

export interface Look {
  colour: string
  rem: number
  dash: readonly number[]
  alpha?: number
}

export interface Place {
  x: (ts: number) => number
  y: (level: number) => number | null
}

export const HAIR_REM = 0.0625
export const SOLID: readonly number[] = []
const LINE_REM = 0.125
const REAL_REM = 0.1875
const CLOSEST_REM = 0.078125
const ASIDE = 0.3

export type LineName = PathLineName | 'real'

export function lineLook(name: LineName, { loss, gain, series, text, muted }: ChartTheme): Look {
  const looks: Record<LineName, Look> = {
    lower: { colour: loss, rem: LINE_REM, dash: SOLID },
    normal: { colour: text, rem: LINE_REM, dash: SOLID },
    upper: { colour: gain, rem: LINE_REM, dash: SOLID },
    added: { colour: series[3], rem: LINE_REM, dash: [0.5, 0.1875, 0.125, 0.1875] },
    real: { colour: muted, rem: REAL_REM, dash: SOLID },
  }
  return looks[name]
}

export function closestLook(slot: number, { closest }: Pick<ChartTheme, 'closest'>, lift: 'none' | 'this' | 'another' = 'none'): Look {
  return { colour: closest[slot], rem: lift === 'this' ? REAL_REM : CLOSEST_REM, dash: SOLID, alpha: lift === 'another' ? ASIDE : 1 }
}

export function movedLook(isMiddle: boolean, { series }: Pick<ChartTheme, 'series'>): Look {
  return { colour: series[4], rem: isMiddle ? LINE_REM : HAIR_REM, dash: isMiddle ? SOLID : [0.25, 0.125] }
}

export function levelLook(look: LevelLook, { text, soft }: ChartTheme): Look {
  const looks: Record<LevelLook, Look> = {
    peak: { colour: text, rem: HAIR_REM, dash: SOLID },
    still: { colour: soft, rem: LINE_REM, dash: [0.125, 0.1875] },
    pivot: { colour: soft, rem: HAIR_REM, dash: [0.125, 0.25] },
  }
  return looks[look]
}

export function stroke({ context }: Scope, points: readonly Point[], { colour, rem, dash, alpha = 1 }: Look) {
  const root = rootFontPixels()
  context.beginPath()
  points.forEach((point, at) => {
    if (point !== null) {
      const isJoined = at > 0 && points[at - 1] !== null
      context[isJoined ? 'lineTo' : 'moveTo'](point.x, point.y)
    }
  })
  context.strokeStyle = colour
  context.globalAlpha = alpha
  context.lineWidth = rem * root
  context.lineJoin = 'round'
  context.setLineDash(dash.map((part) => part * root))
  context.stroke()
  context.globalAlpha = 1
}

export function strokeLevels(scope: Scope, { minutes, levels }: TimedLevels, { x, y }: Place, look: Look) {
  const points = levels.map((level, at): Point => {
    const top = level === null ? null : y(level)
    return top === null ? null : { x: x(minutes[at]), y: top }
  })
  stroke(scope, points, look)
}

export function rightOf({ context, mediaSize }: Scope, start: number, paint: () => void) {
  context.save()
  context.beginPath()
  context.rect(start, 0, mediaSize.width - start, mediaSize.height)
  context.clip()
  paint()
  context.restore()
}

import type { DayRow, EquityPoint } from '../api/types'

function known(points: readonly EquityPoint[]) {
  return points.findLastIndex((point) => point.equity_paise !== null) + 1
}

export function curveStop(points: readonly EquityPoint[]): EquityPoint | null {
  return points[known(points)] ?? null
}

export function lastDrawn(points: readonly EquityPoint[]): EquityPoint | null {
  return points[known(points) - 1] ?? null
}

export function drawnPart(points: readonly EquityPoint[]): EquityPoint[] {
  return points.slice(0, known(points))
}

export function dailyCurve(days: readonly Pick<DayRow, 'date' | 'kept' | 'net_pnl_paise'>[]): EquityPoint[] {
  let equity: number | null = 0
  return days
    .filter((day) => day.kept)
    .map(({ date, net_pnl_paise: net }) => {
      equity = equity === null || net === null ? null : equity + net
      return { date, equity_paise: equity }
    })
}

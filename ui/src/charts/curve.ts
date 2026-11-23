import type { EquityPoint } from '../api/types'

function known(points: readonly EquityPoint[]) {
  return points.findLastIndex((point) => point.equity_paise !== null) + 1
}

export function curveStop(points: readonly EquityPoint[]): EquityPoint | null {
  return points[known(points)] ?? null
}

export function drawnPart(points: readonly EquityPoint[]): EquityPoint[] {
  return points.slice(0, known(points))
}

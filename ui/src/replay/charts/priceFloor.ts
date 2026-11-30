import type { AutoscaleInfo } from 'lightweight-charts'
import type { ChartSource } from './source'

const FLOORS: Partial<Record<ChartSource['kind'], number>> = {
  spot: 0.005,
  future: 0.005,
  security: 0.005,
  vix: 0.05,
  atm_straddle: 0.1,
  straddle: 0.1,
  ce: 0.1,
  pe: 0.1,
  atm_iv: 0.1,
  ce_iv: 0.1,
  pe_iv: 0.1,
}

export function floorOf(source: ChartSource): number | null {
  return FLOORS[source.kind] ?? null
}

export function floored(found: AutoscaleInfo | null, fraction: number | null): AutoscaleInfo | null {
  if (found === null || fraction === null || found.priceRange === null) {
    return found
  }
  const { minValue, maxValue } = found.priceRange
  const middle = (minValue + maxValue) / 2
  const least = Math.abs(middle) * fraction
  if (maxValue - minValue >= least) {
    return found
  }
  return { ...found, priceRange: { minValue: middle - least / 2, maxValue: middle + least / 2 } }
}

import type { Metrics } from '../../api/types'
import type { Unknowns } from '../../api/types/unknowns'
import { isOpen, metricOf } from '../../results/Tiles'
import { leftOutLabel } from '../../results/leftOutLabel'
import { NO_BASIS, type TileLine, metricTile } from '../../results/tileViews'

export const NET: TileLine = ['net_pnl', 'Net P&L', 'days']
export const GROSS: TileLine = ['gross_pnl', 'Gross P&L', 'days']
export const TRADES: TileLine = ['trades', 'Trades', 'trades']

export type Tone = 'gain' | 'loss' | 'unknown'

export interface Figure {
  label: string
  value: string
  basis: string
  tone?: Tone
  more: string[]
}

export function isUnknown(metrics: Metrics, key: string) {
  const metric = metricOf(metrics, key)
  return metric !== undefined && isOpen(metric)
}

export function figureOf(line: TileLine, metrics: Metrics, unknown?: Unknowns): Figure {
  const tile = metricTile(line, metrics, { ...NO_BASIS, unknown })
  const leftOut = line[0] === NET[0] ? leftOutLabel(metrics) : undefined
  return {
    label: tile.label,
    value: tile.value,
    basis: leftOut === undefined ? tile.sample : `${tile.sample} · ${leftOut}`,
    tone: isUnknown(metrics, line[0]) ? 'unknown' : tile.tone,
    more: (tile.more ?? []).filter((text): text is string => text !== null),
  }
}

import type { Metric, Metrics } from '../../api/types'
import { causesLine } from '../../format/causes'
import { counted } from '../../format/counts'
import { tradeWord } from '../../format/positions'
import { formatRupees } from '../../format/rupees'
import { UNKNOWN } from '../../format/unknown'
import { SLIPPAGE_UNSET, type TileView, metricOf } from '../Tiles'
import { percentOf } from '../summary/words'
import type { TileBasis } from '../tileViews'

const MET = 'slippage_measured'
const CHARGED = 'slippage_pct'
const GAINED = 'Below zero, so it added to the profit: the prices met were better than the prices seen'

function paiseOf(metric: Metric | undefined) {
  return typeof metric?.value === 'number' ? metric.value : null
}

function splitText(met: number, charged: number | null) {
  const taken = charged === null ? 'no percentage is set' : `${formatRupees(charged)} charged by the percentage`
  return `${formatRupees(met)} met at the fills, ${taken}`
}

export function slippageFacts(metrics: Metrics, basis: TileBasis): TileView[] {
  const met = paiseOf(metricOf(metrics, MET))
  const unset = metrics.labels.includes(SLIPPAGE_UNSET)
  const charged = unset ? null : paiseOf(metricOf(metrics, CHARGED))
  const total = met === null || (charged === null && !unset) ? null : met + (charged ?? 0)
  const gross = paiseOf(metrics.gross_pnl)
  const trades = metrics.trades.value
  const word = tradeWord(metrics)
  const cause = causesLine(basis.unknown, met === null ? MET : CHARGED)
  const lacking = total === null ? [cause] : []
  const view = (label: string, value: string | null, sample: string, tip: string): TileView => ({
    label,
    value: value ?? UNKNOWN,
    tone: value === null ? 'unknown' : undefined,
    sample,
    more: lacking,
    tip,
  })
  const share = total === null || gross === null || gross <= 0 ? null : percentOf(total / gross)
  const shareView = view(
    'Share of the profit before charges',
    share,
    gross !== null && gross <= 0 ? 'there was no profit before charges to share' : '',
    'All the slippage over the profit at the prices filled.',
  )
  const all = view(
    'Slippage in all',
    total === null ? null : formatRupees(total),
    total === null || met === null ? '' : splitText(met, charged),
    'The spread and delay met at the fills, and the slippage percentage charged on top.',
  )
  const none = share === null && total !== null && gross !== null
  const why = total !== null && gross === null ? { more: [causesLine(basis.unknown, 'gross_pnl')] } : {}
  const shared = none ? { ...shareView, value: 'none', tone: undefined } : { ...shareView, ...why }
  return [
    total !== null && total < 0 ? { ...all, more: [GAINED] } : all,
    view(
      `For an average ${word.slice(0, -1)}`,
      total === null || !trades ? null : formatRupees(total / trades),
      counted(trades, word),
      `All the slippage over the number of ${word}.`,
    ),
    shared,
  ]
}

export interface ChargePart {
  part: string
  paise: number | null
  share: string
}

export function chargeParts(metrics: Metrics): ChargePart[] {
  const value: unknown = metricOf(metrics, 'charges_by_component')?.value
  if (typeof value !== 'object' || value === null) {
    return []
  }
  const parts = Object.entries(value as Record<string, number | null>)
  const total = parts.some(([, paise]) => paise === null) ? null : parts.reduce((sum, [, paise]) => sum + (paise ?? 0), 0)
  return parts
    .filter(([, paise]) => paise !== 0)
    .map(([part, paise]) => ({ part, paise, share: paise === null || !total ? '' : percentOf(paise / total) }))
    .toSorted((left, right) => (right.paise ?? Infinity) - (left.paise ?? Infinity))
}

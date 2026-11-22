import type { Metric } from '../../api/types'
import type { SlippageAnalysis } from '../../api/types/slippage'
import { counted } from '../../format/counts'
import { formatRupees } from '../../format/rupees'
import { UNKNOWN, known } from '../../format/unknown'
import { SLIPPAGE_UNSET, type TileView, valueText } from '../Tiles'

const SHARE_PLACES = 3

export function shareText(share: number | null) {
  return known(share, (value) => `${(value * 100).toFixed(SHARE_PLACES)}%`)
}

function tile(label: string, metric: Metric, units: string, tip: string, more: (string | null)[] = []): TileView {
  return { label, value: valueText(metric), sample: counted(metric.n, units), more, tip }
}

function money(metric: Metric) {
  return metric.value === null ? UNKNOWN : formatRupees(metric.value)
}

function percentageTile(analysis: SlippageAnalysis): TileView {
  const unset = analysis.labels.includes(SLIPPAGE_UNSET)
  const { percentage, percentage_entries: entries, percentage_exits: exits } = analysis
  return {
    label: 'What the percentage takes',
    value: unset ? 'unset' : money(percentage),
    sample: unset ? 'no slippage percentage in this view' : counted(percentage.n, 'fills in its scope'),
    more: unset ? [] : [`entries ${money(entries)}, exits ${money(exits)}`],
    tip: "The view's slippage percentage of each premium, on the same fills, for comparison.",
  }
}

export function slippageTiles(analysis: SlippageAnalysis): TileView[] {
  const share = analysis.share_of_premium
  return [
    tile(
      'Measured slippage',
      analysis.total,
      'fills',
      "Each fill against its seen price: the decision second's LTP, or a leg's first trade of the day.",
    ),
    tile(
      'The spread, against the mid',
      analysis.against_mid,
      'fills',
      "Each fill against its decision second's mid: half the spread it crossed, and any move by its fill second.",
    ),
    tile('Per trade', analysis.per_trade, 'trades', "A trade's entry and exit slippage, averaged over the trades.", [
      analysis.unknown_trades > 0 ? `${counted(analysis.unknown_trades, 'trades')} with no seen price left out` : null,
    ]),
    tile('Per fill', analysis.per_fill, 'fills', 'The measured slippage averaged over the fills with a price.'),
    tile('On entries', analysis.entries, 'entry fills', 'The measured slippage of the fills that opened a trade.'),
    tile('On exits', analysis.exits, 'exit fills', 'The measured slippage of the fills that closed a trade.'),
    {
      label: 'Share of premium',
      value: shareText(share.value),
      sample: counted(share.n, 'fills'),
      tip: 'The measured slippage over the premium those fills traded.',
    },
    percentageTile(analysis),
  ]
}

function after(seconds: number, whose: string) {
  return seconds === 0 ? `at ${whose} decision second` : `${seconds} s after ${whose} decision`
}

export function delayText(delays: SlippageAnalysis['fill_delays'], run: number) {
  const set = `This run fills each order at the touch ${after(run, 'its')}`
  if (delays.length === 0) {
    return `${set}.`
  }
  if (delays.length === 1 && delays[0].seconds === run) {
    return `${set}, and every fill did.`
  }
  const each = delays.map((delay) => `${counted(delay.fills, 'fills')} ${after(delay.seconds, 'the')}`)
  return `${set}. Fills met the touch: ${each.join('; ')}; a later one waited for a missing second or for OI.`
}

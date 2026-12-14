import type { Metric } from '../../api/types'
import type { SlippageAnalysis, SlippageParts } from '../../api/types/slippage'
import { counted } from '../../format/counts'
import { formatRupees } from '../../format/rupees'
import { UNKNOWN, known } from '../../format/unknown'
import { SLIPPAGE_UNSET, type TileView, valueText } from '../Tiles'

const SHARE_PLACES = 3

export const SPREAD_TIP =
  "What crossing the book cost at the decision second: its ask less the seen price for a buy, the seen price less its bid for a sale."

export const DELAY_TIP =
  "How far the price moved while the order waited: the fill less the decision second's ask for a buy, its bid less the fill for a sale, over the fill delay and any wait for OI; 0 at a delay of 0."

export function shareText(share: number | null) {
  return known(share, (value) => `${(value * 100).toFixed(SHARE_PLACES)}%`)
}

function tile(label: string, metric: Metric, units: string, tip: string, more: (string | null)[] = []): TileView {
  return { label, value: valueText(metric), sample: counted(metric.n, units), more, tip }
}

function partsLine(parts: SlippageParts) {
  return `spread ${valueText(parts.spread)}, delay ${valueText(parts.delay)}`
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
  const { share_of_premium: share, split } = analysis
  return [
    tile(
      'Measured slippage',
      analysis.total,
      'fills',
      "Each fill against its seen price, the decision second's LTP or a leg's first trade of the day: the spread plus the delay.",
    ),
    tile('The spread', split.total.spread, 'fills', SPREAD_TIP),
    tile('The delay', split.total.delay, 'fills', DELAY_TIP),
    tile('Per trade', analysis.per_trade, 'trades', "A trade's entry and exit slippage, averaged over the trades.", [
      partsLine(split.per_trade),
      analysis.unknown_trades > 0 ? `${counted(analysis.unknown_trades, 'trades')} with no seen price left out` : null,
    ]),
    tile('Per fill', analysis.per_fill, 'fills', 'The measured slippage averaged over the fills with a price.', [
      partsLine(split.per_fill),
    ]),
    tile('On entries', analysis.entries, 'entry fills', 'The measured slippage of the fills that opened a trade.', [
      partsLine(split.entries),
    ]),
    tile('On exits', analysis.exits, 'exit fills', 'The measured slippage of the fills that closed a trade.', [
      partsLine(split.exits),
    ]),
    {
      label: 'Share of premium',
      value: shareText(share.value),
      sample: counted(share.n, 'fills'),
      tip: 'The measured slippage over the premium those fills traded.',
    },
    {
      label: 'Past the displayed size',
      value: shareText(analysis.past_displayed.value),
      sample: counted(analysis.past_displayed.n, 'fills with a size shown'),
      tip: 'The share of fills whose quantity was more than the size shown at their touch. Each still filled whole at the touch: the book is not walked, so these fills read better than the market would give.',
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

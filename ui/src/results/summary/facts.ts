import type { Metric, Metrics } from '../../api/types'
import { countText, counted } from '../../format/counts'
import { tradeWord } from '../../format/positions'
import { BROKERAGE_FLOOR, EXCL_BROKERAGE, type TileView, metricOf } from '../Tiles'
import { type TileBasis, type TileLine, metricTile } from '../tileViews'
import { FROM_THE_START, numberIn, percentOf, shortDayName, wholeRupees } from './words'

const RANGE_PLACES = 1
const RATIO_PLACES = 2

export interface Fact {
  label: string
  value: string
  tone?: TileView['tone']
  meaning: string[]
  tip?: string
}

interface Shown {
  value: string
  tone?: TileView['tone']
  meaning: string[]
}

export type Range = readonly (number | null)[]

interface Asked {
  metrics: Metrics
  basis: TileBasis
  range: Range | null
  withYear: boolean
}

function numberOf(metrics: Metrics, key: string) {
  const value: unknown = metricOf(metrics, key)?.value
  return numberIn(value) ? value : null
}

function netShown({ metrics }: Asked): Shown | null {
  const net = numberOf(metrics, 'net_pnl')
  if (net === null) {
    return null
  }
  const average = numberOf(metrics, 'expectancy_trade')
  const word = tradeWord(metrics)
  const over = `Over ${counted(metrics.trades.value, word)} in ${counted(metrics.days_total.value, 'trading days')}`
  const floored = metrics.labels.includes(BROKERAGE_FLOOR)
  const most = floored ? 'at most ' : ''
  const brokerage = metrics.labels.includes(EXCL_BROKERAGE)
    ? 'Brokerage is not in it'
    : floored
      ? 'Some of the brokerage is not known'
      : null
  const each = average === null ? null : `${most}${wholeRupees(average)} for an average ${word.slice(0, -1)}`
  return {
    value: `${most}${wholeRupees(net)}`,
    tone: net > 0 ? 'gain' : net < 0 ? 'loss' : undefined,
    meaning: [over, each, brokerage].filter((line) => line !== null),
  }
}

function winShown({ metrics }: Asked): Shown | null {
  const rate = numberOf(metrics, 'win_rate')
  if (rate === null) {
    return null
  }
  const won = metrics.avg_win.n
  const lost = metrics.avg_loss.n
  const even = metrics.win_rate.n - won - lost
  const rest = even > 0 ? `, ${countText(even)} came out even` : ''
  return { value: percentOf(rate), meaning: [`${counted(won, tradeWord(metrics))} won, ${countText(lost)} lost${rest}`] }
}

function sidesShown({ metrics }: Asked): Shown | null {
  if (numberOf(metrics, 'win_rate') === null) {
    return null
  }
  const win = numberOf(metrics, 'avg_win')
  const loss = numberOf(metrics, 'avg_loss')
  const value = `${win === null ? 'no win' : wholeRupees(win)} / ${loss === null ? 'no loss' : wholeRupees(loss)}`
  if (win === null || loss === null) {
    return { value, meaning: [] }
  }
  const even = percentOf(-loss / (win - loss), 0)
  return {
    value,
    meaning: [
      -loss > win
        ? `A loss is bigger than a win, so the win rate has to stay above ${even}`
        : `A win is bigger than a loss, so a win rate above ${even} makes money`,
    ],
  }
}

function factorShown({ metrics }: Asked): Shown | null {
  const factor = numberOf(metrics, 'profit_factor')
  if (factor === null) {
    return null
  }
  const value = factor.toFixed(RATIO_PLACES)
  return { value, meaning: [`₹${value} won for every ₹1 lost`] }
}

function spanOf({ episode }: Metric, withYear: boolean) {
  if (!episode?.trough) {
    return null
  }
  return `${episode.start ? shortDayName(episode.start, withYear) : FROM_THE_START} to ${shortDayName(episode.trough, withYear)}`
}

function fallShown({ metrics, basis, withYear }: Asked): Shown | null {
  const depth = numberOf(metrics, 'max_drawdown')
  if (depth === null) {
    return null
  }
  if (depth === 0) {
    return { value: wholeRupees(0), meaning: ['It never fell below an earlier peak'] }
  }
  const share = basis.capitalPaise === null ? null : `${percentOf(depth / basis.capitalPaise)} of capital`
  const recovery = metrics.max_drawdown.episode?.recovery
  return {
    value: wholeRupees(-depth),
    tone: 'loss',
    meaning: [
      [share, spanOf(metrics.max_drawdown, withYear)].filter((part) => part !== null).join(', '),
      recovery ? `Won back by ${shortDayName(recovery, withYear)}` : 'Not won back yet',
    ],
  }
}

function rangeLine(range: Range | null) {
  if (range === null) {
    return []
  }
  const [low, high] = range.map((bound) => (bound === null ? null : bound.toFixed(RANGE_PLACES)))
  if (low === null) {
    return [`Could really be anything up to ${high}`]
  }
  return [high === null ? `Could really be anything from ${low} up` : `Could really be anywhere from ${low} to ${high}`]
}

function sharpeShown({ metrics, range }: Asked): Shown | null {
  const sharpe = numberOf(metrics, 'sharpe')
  if (sharpe === null) {
    return null
  }
  return { value: sharpe.toFixed(RATIO_PLACES), meaning: ['Yearly return against its ups and downs', ...rangeLine(range)] }
}

function calmarShown({ metrics }: Asked): Shown | null {
  const calmar = numberOf(metrics, 'calmar')
  if (calmar === null) {
    return null
  }
  const value = calmar.toFixed(RATIO_PLACES)
  return { value, meaning: [`Yearly profit is ${value} times the biggest fall`] }
}

function runsShown({ metrics }: Asked): Shown | null {
  const won = numberOf(metrics, 'streak_win_trades')
  const lost = numberOf(metrics, 'streak_loss_trades')
  return won === null || lost === null
    ? null
    : { value: `${won} / ${lost}`, meaning: ['Most wins in a row, most losses in a row'] }
}

const FACTS: readonly (readonly [label: string, line: TileLine, shown: (asked: Asked) => Shown | null])[] = [
  ['Net profit', ['net_pnl', 'Net profit', 'days'], netShown],
  ['Win rate', ['win_rate', 'Win rate', 'trades'], winShown],
  ['Average win and loss', ['payoff_ratio', 'Average win and loss', 'trades'], sidesShown],
  ['Profit factor', ['profit_factor', 'Profit factor', 'trades'], factorShown],
  ['Biggest fall', ['max_drawdown', 'Biggest fall', 'days'], fallShown],
  ['Sharpe ratio', ['sharpe', 'Sharpe ratio', 'days'], sharpeShown],
  ['Calmar ratio', ['calmar', 'Calmar ratio', 'days'], calmarShown],
  ['Winning and losing runs', ['streak_win_trades', 'Winning and losing runs', 'trades'], runsShown],
]

export function factsOf(metrics: Metrics, basis: TileBasis, range: Range | null, withYear = false): Fact[] {
  return FACTS.map(([label, line, shown]) => {
    const { value, tone, tip, more } = metricTile(line, metrics, basis)
    const cause = (more ?? []).filter((text): text is string => Boolean(text) && metricOf(metrics, line[0])?.value === null)
    return { label, tip, ...(shown({ metrics, basis, range, withYear }) ?? { value, tone, meaning: cause }) }
  })
}

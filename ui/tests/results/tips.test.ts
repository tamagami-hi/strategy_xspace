import { describe, expect, it } from 'vitest'
import { ENGINE_SECTIONS } from '../../src/results/categories'
import { BROKERAGE_FLOOR, EXCL_BROKERAGE } from '../../src/results/Tiles'
import { DELAY_TIP, SPREAD_TIP, slippageTiles } from '../../src/results/slippage/slippageTiles'
import { BY_LEG_NOTE, BY_POSITION_NOTE } from '../../src/format/positions'
import { TIPS, TRADE_FIGURES } from '../../src/results/tips'
import { metricTiles } from '../../src/results/tileViews'
import type { SlippageAnalysis } from '../../src/api/types/slippage'
import { SLIPPAGE, metrics } from './fixtures'

function tipOf(key: string, labels: string[] = []) {
  return metricTiles([[key, key, 'days']], { ...metrics(0, 1), labels })[0].tip
}

describe('the tooltips, each on its number’s own basis', () => {
  it('says gross P&L is at the fill prices, the measured slippage inside it', () => {
    expect(tipOf('gross_pnl')).toBe(
      'What the view made at the prices filled, so the slippage met at the fills is inside it; before the charges and the slippage percentage.',
    )
  })

  it('says the day averages are over every session, and the intraday drawdown falls from a peak of any second', () => {
    expect(tipOf('avg_day')).toBe('The average net profit of a day, a day without a trade counted as 0.')
    expect(tipOf('expectancy_day')).toBe('What a day made on average, after costs, a day without a trade counted as 0.')
    expect(tipOf('intraday_max_drawdown')).toBe('The deepest fall of the profit so far from its best, second by second.')
  })

  it('says gain to pain sums the losing months', () => {
    expect(tipOf('gain_to_pain')).toBe('Net profit over the sum of the losing months.')
  })

  it('says brokerage is a floor where no freeze quantity was in force', () => {
    expect(tipOf('charges', [BROKERAGE_FLOOR])).toBe(
      'Brokerage, taxes and exchange charges paid on every fill; brokerage counts one order where no freeze quantity was in force, so it may be more.',
    )
  })

  it('names brokerage among the charges only where the view charged it', () => {
    expect(tipOf('charges')).toBe('Brokerage, taxes and exchange charges paid on every fill.')
    expect(tipOf('charges', [EXCL_BROKERAGE])).toBe(
      'Taxes and exchange charges paid on every fill; this view charged no brokerage.',
    )
  })

  it('gives the measured slippage one name, and names the spread as the spread', () => {
    const listed = ENGINE_SECTIONS.flatMap((section) => section.lines).find(([key]) => key === 'slippage_measured')
    expect(listed?.[1]).toBe('Slippage met at the fills (measured slippage)')
    const tiles = slippageTiles(SLIPPAGE as SlippageAnalysis)
    const labels = tiles.map((tile) => tile.label)
    expect(labels.slice(0, 3)).toEqual(['Measured slippage', 'The spread', 'The delay'])
    expect(labels.filter((label) => /mid/i.test(label))).toEqual([])
    const tip = (label: string) => tiles.find((tile) => tile.label === label)?.tip
    expect(tip('Measured slippage')).toMatch(/the spread plus the delay\.$/)
    expect(tip('The spread')).toBe(SPREAD_TIP)
    expect(tip('The delay')).toBe(DELAY_TIP)
  })

  it('gives the spread and the delay each its basis, against the decision second’s touch', () => {
    expect(SPREAD_TIP).toBe(
      'What crossing the book cost at the decision second: its ask less the seen price for a buy, the seen price less its bid for a sale.',
    )
    expect(DELAY_TIP).toBe(
      "How far the price moved while the order waited: the fill less the decision second's ask for a buy, its bid less the fill for a sale, over the fill delay and any wait for OI; 0 at a delay of 0.",
    )
  })
})

describe('the tips of the trade figures', () => {
  const lines = [...TRADE_FIGURES].map((key) => [key, key, 'trades'] as const)
  const kept = { ...metrics(0, 1), trades_counted: undefined, legs: undefined }

  it('say in full what a trade is in a view counted by whole trade', () => {
    const shown = metricTiles(lines, metrics(0, 1))
    expect(shown.find((tile) => tile.label === 'win_rate')?.tip).toBe(
      'The share of trades that made money. A trade is everything held from the first entry until nothing is left open, all its legs together.',
    )
    for (const tile of shown) {
      expect(tile.tip, tile.label).toBe(`${TIPS[tile.label]} ${BY_POSITION_NOTE}`)
    }
  })

  it('say in full that a view kept by leg counts each leg as a trade of its own', () => {
    const shown = metricTiles(lines, kept)
    expect(shown.find((tile) => tile.label === 'win_rate')?.tip).toBe(
      'The share of trades that made money. Counted by leg: this run was kept before whole trades were counted, so each leg counts as a trade of its own.',
    )
    expect(shown.find((tile) => tile.label === 'trades')?.tip).toBe(
      'Round trips: each leg entered and exited counts once. Counted by leg: this run was kept before whole trades were counted, so each leg counts as a trade of its own.',
    )
    for (const tile of shown) {
      expect(tile.tip, tile.label).toMatch(new RegExp(`${BY_LEG_NOTE.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}$`))
      expect(tile.tip?.replace(BY_LEG_NOTE, ''), tile.label).not.toMatch(/position/)
    }
    expect(TRADE_FIGURES.has('net_pnl')).toBe(false)
  })
})

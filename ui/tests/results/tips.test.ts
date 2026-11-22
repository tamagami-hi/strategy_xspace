import { describe, expect, it } from 'vitest'
import { PERFORMANCE } from '../../src/results/categories'
import { EXCL_BROKERAGE } from '../../src/results/Tiles'
import { slippageTiles } from '../../src/results/slippage/slippageTiles'
import { metricTiles } from '../../src/results/tileViews'
import type { SlippageAnalysis } from '../../src/api/types/slippage'
import { SLIPPAGE, metrics } from './fixtures'

function tipOf(key: string, labels: string[] = []) {
  return metricTiles([[key, key, 'days']], { ...metrics(0, 1), labels })[0].tip
}

describe('the tooltips, each on its number’s own basis', () => {
  it('says gross P&L is at the fill prices, the measured slippage inside it', () => {
    expect(tipOf('gross_pnl')).toBe(
      'What the view made at its fill prices, so the measured slippage is inside it; before the charges and the slippage percentage.',
    )
  })

  it('says gain to pain sums the losing months', () => {
    expect(tipOf('gain_to_pain')).toBe('Net P&L over the sum of the losing months.')
  })

  it('names brokerage among the charges only where the view charged it', () => {
    expect(tipOf('charges')).toBe('Brokerage, taxes and exchange charges paid on every fill.')
    expect(tipOf('charges', [EXCL_BROKERAGE])).toBe(
      'Taxes and exchange charges paid on every fill; this view charged no brokerage.',
    )
  })

  it('gives the measured slippage one name, and names the spread as the spread', () => {
    const costs = PERFORMANCE.find((section) => section.title === 'Costs')
    expect(costs?.lines.find(([key]) => key === 'slippage_measured')?.[1]).toBe('Measured slippage')
    const labels = slippageTiles(SLIPPAGE as SlippageAnalysis).map((tile) => tile.label)
    expect(labels).toContain('Measured slippage')
    expect(labels).toContain('The spread, against the mid')
    expect(labels).not.toContain('Against the mid')
  })
})

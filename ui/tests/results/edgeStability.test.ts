import { describe, expect, it } from 'vitest'
import { cellText } from '../../src/results/AnalysisTables'
import { ITEM_LABELS, figureLine, figureTitle, groupOfFigure, groupOfItem } from '../../src/results/analysisLabels'
import { tableTitle } from '../../src/results/tableLabels'

const GROUP = 'Steady or fading'
const ITEMS = ['mean_per_position_20', 'sharpe_20', 'sharpe_60', 'calmar_20', 'calmar_60'].map(
  (name) => `edge_stability.${name}`,
)
const FIGURES = ['edge_stability_positions', 'edge_stability_sharpe', 'edge_stability_calmar']

describe("the edge's stability over time", () => {
  it('sits with what asks whether it still works, every item, figure and table named', () => {
    for (const key of ITEMS) {
      expect(groupOfItem(key)).toBe(GROUP)
      expect(ITEM_LABELS[key]).toBeDefined()
    }
    for (const name of FIGURES) {
      expect(groupOfFigure(name)).toBe(GROUP)
      expect(figureTitle(name)).not.toBe(name)
      expect(figureLine(name)).not.toBeNull()
    }
    expect(tableTitle('edge_stability_positions')).toBe('The average trade over each 20 days, and so far')
    expect(tableTitle('edge_stability_ratios')).toBe('The Sharpe and Calmar ratio over each 20 and 60 days')
  })

  it('reads its means and their intervals in rupees and its ratios as numbers', () => {
    const table = 'edge_stability_positions'
    expect(cellText(table, 'rolling_mean', { rolling_mean: 123_456 })).toBe('₹1,234.56')
    expect(cellText(table, 'expanding_low', { expanding_low: -5_000 })).toBe('-₹50.00')
    expect(cellText(table, 'rolling_positions', { rolling_positions: 40 })).toBe('40')
    expect(cellText('edge_stability_ratios', 'sharpe_60', { sharpe_60: null })).toBe('unknown')
  })
})

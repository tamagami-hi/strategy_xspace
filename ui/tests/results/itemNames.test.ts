import { describe, expect, it } from 'vitest'
import { ITEM_LABELS } from '../../src/results/analysisLabels'

const MEANS = [
  'permutation.mean_daily_net_pnl',
  'bootstrap.avg_win',
  'bootstrap.avg_loss',
  'bootstrap.expectancy_trade',
  'bootstrap.es_95',
  'edge_stability.mean_per_position_20',
  'conditioning.low',
  'conditioning.mid',
  'conditioning.high',
  'margin.mean_margin',
  'margin.mean_daily_return_on_margin',
  'entry.dte0_less_dte1',
  'exits.premium_captured',
  'triggers.re_entry_net_pnl',
  'triggers.adjustment_net_pnl',
  'holding.over_holding_on',
]
const TESTS_OF_A_MEAN = ['sign_tests.wilcoxon', 'stability.cusum']
const RETIRED_MEANS = ['tail.return_on_margin']

describe("the name of a report's figure", () => {
  it('says average of a mean and of nothing else', () => {
    const said = Object.keys(ITEM_LABELS).filter((key) => /average/i.test(ITEM_LABELS[key]))
    expect(said.toSorted()).toEqual([...MEANS, ...TESTS_OF_A_MEAN, ...RETIRED_MEANS].toSorted())
  })

  it('names the two totals of the days with a forecast as one net profit each', () => {
    expect(ITEM_LABELS['conditioning.raw']).toBe('Net profit of the days with a forecast, size as run')
    expect(ITEM_LABELS['conditioning.targeted']).toBe('Net profit of the days with a forecast, size following the market')
  })

  it('names a count for what it counts', () => {
    expect(ITEM_LABELS['conditional.regimes']).toBe('Kinds of market compared')
    expect(ITEM_LABELS['options.pnl_by_vix_rank']).toBe('Trades placed by India VIX rank')
    expect(ITEM_LABELS['options.pnl_by_atm_iv_rank']).toBe('Trades placed by option volatility rank')
  })

  it('names the rupees the slippage percentage took, not the percentage', () => {
    expect(ITEM_LABELS['attribution.pct_slippage']).toBe('Slippage charged by the percentage')
  })
})

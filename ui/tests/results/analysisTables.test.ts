import { describe, expect, it } from 'vitest'
import { cellText } from '../../src/results/AnalysisTables'
import { columnTitle, shownColumns, tableTitle } from '../../src/results/tableLabels'

describe("an analysis's tables", () => {
  it('reads a table by its name in words, a known one by what it holds', () => {
    expect(tableTitle('clustering_forecast')).toBe('Volatility forecast, day by day')
    expect(tableTitle('some_new_table')).toBe('Some new table')
  })

  it('puts what a row is first, leaves its ids out and reads each column in words', () => {
    expect(shownColumns(['avg_win', 'label', 'regime', 'risk_free_rate_id', 'sharpe'])).toEqual(['regime', 'label', 'avg_win', 'sharpe'])
    expect(['avg_win', 'forward_paise', 'mean_dte', 'sd_net_pnl'].map(columnTitle)).toEqual([
      'Average win',
      'Forward',
      'Mean DTE',
      'Spread of net P&L',
    ])
  })

  it.each<[table: string, column: string, row: Record<string, number | string | boolean | null>, text: string]>([
    ['regimes_hmm_conditional', 'avg_loss', { avg_loss: null }, 'unknown'],
    ['regimes_hmm_conditional', 'net_pnl', { net_pnl: 2171563 }, '₹21,715.63'],
    ['regimes_hmm_transitions', 'share', { share: 0.9333333 }, '93.3%'],
    ['regimes_hmm_transitions', 'count', { count: 14 }, '14'],
    ['regimes_hmm_conditional', 'regime', { regime: 'regimes_hmm' }, 'regimes hmm'],
    ['regimes_hmm_conditional', 'label', { label: 'turbulent' }, 'turbulent'],
    ['clustering_forecast', 'date', { date: '2026-10-30' }, '2026-10-30'],
    ['clustering_forecast', 'garch', { garch: 12.28761 }, '12.29'],
    ['attribution_days', 'delta', { delta: -12345 }, '-₹123.45'],
    ['attribution_book', 'delta', { delta: -0.123456 }, '-0.1235'],
    ['attribution_book', 'ts', { ts: Date.parse('2026-10-30T09:20:01+05:30') }, '2026-10-30 09:20:01'],
    ['montecarlo', 'value', { measure: 'final_pnl', value: 5000 }, '₹50.00'],
    ['montecarlo', 'value', { measure: 'loss_streak', value: 5 }, '5'],
    ['bootstrap', 'low', { metric: 'win_rate', low: 0.4 }, '40%'],
    ['snooping', 'superior', { superior: true }, 'yes'],
    ['snooping', 'superior', { superior: false }, 'no'],
    ['walk_forward', 'parameters', { parameters: '{"stop_pct": 25}' }, 'stop pct 25'],
  ])('reads %s, %s in its own words', (table, column, row, text) => {
    expect(cellText(table, column, row)).toBe(text)
  })
})

import { describe, expect, it } from 'vitest'
import { cellText, columnsOf } from '../../src/results/AnalysisTables'
import { EDGE_GROUP, figureTitle, groupAbout, itemLabel } from '../../src/results/analysisLabels'
import { columnTitle, shownColumns, tableTitle } from '../../src/results/tableLabels'

describe("an analysis's tables", () => {
  it('reads a table by its name in words, a known one by what it holds', () => {
    expect(tableTitle('clustering_forecast')).toBe('Volatility forecast, day by day')
    expect(tableTitle('some_new_table')).toBe('Some new table')
    expect(tableTitle('options_variance_premium')).toBe('Variance premium, position by position')
  })

  it('names the loss-follows-loss check in words', () => {
    expect(tableTitle('dependence_follows')).toBe('The day after a loss and after a win')
    expect(itemLabel('dependence.loss_follows_loss')).toBe('Loss follows loss: after a loss less after a win')
    expect(figureTitle('dependence_follows')).toBe('Loss follows loss')
  })

  it('describes the edge group by the bootstrap, the tests kept for older reports', () => {
    expect(groupAbout(EDGE_GROUP)).toBe("The bootstrap's intervals; an older report also holds the worker's tests of the mean day.")
  })

  it('puts what a row is first, leaves its ids out and reads each column in words', () => {
    expect(shownColumns(['avg_win', 'label', 'regime', 'risk_free_rate_id', 'sharpe'])).toEqual(['regime', 'label', 'avg_win', 'sharpe'])
    expect(columnTitle('ci_low')).toBe('CI low')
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
    ['margin_days', 'margin', { margin: 15_242_500 }, '₹1,52,425.00'],
    ['margin_days', 'span', { span: 9_002_500 }, '₹90,025.00'],
    ['margin_days', 'elm', { elm: 6_240_000 }, '₹62,400.00'],
    ['margin_days', 'premium', { premium: 0 }, '₹0.00'],
    ['margin_days', 'net_pnl', { net_pnl: -60_000 }, '-₹600.00'],
    ['margin_days', 'margin', { margin: null }, 'unknown'],
    ['margin_days', 'note', { note: '' }, ''],
    ['margin_days', 'peak_ts', { peak_ts: Date.parse('2026-11-04T14:05:00+05:30') }, '2026-11-04 14:05:00'],
    ['margin_days', 'files', { files: 'nsccl.20261104.i1' }, 'nsccl.20261104.i1'],
    ['margin_files', 'file', { file: 'F_AEL_OPT_CONTRACTS_04112026.csv.gz' }, 'F_AEL_OPT_CONTRACTS_04112026.csv.gz'],
    ['margin_files', 'days', { days: 2 }, '2'],
    ['montecarlo', 'value', { measure: 'final_pnl', value: 5000 }, '₹50.00'],
    ['montecarlo', 'value', { measure: 'loss_streak', value: 5 }, '5'],
    ['bootstrap', 'low', { metric: 'win_rate', low: 0.4 }, '40%'],
    ['snooping', 'superior', { superior: true }, 'yes'],
    ['snooping', 'superior', { superior: false }, 'no'],
    ['charts_mae_mfe', 'credit', { credit: 1_170_000 }, '₹11,700.00'],
    ['charts_mae_mfe', 'mae', { mae: -585_000 }, '-₹5,850.00'],
    ['charts_mae_mfe', 'mae_pct_of_credit', { mae_pct_of_credit: -50 }, '-50'],
    ['options_variance_premium', 'exit_ts', { exit_ts: Date.parse('2026-11-04T15:30:00+05:30') }, '2026-11-04 15:30:00'],
    ['options_variance_premium', 'exit_ts', { exit_ts: null }, 'unknown'],
    ['options_rank_buckets', 'ci_low', { ci_low: -250_050 }, '-₹2,500.50'],
    ['options_rank_buckets', 'mean_net_pnl', { mean_net_pnl: null }, 'unknown'],
    ['options_rank_buckets', 'positions', { positions: 14 }, '14'],
    ['charts_breakdowns', 'ci_high', { ci_high: 12_345 }, '₹123.45'],
    ['charts_breakdowns', 'count', { count: 9 }, '9'],
    ['conditional', 'ci_low', { ci_low: -10_050 }, '-₹100.50'],
    ['regimes_hmm_conditional', 'ci_high', { ci_high: 20_000 }, '₹200.00'],
    ['walk_forward', 'parameters', { parameters: '{"stop_pct": 25}' }, 'stop pct 25'],
  ])('reads %s, %s in its own words', (table, column, row, text) => {
    expect(cellText(table, column, row)).toBe(text)
  })

  it('sizes each column to its longest text over every row, so no row scrolled to moves it', () => {
    const file = 'F_AEL_OPT_CONTRACTS_04112026.csv.gz'
    const columns = columnsOf('margin_files', [
      { file: 'a.csv', days: 2 },
      { file, days: 12 },
    ])
    expect(columns.map(({ key, rem, text }) => [key, rem, text])).toEqual([
      ['file', Math.ceil(file.length * 0.55 + 1.5), 'line'],
      ['days', 4, undefined],
    ])
  })

  it('wraps a column of words longer than the widest line, at that width', () => {
    const [note] = columnsOf('margin_days', [{ note: 'a reason in words '.repeat(6) }])
    expect([note.rem, note.text]).toEqual([24, 'wrap'])
  })
})

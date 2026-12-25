import { describe, expect, it } from 'vitest'
import { cellText, columnsOf } from '../../src/results/AnalysisTables'
import { EDGE_GROUP, figureTitle, groupAbout, itemLabel } from '../../src/results/analysisLabels'
import { columnTitle, shownColumns, tableTitle } from '../../src/results/tableLabels'

describe("an analysis's tables", () => {
  it('reads a table by its name in words, a known one by what it holds', () => {
    expect(tableTitle('clustering_forecast')).toBe('The market’s expected move, day by day')
    expect(tableTitle('some_new_table')).toBe('Some new table')
    expect(tableTitle('options_variance_premium')).toBe('Variance sold and what came, trade by trade')
    expect(tableTitle('exits_stop_sweep')).toBe('What another stop would have made')
    expect(tableTitle('walk_forward_plateau')).toBe('How each setting did, window by window')
  })

  it('names the loss-follows-loss check in words', () => {
    expect(tableTitle('dependence_follows')).toBe('The next traded day, after a loss and after a win')
    expect(itemLabel('dependence.loss_follows_loss')).toBe('How much likelier a loss is after a loss')
    expect(figureTitle('dependence_follows')).toBe('Do losses come in a row?')
  })

  it('describes what luck could do by the days drawn again, the tests kept for older reports', () => {
    expect(groupAbout(EDGE_GROUP)).toBe(
      'How far each figure could be, with the days drawn again; an older report also tests the average day.',
    )
  })

  it('puts what a row is first, leaves its ids out and reads each column in words', () => {
    expect(shownColumns(['avg_win', 'label', 'regime', 'risk_free_rate_id', 'sharpe'])).toEqual(['regime', 'label', 'avg_win', 'sharpe'])
    expect(columnTitle('ci_low')).toBe('Range low')
    expect(shownColumns(['positions', 'bucket', 'underlying'])).toEqual(['underlying', 'bucket', 'positions'])
    expect(shownColumns(['stopped', 'level'])).toEqual(['level', 'stopped'])
    expect(shownColumns(['net_pnl', 'slippage_pct'])).toEqual(['slippage_pct', 'net_pnl'])
    expect(['avg_win', 'forward_paise', 'mean_dte', 'sd_net_pnl'].map(columnTitle)).toEqual([
      'Average win',
      'Forward',
      'Mean days to expiry',
      'Spread of net profit',
    ])
  })

  it.each<[table: string, column: string, row: Record<string, number | string | boolean | null>, text: string]>([
    ['regimes_hmm_conditional', 'avg_loss', { avg_loss: null }, 'unknown'],
    ['dependence_follows', 'share', { share: 0.4 }, '40%'],
    ['dependence_follows', 'low', { low: 0.1682 }, '16.8%'],
    ['dependence_follows', 'high', { high: 0.6873 }, '68.7%'],
    ['charts_mae_mfe', 'mfe_pct_of_credit', { mfe_pct_of_credit: 61.25 }, '61.25%'],
    ['regimes_hmm_conditional', 'net_pnl', { net_pnl: 2171563 }, '₹21,715.63'],
    ['regimes_markov_conditional', 'mean_net_pnl', { mean_net_pnl: -250_050 }, '-₹2,500.50'],
    ['regimes_markov_conditional', 'share_of_net_pnl', { share_of_net_pnl: 0.25 }, '25%'],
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
    ['charts_mae_mfe', 'mae_pct_of_credit', { mae_pct_of_credit: -50 }, '-50%'],
    ['options_variance_premium', 'exit_ts', { exit_ts: Date.parse('2026-11-04T15:30:00+05:30') }, '2026-11-04 15:30:00'],
    ['options_variance_premium', 'exit_ts', { exit_ts: null }, 'unknown'],
    ['options_rank_buckets', 'ci_low', { ci_low: -250_050 }, '-₹2,500.50'],
    ['options_rank_buckets', 'mean_net_pnl', { mean_net_pnl: null }, 'unknown'],
    ['options_rank_buckets', 'positions', { positions: 14 }, '14'],
    ['charts_breakdowns', 'ci_high', { ci_high: 12_345 }, '₹123.45'],
    ['charts_breakdowns', 'count', { count: 9 }, '9'],
    ['charts_breakdowns', 'first_half_mean', { first_half_mean: -12_345 }, '-₹123.45'],
    ['charts_breakdowns', 'second_half_count', { second_half_count: 4 }, '4'],
    ['charts_breakdowns', 'sign_holds_in_halves', { sign_holds_in_halves: false }, 'no'],
    ['charts_breakdowns', 'sign_holds_in_halves', { sign_holds_in_halves: null }, 'unknown'],
    ['entry_time', 'second_half_mean', { second_half_mean: 25000 }, '₹250.00'],
    ['triggers', 'first_half_mean', { first_half_mean: -50000 }, '-₹500.00'],
    ['conditional', 'ci_low', { ci_low: -10_050 }, '-₹100.50'],
    ['walk_forward', 'parameters', { parameters: '{"stop_pct": 25}' }, 'stop pct 25'],
    ['entry_time', 'mean_net_pnl', { mean_net_pnl: -12345 }, '-₹123.45'],
    ['entry_time', 'low', { low: -50000 }, '-₹500.00'],
    ['entry_time', 'high', { high: 25000 }, '₹250.00'],
    ['entry_time', 'total_net_pnl', { total_net_pnl: null }, 'unknown'],
    ['entry_time', 'small_sample', { small_sample: true }, 'yes'],
    ['entry_dte', 'positions', { positions: 12 }, '12'],
    ['entry_dte_difference', 'difference', { difference: 4200 }, '₹42.00'],
    ['filters', 'total_net_pnl', { total_net_pnl: 90000 }, '₹900.00'],
    ['described', 'total_net_pnl', { total_net_pnl: 90000 }, '₹900.00'],
    ['described', 'low', { low: -1500 }, '-₹15.00'],
    ['exits_shares', 'mae_share', { mae_share: 0.425 }, '42.5%'],
    ['exits_shares', 'captured_share', { captured_share: -0.3 }, '-30%'],
    ['exits_stop_sweep', 'level', { level: 1.5 }, '150%'],
    ['exits_stop_sweep', 'change', { change: -7500 }, '-₹75.00'],
    ['exits_target_sweep', 'level', { level: 0.5 }, '50%'],
    ['exits_target_sweep', 'stopped', { stopped: 3 }, '3'],
    ['exits_stop_sweep', 'best_in_sample', { best_in_sample: true }, 'yes'],
    ['exits_mtm_path', 'mean_open_pnl', { mean_open_pnl: -12_345 }, '-₹123.45'],
    ['exits_mtm_path', 'low', { low: -50_000 }, '-₹500.00'],
    ['exits_mtm_path', 'minute', { minute: 15 }, '15'],
    ['exits_mtm_path', 'positions', { positions: 12 }, '12'],
    ['triggers', 'legs', { legs: 9 }, '9'],
    ['triggers', 'mean_net_pnl', { mean_net_pnl: 1000 }, '₹10.00'],
    ['cost_sensitivity', 'slippage_pct', { slippage_pct: 0.005 }, '0.5%'],
    ['cost_sensitivity', 'slippage_paise', { slippage_paise: 123456 }, '₹1,234.56'],
    ['cost_sensitivity', 'net_pnl', { net_pnl: 500000 }, '₹5,000.00'],
    ['cost_sensitivity', 'low', { low: 100 }, '₹1.00'],
    ['cost_sensitivity', 'share_of_zero', { share_of_zero: 0.8 }, '80%'],
    ['tail_worst_days', 'max_open_loss', { max_open_loss: -2_000_000 }, '-₹20,000.00'],
    ['tail_worst_days', 'margin', { margin: 15_000_000 }, '₹1,50,000.00'],
    ['tail_worst_days', 'mtm_share_of_margin', { mtm_share_of_margin: -0.133 }, '-13.3%'],
    ['walk_forward_plateau', 'chosen', { chosen: true }, 'yes'],
    ['walk_forward_plateau', 'in_sample_objective', { in_sample_objective: 40 }, '40'],
    ['walk_forward', 'in_sample_mean_daily_net_pnl', { in_sample_mean_daily_net_pnl: 3500 }, '₹35.00'],
    ['walk_forward', 'out_of_sample_mean_daily_net_pnl', { out_of_sample_mean_daily_net_pnl: -500 }, '-₹5.00'],
    ['walk_forward', 'efficiency', { efficiency: -0.1428571 }, '-0.1429'],
    ['walk_forward', 'out_of_sample_sessions', { out_of_sample_sessions: 2 }, '2'],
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

export const BREAKDOWN_CHARTS = [
  'charts_dte_weekday',
  'charts_time_of_day',
  'charts_leg',
  'charts_book_mean',
  'charts_direction_mean',
  'charts_holding_mean',
  'charts_weekday_mean',
  'entry_time',
  'entry_dte',
  'filters_vix_percentile',
  'filters_gap_size',
  'events_event_day',
  'events_kind',
  'described_day_shape',
  'described_iv_minus_realised',
  'triggers_exit_reason',
  'triggers_re_entry',
  'triggers_adjustment',
]

export const SECTION_CHARTS: Record<string, readonly string[]> = {
  'Trade statistics': [
    'charts_mae_mfe',
    'exits_mae',
    'exits_premium_captured',
    'exits_mtm_path',
    'exits_stop_sweep',
    'exits_target_sweep',
  ],
  Costs: ['charts_costs', 'cost_sensitivity'],
}

const STORED_CHARTS = ['filters_iv_percentile', 'filters_day_shape', 'filters_iv_minus_realised']

export const PLACED_CHARTS = [...BREAKDOWN_CHARTS, ...Object.values(SECTION_CHARTS).flat(), ...STORED_CHARTS]

export function placedInTabs(name: string) {
  return PLACED_CHARTS.includes(name)
}

export const BREAKDOWN_CHARTS = [
  'charts_dte_weekday',
  'charts_time_of_day',
  'charts_leg',
  'entry_time',
  'entry_dte',
  'filters_iv_percentile',
  'filters_gap_size',
  'filters_day_shape',
  'filters_iv_minus_realised',
  'events_event_day',
  'events_kind',
  'triggers_exit_reason',
  'triggers_re_entry',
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

export const PLACED_CHARTS = [...BREAKDOWN_CHARTS, ...Object.values(SECTION_CHARTS).flat()]

export function placedInTabs(name: string) {
  return PLACED_CHARTS.includes(name)
}

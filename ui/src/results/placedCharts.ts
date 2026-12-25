import { QUESTIONS } from './works/questions'

export const PATH_CHARTS = [
  'exits_mtm_path',
  'charts_mae_mfe',
  'exits_mae',
  'exits_premium_captured',
  'exits_stop_sweep',
  'exits_target_sweep',
]
export const COST_CHARTS = ['charts_costs']
export const SLIPPAGE_CHARTS = ['cost_sensitivity']
export const SIMULATED_CHARTS = ['montecarlo_fan', 'montecarlo_drawdown']
export const FADING_CHARTS = ['edge_stability_positions']
const ASKED_CHARTS = QUESTIONS.flatMap((question) => [question.told?.figure, question.toldByLeg?.figure]).filter(
  (name) => name !== undefined,
)
const STORED_CHARTS = [
  'filters_iv_percentile',
  'filters_day_shape',
  'filters_iv_minus_realised',
  'charts_mae_mfe_credit',
  'charts_time_of_day',
  'charts_leg',
  'charts_dte',
  'charts_weekday',
]
const DRAWN_BY_THE_PAGE = [
  'charts_equity',
  'charts_equity_percent',
  'charts_underwater',
  'charts_calendar',
  'charts_monthly',
  'distribution_histogram',
]

export const PLACED_CHARTS = [
  ...ASKED_CHARTS,
  ...PATH_CHARTS,
  ...COST_CHARTS,
  ...SLIPPAGE_CHARTS,
  ...SIMULATED_CHARTS,
  ...FADING_CHARTS,
  ...STORED_CHARTS,
  ...DRAWN_BY_THE_PAGE,
]

export function placedInTabs(name: string) {
  return PLACED_CHARTS.includes(name)
}

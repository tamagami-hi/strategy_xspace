export interface Objective {
  key: string
  label: string
  direction: 'maximise' | 'minimise'
  basis: string
}

function maximise(key: string, label: string, basis = 'days'): Objective {
  return { key, label, direction: 'maximise', basis }
}

function minimise(key: string, label: string, basis = 'days'): Objective {
  return { key, label, direction: 'minimise', basis }
}

export const COUNTS_TRADES = new Set(['net_pnl_per_lot', 'win_rate', 'payoff_ratio', 'profit_factor', 'expectancy_trade', 'sqn'])

export const OBJECTIVES: Objective[] = [
  maximise('net_pnl', 'Net P&L'),
  maximise('gross_pnl', 'Gross P&L'),
  maximise('net_pnl_per_lot', 'Net P&L per lot', 'lots traded'),
  maximise('win_rate', 'Win rate', 'trades'),
  maximise('payoff_ratio', 'Payoff ratio', 'trades'),
  maximise('profit_factor', 'Profit factor', 'trades'),
  maximise('expectancy_trade', 'Expectancy per trade', 'trades'),
  maximise('expectancy_day', 'Expectancy per day'),
  maximise('sqn', 'System Quality Number', 'trades'),
  maximise('avg_day', 'Average day'),
  maximise('win_days_share', 'Share of winning days', 'days traded'),
  minimise('max_drawdown', 'Maximum drawdown'),
  minimise('max_drawdown_trading_days', 'Longest drawdown, trading days'),
  minimise('max_drawdown_calendar_days', 'Longest drawdown, calendar days'),
  minimise('intraday_max_drawdown', 'Intraday maximum drawdown', 'seconds'),
  maximise('sharpe', 'Sharpe ratio'),
  maximise('sharpe_lo', "Sharpe ratio, Lo's correction"),
  maximise('sortino', 'Sortino ratio'),
  maximise('calmar', 'Calmar ratio'),
  maximise('omega_0', 'Omega at zero'),
  maximise('gain_to_pain', 'Gain-to-pain ratio'),
  maximise('recovery_factor', 'Recovery factor'),
  maximise('ulcer_performance', 'Ulcer performance index'),
  minimise('ulcer_index', 'Ulcer index'),
  maximise('psr_0', 'Probabilistic Sharpe ratio'),
]

export function objectiveOf(key: string) {
  return OBJECTIVES.find((each) => each.key === key)
}

export function objectiveText(objective: Objective) {
  return `${objective.label}, ${objective.direction}`
}

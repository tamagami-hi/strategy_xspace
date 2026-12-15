const TITLES: Record<string, string> = {
  scorecard: 'Scorecard',
  bootstrap: 'Bootstrap intervals',
  permutation: 'Permutation quantiles',
  montecarlo: 'Monte Carlo percentiles',
  montecarlo_fan: 'Equity fan percentiles',
  distribution_qq: 'Q–Q plot points',
  dependence: 'Autocorrelation by lag',
  dependence_follows: 'The day after a loss and after a win',
  clustering_forecast: 'Volatility forecast, day by day',
  stability_rolling: 'Rolling mean and spread, day by day',
  edge_stability_positions: 'Mean P&L per position or leg, rolling and expanding',
  edge_stability_ratios: 'Rolling Sharpe and Calmar, day by day',
  breaks_bocpd: 'Run length, day by day',
  breaks_hindsight: 'Change points in hindsight',
  conditional: 'Results by regime label',
  conditional_transitions: 'Moves between regime labels',
  conditioning_terciles: 'P&L by volatility third',
  conditioning_target: 'Volatility targeted, day by day',
  conditioning_har: 'HAR forecast, day by day',
  regimes_markov: 'Markov regimes, day by day',
  regimes_markov_conditional: 'Results by Markov regime',
  regimes_markov_transitions: 'Moves between Markov regimes',
  regimes_hmm: 'Hidden regimes, day by day',
  regimes_hmm_conditional: 'Results by hidden regime',
  regimes_hmm_transitions: 'Moves between hidden regimes',
  options_rank: 'Volatility rank, day by day',
  options_iv_realised: 'Implied against realised, day by day',
  options_variance_premium: 'Variance premium, position by position',
  options_rank_buckets: 'P&L by volatility rank',
  attribution_days: 'P&L by Greek, day by day',
  attribution_book: 'The book, read by read',
  smile: 'The smile, day by day',
  margin_days: 'Margin, each held day',
  margin_files: 'The files read',
  sizing_curve: 'Growth by size',
  charts_breakdowns: 'Breakdowns',
  charts_mae_mfe: 'MAE and MFE by position',
  walk_forward: 'Walk-forward windows, each with its efficiency',
  snooping: 'Trials tested for snooping',
  sweep_surface: 'Trials by parameter',
  entry_time: 'P&L per position by time of entry',
  entry_dte: 'P&L per position by underlying and days to expiry',
  entry_dte_difference: 'Expiry day less the day before, by underlying',
  filters: 'P&L per position by India VIX percentile at entry and opening gap',
  described: 'P&L per position by the shape of the day and IV less realised',
  events: 'P&L per position on event days and by kind of event',
  exits_shares: 'Open P&L and premium kept over the credit, by quantile',
  exits_stop_sweep: 'A stop at each share of the credit',
  exits_target_sweep: 'A target at each share of the credit',
  exits_mtm_path: 'Mean open P&L by minute from the entry, of the positions still open',
  triggers: 'P&L per leg by exit rule, re-entry and adjustment',
  holding: 'Each adjustment against holding the stopped leg to the position’s own exit',
  cost_sensitivity: 'Net P&L by slippage percentage, charges as run',
  tail_worst_days: 'The five worst days',
  walk_forward_plateau: 'Each window’s grid in sample',
}

const WORDS: Record<string, string> = {
  pnl: 'P&L',
  iv: 'IV',
  atm: 'ATM',
  vix: 'VIX',
  dte: 'DTE',
  pi: 'π',
  sd: 'spread of',
  pct: 'percentage',
  garch: 'GARCH',
  gjr: 'GJR-GARCH',
  egarch: 'EGARCH',
  acf: 'autocorrelation',
  pacf: 'partial autocorrelation',
  avg: 'average',
  ts: 'time',
  span: 'SPAN',
  elm: 'exposure (ELM)',
  sha256: 'SHA-256',
  mae: 'MAE',
  mfe: 'MFE',
  ci: 'CI',
}

const FIRST = [
  'date',
  'underlying',
  'level',
  'slippage_pct',
  'ts',
  'moment',
  'window',
  'trial_index',
  'regime',
  'label',
  'from_label',
  'to_label',
  'sampling',
  'measure',
  'metric',
  'percentile',
  'quantile',
  'breakdown',
  'bucket',
  'lag',
  'trade',
  'position',
  'entry_date',
  'multiple',
  'span',
  'elm',
  'premium',
  'margin',
  'peak_ts',
  'file',
]
const ID = /_id$/
const IN_PAISE = /_paise$/

function capitalised(text: string) {
  return text.charAt(0).toUpperCase() + text.slice(1)
}

export function inWords(code: string) {
  return code
    .replace(IN_PAISE, '')
    .split('_')
    .map((word) => WORDS[word] ?? word)
    .join(' ')
}

export function tableTitle(name: string) {
  return TITLES[name] ?? capitalised(inWords(name))
}

export function columnTitle(column: string) {
  return capitalised(inWords(column))
}

export function shownColumns(columns: string[]) {
  const known = columns.filter((column) => !ID.test(column))
  const first = FIRST.filter((column) => known.includes(column))
  return [...first, ...known.filter((column) => !first.includes(column))]
}

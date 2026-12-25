const TITLES: Record<string, string> = {
  scorecard: 'Scorecard',
  bootstrap: 'Likely ranges, days drawn again',
  permutation: 'Days with won and lost swapped at random, by quantile',
  montecarlo: 'What a bad stretch could look like, by percentile',
  montecarlo_fan: 'The paths the profit could have taken, by percentile',
  distribution_qq: 'Daily profit against a normal spread, point by point',
  dependence: 'How closely days follow one another, by gap',
  dependence_follows: 'The next traded day, after a loss and after a win',
  clustering_forecast: 'The market’s expected move, day by day',
  stability_rolling: 'The average day and its spread, day by day',
  edge_stability_positions: 'The average trade over each 20 days, and so far',
  edge_stability_ratios: 'The Sharpe and Calmar ratio over each 20 and 60 days',
  breaks_bocpd: 'Days since the results last shifted, day by day',
  breaks_hindsight: 'Days the results changed, looking back',
  conditional: 'Results by kind of market',
  conditional_transitions: 'Moves between kinds of market',
  conditioning_terciles: 'The average day by how wild the market was',
  conditioning_target: 'Size following the market, day by day',
  conditioning_har: 'The market’s expected move (HAR), day by day',
  regimes_markov: 'Kinds of market (Markov), day by day',
  regimes_markov_conditional: 'Results by kind of market (Markov)',
  regimes_markov_transitions: 'Moves between kinds of market (Markov)',
  regimes_hmm: 'Kinds of market (hidden Markov), day by day',
  regimes_hmm_conditional: 'Results by kind of market (hidden Markov)',
  regimes_hmm_transitions: 'Moves between kinds of market (hidden Markov)',
  options_rank: 'How high volatility stood, day by day',
  options_iv_realised: 'Volatility sold and what came, day by day',
  options_variance_premium: 'Variance sold and what came, trade by trade',
  options_rank_buckets: 'Net profit by how high volatility stood',
  attribution_days: 'Where the profit came from, day by day',
  attribution_book: 'What was held, read by read',
  smile: 'Volatility by strike, day by day',
  margin_days: 'Margin blocked, each held day',
  margin_files: 'The files read',
  sizing_curve: 'Growth by size',
  charts_breakdowns: 'The average trade, by each question',
  charts_mae_mfe: 'How far each trade went against you and for you',
  walk_forward: 'Walk-forward windows, each with its efficiency',
  snooping: 'Trials tested for snooping',
  sweep_surface: 'Trials by parameter',
  entry_time: 'The average trade by time of entry',
  entry_dte: 'The average trade by underlying and days to expiry',
  entry_dte_difference: 'Expiry day less the day before, by underlying',
  filters: 'The average trade by India VIX at entry and opening gap',
  described: 'The average trade by the shape of the day and volatility sold less what came',
  events: 'The average trade on event days and by kind of event',
  exits_shares: 'How far trades went and premium kept, by quantile',
  exits_stop_sweep: 'What another stop would have made',
  exits_target_sweep: 'What another target would have made',
  exits_mtm_path: 'The path of an average trade, minute by minute',
  triggers: 'The average leg by how it closed, re-entry and adjustment',
  holding: 'Each adjustment against holding the stopped leg to the position’s own exit',
  cost_sensitivity: 'The profit at other slippage percentages, charges as run',
  tail_worst_days: 'The five worst days',
  walk_forward_plateau: 'How each setting did, window by window',
}

const WORDS: Record<string, string> = {
  pnl: 'profit',
  iv: 'option volatility',
  atm: 'at-the-money',
  vix: 'India VIX',
  dte: 'days to expiry',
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
  mae: 'worst open loss (MAE)',
  mfe: 'best open profit (MFE)',
  ci: 'range',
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

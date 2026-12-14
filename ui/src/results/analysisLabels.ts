import { DECISION_FIGURES, DECISION_GROUPS, DECISION_ITEMS, STORED_AS, plateauFigure } from './decisionLabels'

export interface AnalysisGroup {
  name: string
  about: string
  analyses: readonly string[]
}

export const EDGE_ANALYSES = ['permutation', 'sign_tests', 'bootstrap']

export const ANALYSIS_GROUPS: readonly AnalysisGroup[] = [
  {
    name: 'Scorecard',
    about: "The figures that say whether the strategy is worth running: the engine's own, with block bootstrap intervals.",
    analyses: ['scorecard'],
  },
  ...DECISION_GROUPS,
  {
    name: 'Uncertainty',
    about: 'How far the figures could move on other draws of the same days and trades.',
    analyses: ['montecarlo', 'bootstrap'],
  },
  {
    name: 'Distribution and dependence',
    about: 'The shape of the daily P&L, and whether one day says anything about the next.',
    analyses: ['distribution', 'dependence', 'clustering'],
  },
  {
    name: 'Stability and breaks',
    about: 'Whether the P&L behaves the same through the range, where it changed, and whether the edge is fading.',
    analyses: ['stability', 'edge_stability', 'breaks'],
  },
  {
    name: 'Regimes',
    about: 'The result split by the state of the market on each day.',
    analyses: ['conditioning', 'conditional', 'regimes_markov', 'regimes_hmm', 'regimes'],
  },
  {
    name: 'Options',
    about: 'Volatility, the smile, and where the P&L came from in the Greeks.',
    analyses: ['options', 'attribution', 'smile'],
  },
  {
    name: 'Margin',
    about:
      'What the exchange would have blocked for the positions held: exchange margin, latest published parameters, no broker add-ons.',
    analyses: ['margin'],
  },
  { name: 'Sizing', about: 'How much to trade, from the trades as they came.', analyses: ['sizing'] },
  { name: 'Charts', about: "The worker's own drawings of the run.", analyses: ['charts'] },
]

const BOOTSTRAPPED: Record<string, string> = {
  gross_pnl: 'Gross P&L',
  net_pnl: 'Net P&L',
  trades: 'Trades',
  days_traded: 'Days traded',
  pi: 'Share of days traded, π',
  win_rate: 'Win rate',
  avg_win: 'Average win',
  avg_loss: 'Average loss',
  profit_factor: 'Profit factor',
  expectancy_trade: 'Expectancy per trade',
  best_day: 'Best day',
  worst_day: 'Worst day',
  es_95: 'Expected shortfall, 95%',
  max_drawdown: 'Maximum drawdown',
  max_drawdown_trading_days: 'Maximum drawdown, trading days',
  sharpe: 'Sharpe',
  sortino: 'Sortino',
  calmar: 'Calmar',
  psr_0: 'Probabilistic Sharpe against zero',
  min_trl: 'Minimum track record length',
}

const MOMENTS: Record<string, string> = { open: 'at the open', entry: 'at the entry', close: 'at the close' }
const SMILE: Record<string, string> = { risk_reversal: 'Risk reversal', butterfly: 'Butterfly', slope: 'Smile slope' }

function smileLabels() {
  return Object.fromEntries(
    Object.entries(SMILE).flatMap(([measure, name]) =>
      Object.entries(MOMENTS).map(([moment, when]) => [`smile.${measure}_${moment}`, `${name} ${when}, median`]),
    ),
  )
}

export const ITEM_LABELS: Record<string, string> = {
  'scorecard.net_pnl': 'Net P&L',
  'scorecard.sharpe': 'Sharpe, block bootstrap 95% interval',
  'scorecard.calmar': 'Calmar, block bootstrap 95% interval',
  'scorecard.max_drawdown': 'Maximum drawdown',
  'scorecard.psr_0': 'Probabilistic Sharpe against zero',
  'scorecard.min_trl': 'Minimum track record length',
  'scorecard.sessions': 'Sessions run',
  'scorecard.enough_data': 'Enough data',
  'permutation.p_value': 'Mean daily net P&L, permutation p-value',
  'permutation.mean_daily_net_pnl': 'Mean daily net P&L',
  'sign_tests.wilcoxon': 'Daily net P&L above zero, Wilcoxon signed-rank',
  'sign_tests.win_rate': 'Win rate above half, sign test',
  ...Object.fromEntries(
    Object.entries(BOOTSTRAPPED).map(([key, name]) => [`bootstrap.${key}`, `${name}, bootstrap 95% interval`]),
  ),
  'montecarlo.resampled.max_drawdown': 'Maximum drawdown, trades resampled',
  'montecarlo.resampled.loss_streak': 'Longest losing streak, trades resampled',
  'montecarlo.resampled.final_pnl': 'Final P&L, trades resampled',
  'montecarlo.ruin': 'Risk of ruin, Monte Carlo',
  'montecarlo.days.max_drawdown': 'Maximum drawdown, days resampled in blocks',
  'montecarlo.days.loss_streak': 'Longest run of losing days, days resampled in blocks',
  'montecarlo.days.final_pnl': 'Final P&L, days resampled in blocks',
  'montecarlo.days.ruin': 'Risk of ruin, days resampled in blocks',
  'distribution.shapiro_wilk': 'Normality of the daily P&L, Shapiro–Wilk',
  'distribution.anderson_darling': 'Normality of the daily P&L, Anderson–Darling',
  'dependence.ljung_box': 'Autocorrelation of the daily P&L, Ljung–Box',
  'dependence.acf_1': 'Autocorrelation at one day',
  'dependence.pacf_1': 'Partial autocorrelation at one day',
  'dependence.loss_after_loss': 'Share of losing days after a losing day',
  'dependence.loss_after_win': 'Share of losing days after a winning day',
  'dependence.loss_follows_loss': 'Loss follows loss: after a loss less after a win',
  'clustering.pnl.arch_lm': 'Volatility clustering of the P&L, ARCH-LM',
  'clustering.pnl.mcleod_li': 'Volatility clustering of the P&L, McLeod–Li',
  'clustering.underlying.arch_lm': 'Volatility clustering of the underlying, ARCH-LM',
  'clustering.underlying.mcleod_li': 'Volatility clustering of the underlying, McLeod–Li',
  'clustering.garch': 'GARCH(1,1) of the underlying',
  'clustering.gjr': 'GJR-GARCH of the underlying',
  'clustering.egarch': 'EGARCH of the underlying',
  'stability.adf': 'Stationarity of the cumulative P&L, augmented Dickey–Fuller',
  'stability.kpss': 'Stationarity of the cumulative P&L, KPSS',
  'stability.cusum': 'Stability of the mean, CUSUM',
  'edge_stability.mean_per_position_20': 'Mean net P&L per position or leg, last 20 sessions',
  'edge_stability.sharpe_20': 'Sharpe, last 20 sessions',
  'edge_stability.sharpe_60': 'Sharpe, last 60 sessions',
  'edge_stability.calmar_20': 'Calmar, last 20 sessions',
  'edge_stability.calmar_60': 'Calmar, last 60 sessions',
  'breaks.bocpd.pnl': 'Change points in the P&L, Bayesian online',
  'breaks.bocpd.underlying': 'Change points in the underlying, Bayesian online',
  'breaks.pelt': 'Change points in the P&L, PELT',
  'breaks.binseg': 'Change points in the P&L, binary segmentation',
  'conditioning.low': 'Daily net P&L in the low-volatility third',
  'conditioning.mid': 'Daily net P&L in the middle third',
  'conditioning.high': 'Daily net P&L in the high-volatility third',
  'conditioning.raw': 'Daily net P&L, unconditioned',
  'conditioning.targeted': 'Daily net P&L, volatility targeted',
  'conditioning.har': 'Realised volatility forecast, HAR',
  'conditional.regimes': 'Daily net P&L by regime label',
  'regimes.markov': 'Regimes, Markov switching',
  'regimes.hmm': 'Regimes, hidden Markov model',
  'options.iv_minus_realised': 'Implied less realised volatility',
  'options.variance_premium': 'Variance risk premium',
  'options.iv_minus_realised_hold': 'Implied less realised volatility over each hold',
  'options.variance_premium_hold': 'Variance risk premium over each hold',
  'options.vix_rank': 'India VIX rank',
  'options.vix_percentile': 'India VIX percentile',
  'options.atm_iv_rank': 'At-the-money IV rank',
  'options.atm_iv_percentile': 'At-the-money IV percentile',
  'options.pnl_by_vix_rank': 'Net P&L by India VIX rank, positions ranked',
  'options.pnl_by_atm_iv_rank': 'Net P&L by at-the-money IV rank, positions ranked',
  'attribution.delta': 'Delta P&L',
  'attribution.gamma': 'Gamma P&L',
  'attribution.theta': 'Theta P&L',
  'attribution.vega': 'Vega P&L',
  'attribution.execution': 'Execution P&L',
  'attribution.residual': 'Residual P&L',
  'attribution.unread': 'P&L on seconds not read',
  'attribution.pct_slippage': 'Percentage slippage',
  'attribution.charges': 'Charges',
  'attribution.net_pnl': 'Net P&L',
  'attribution.residual_share': 'Residual as a share of gross',
  'attribution.coverage': 'Seconds read',
  ...smileLabels(),
  'margin.peak_margin': 'Peak margin',
  'margin.peak_margin_share_of_capital': 'Peak margin, share of the capital',
  'margin.mean_margin': 'Mean margin',
  'margin.return_on_peak_margin': 'Return on the peak margin',
  'margin.return_on_peak_margin_annualised': 'Return on the peak margin, annualised',
  'margin.mean_daily_return_on_margin': 'Mean daily return on margin',
  'margin.max_drawdown_on_peak_margin': 'Maximum drawdown over the peak margin',
  'margin.sharpe_on_peak_margin': 'Sharpe on the peak margin',
  'margin.days_margin_above_capital': 'Days of margin above the capital',
  'margin.peak_margin_known_days': 'Peak margin, known days only',
  'margin.peak_margin_share_of_capital_known_days': 'Peak margin, known days only, share of the capital',
  'margin.return_on_peak_margin_known_days': "Whole net P&L over the known days' peak margin",
  'margin.days_held': 'Days held',
  'margin.days_unknown': 'Days of unknown margin',
  'sizing.kelly_discrete': 'Kelly fraction, from the win rate and payoff',
  'sizing.kelly_continuous': 'Kelly fraction, from the mean and variance',
  'sizing.kelly_empirical': 'Kelly fraction, from the trades as they came',
  'sizing.optimal_f': 'Optimal f',
  'sizing.ruin': 'Risk of ruin at the sizes',
  'charts.days': 'Days drawn',
  'charts.mae_mfe': 'MAE and MFE drawn as a share of the credit',
  ...DECISION_ITEMS,
}

export const FIGURES: Record<string, readonly [title: string, line: string]> = {
  permutation: [
    'Permutation test',
    'The mean daily net P&L against the means of the same days with their signs flipped.',
  ],
  bootstrap_net_pnl: ['Net P&L, bootstrapped', 'Net P&L over many resamplings of the days, and its interval.'],
  bootstrap_max_drawdown: ['Maximum drawdown, bootstrapped', 'The deepest drawdown over many resamplings of the days.'],
  bootstrap_sharpe: ['Sharpe, bootstrapped', 'The Sharpe ratio over many resamplings of the days.'],
  bootstrap_calmar: ['Calmar, bootstrapped', 'The Calmar ratio over many resamplings of the days.'],
  montecarlo_fan: ['Equity fan', 'Equity paths of the run drawn again, with their percentiles.'],
  montecarlo_drawdown: ['Drawdowns, Monte Carlo', 'The deepest drawdown of each path of the run drawn again.'],
  distribution_histogram: ['Daily P&L histogram', 'How the daily net P&L of the active days is spread.'],
  distribution_qq: ['Q–Q plot', 'The daily net P&L against a normal distribution: a straight line is normal.'],
  dependence_acf: ['Autocorrelation', 'How much each day resembles the days before it.'],
  dependence_pacf: ['Partial autocorrelation', 'The same, with the days between taken out.'],
  dependence_follows: ['Loss follows loss', 'How often the next traded day lost, after a losing day and after a winning day.'],
  clustering_forecast: ['Volatility forecast', "The underlying's conditional volatility from the GARCH models."],
  stability_rolling: ['Rolling mean and spread', 'The daily P&L’s mean and standard deviation over a moving window.'],
  stability_cusum: ['CUSUM', 'Cumulative deviations from the mean, with the bounds of a stable mean.'],
  stability_sharpe: ['Rolling Sharpe', 'The Sharpe ratio over a moving window.'],
  edge_stability_positions: [
    'Mean P&L per position or leg over time',
    'The mean net P&L per position (per leg for a run from before positions) closed in the last 20 sessions and in every session so far, each counted on the day of its exit, with its 95% interval clustered by day: a rolling mean that sinks below the expanding one is an edge fading.',
  ],
  edge_stability_sharpe: ['Rolling Sharpe, 20 and 60 sessions', 'The Sharpe ratio over the last 20 and the last 60 sessions, each session; unknown until a window is full.'],
  edge_stability_calmar: ['Rolling Calmar, 20 and 60 sessions', 'The Calmar ratio over the last 20 and the last 60 sessions, each session; unknown until a window is full or where the window never fell.'],
  breaks_run_length: ['Run length', 'How long the current regime has lasted, day by day.'],
  breaks_equity: ['Equity with change points', 'The equity curve with the changes the tests found.'],
  conditioning_terciles: ['P&L by volatility third', 'Daily net P&L on low, middle and high volatility days.'],
  conditioning_target: [
    'Volatility targeted',
    "The equity unconditioned and scaled to a volatility target, each day's size capped at twice the run's and rounded half up to whole lots of the legs held that day, its charges scaled with it; an older report's size has no cap and no rounding.",
  ],
  conditioning_har: ['HAR forecast', 'Realised volatility and its HAR forecast.'],
  regimes_markov_equity: [
    'Equity by Markov regime',
    'The equity coloured by the regime the Markov model predicted for each day from the days before it, not smoothed.',
  ],
  regimes_markov_probability: ['Markov regime probability', 'The predicted probability of the turbulent regime, day by day.'],
  regimes_hmm_equity: [
    'Equity by hidden regime',
    'The equity coloured by the regime the hidden Markov model predicted for each day from the days before it, not smoothed.',
  ],
  regimes_hmm_probability: ['Hidden regime probability', 'The predicted probability of the turbulent regime, day by day.'],
  conditional_vix_bucket: ['P&L by India VIX band', 'The mean daily net P&L by the band India VIX was in.'],
  conditional_realised_vol_tercile: [
    'P&L by realised volatility',
    'The mean daily net P&L by the third the underlying’s realised volatility was in.',
  ],
  conditional_trend: ['P&L by trend', 'The mean daily net P&L by the underlying’s trend.'],
  conditional_gap: ['P&L by opening gap', 'The mean daily net P&L by the gap the underlying opened with.'],
  options_rank: ['Volatility rank', 'India VIX and at-the-money IV, ranked against their own history.'],
  options_iv_realised: ['Implied against realised', 'Implied volatility beside the volatility that followed.'],
  options_rank_buckets: [
    'P&L by volatility rank',
    'The mean net P&L per position by the quarter India VIX and the at-the-money IV ranked in at the close before its entry, with a 95% interval.',
  ],
  options_variance_premium: [
    'Variance premium by position',
    'Each position’s implied variance less the variance realised over its own hold, on trading time: the IV’s variance to its expiry split between sessions and nights.',
  ],
  attribution_stack: [
    'P&L by Greek',
    'Each day’s gross P&L split into delta, gamma, theta, vega, execution and residual.',
  ],
  attribution_book: ['The book', 'The position’s Greeks through the day.'],
  smile_open: ['The smile at the open', 'Implied volatility across strikes at the open.'],
  smile_entry: ['The smile at the entry', 'Implied volatility across strikes at the entry.'],
  smile_close: ['The smile at the close', 'Implied volatility across strikes at the close.'],
  margin_stack: [
    'Margin, day by day',
    'Each held day’s margin at its peak, as SPAN, exposure (ELM) and the premium payable.',
  ],
  sizing_curve: ['Growth by size', 'The growth of capital at each fraction risked.'],
  charts_equity: ['Equity', 'The equity curve of the view.'],
  charts_equity_percent: ['Equity, % of capital', 'The equity as a percentage of the capital entered.'],
  charts_underwater: ['Underwater', 'How far below its peak the equity stood each day.'],
  charts_calendar: ['Calendar', 'The net P&L of each day.'],
  charts_monthly: ['Monthly P&L', 'The net P&L of each month.'],
  charts_costs: [
    'From gross to net',
    'The P&L at the decision prices less the spread slippage, the percentage slippage and the charges, to the net; an older report starts at the fills.',
  ],
  charts_mae_mfe: ['MAE against MFE', 'Each trade’s worst and best open P&L, winners and losers apart.'],
  charts_mae_mfe_credit: [
    'MAE and MFE, % of credit',
    'Each position’s worst and best open P&L as a share of the credit its legs took in, winners and losers apart.',
  ],
  charts_dte_weekday: ['DTE by weekday', 'Net P&L by days to expiry and weekday together.'],
  charts_dte: ['By days to expiry', 'Net P&L by the days to expiry at entry.'],
  charts_weekday: ['By weekday', 'Net P&L by weekday; weekday and DTE are confounded.'],
  charts_time_of_day: ['By time of entry', 'Net P&L by the time of entry, in 15-minute buckets.'],
  charts_leg: ['By leg', 'Net P&L by leg.'],
  charts_time_of_day_mean: [
    'By time of entry, mean',
    'The mean net P&L per position by the time of entry, in 15-minute buckets, with its 95% interval.',
  ],
  charts_leg_mean: ['By leg, mean', 'The mean net P&L per leg by leg, with its 95% interval clustered by day.'],
  charts_book_mean: [
    'By side, mean',
    'The mean net P&L per position of each side of a per-side strategy, with its 95% interval clustered by day.',
  ],
  charts_direction_mean: [
    'Sold or bought, mean',
    'The mean net P&L per position whose legs were all sold, all bought, or both, with its 95% interval clustered by day.',
  ],
  charts_holding_mean: [
    'By time held, mean',
    'The mean net P&L per position by how long it was held, a position closed on a later day apart, with its 95% interval clustered by day; known only at the exit, so it describes the run and is no filter.',
  ],
  charts_weekday_mean: [
    'By weekday, mean',
    'The mean net P&L per position by the weekday of its entry, with its 95% interval clustered by day; weekday and DTE are confounded.',
  ],
  ...DECISION_FIGURES,
}

const NEWER: Record<string, string> = {
  charts_mae_mfe: 'charts_mae_mfe_credit',
  charts_time_of_day: 'charts_time_of_day_mean',
  charts_leg: 'charts_leg_mean',
}

const STORED_ONLY = new Set(['charts_time_of_day', 'charts_time_of_day_mean', 'charts_book_mean'])

export function shownIn(name: string, figures: readonly string[]) {
  return !STORED_ONLY.has(name) || figures.includes(name)
}

const OLDER = Object.fromEntries(Object.entries(STORED_AS).map(([older, newer]) => [newer, older]))

export function drawnName(name: string, figures: readonly string[]) {
  const older = OLDER[name]
  if (older !== undefined && !figures.includes(name) && figures.includes(older)) {
    return older
  }
  const newer = NEWER[name]
  if (newer === undefined || (!figures.includes(newer) && figures.includes(name))) {
    return name
  }
  return newer
}

const SHOWN_BY_THE_ENGINE = new Set(['montecarlo.reshuffled.max_drawdown', 'montecarlo.reshuffled.loss_streak'])

export function isWorkersOwn(key: string) {
  return !SHOWN_BY_THE_ENGINE.has(key)
}

export function analysisOf(key: string) {
  return key.split('.')[0]
}

const LISTED = Object.keys(ITEM_LABELS)

export function itemPlace(key: string) {
  const at = LISTED.indexOf(key)
  return at < 0 ? LISTED.length : at
}

export function itemLabel(key: string) {
  return ITEM_LABELS[key] ?? key
}

function figureOf(name: string) {
  return FIGURES[name] ?? plateauFigure(name)
}

export function figureTitle(name: string) {
  return figureOf(name)?.[0] ?? name
}

export function figureLine(name: string) {
  return figureOf(name)?.[1] ?? null
}

export const EDGE_GROUP = 'Is the edge real'
export const CHARTS_GROUP = 'Charts'
export const OTHER_GROUP = 'The analysis'

function groupOfAnalysis(analysis: string) {
  return ANALYSIS_GROUPS.find((group) => group.analyses.includes(analysis))?.name ?? OTHER_GROUP
}

export function groupOfItem(key: string) {
  const analysis = analysisOf(STORED_AS[key] ?? key)
  return EDGE_ANALYSES.includes(analysis) ? EDGE_GROUP : groupOfAnalysis(analysis)
}

export function groupOfFigure(stored: string) {
  if (stored === 'permutation') {
    return EDGE_GROUP
  }
  const name = STORED_AS[stored] ?? stored
  const owner = ANALYSIS_GROUPS.flatMap((group) => group.analyses)
    .filter((analysis) => name === analysis || name.startsWith(`${analysis}_`))
    .toSorted((left, right) => right.length - left.length)
    .at(0)
  return owner === undefined ? OTHER_GROUP : groupOfAnalysis(owner)
}

export function groupAbout(name: string) {
  if (name === EDGE_GROUP) {
    return "The bootstrap's intervals; an older report also holds the worker's tests of the mean day."
  }
  return ANALYSIS_GROUPS.find((group) => group.name === name)?.about ?? null
}

export const GROUP_ORDER = [EDGE_GROUP, ...ANALYSIS_GROUPS.map((group) => group.name), OTHER_GROUP]

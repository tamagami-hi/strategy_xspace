import { DECISION_GROUPS, DECISION_ITEMS, STORED_AS, plateauFigure } from './decisionLabels'
import { FIGURES } from './figureLabels'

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
  'margin.calmar_on_peak_margin': 'Calmar on the peak margin',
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

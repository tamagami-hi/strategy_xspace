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
    about: 'The figures that say whether the strategy is worth running, with how far each could really be.',
    analyses: ['scorecard'],
  },
  ...DECISION_GROUPS,
  {
    name: 'How far it could be luck',
    about: 'How far the figures could move if the same days had come in another mix.',
    analyses: ['montecarlo', 'bootstrap'],
  },
  {
    name: 'From one day to the next',
    about: 'How the days are spread, and whether one day says anything about the next.',
    analyses: ['distribution', 'dependence', 'clustering'],
  },
  {
    name: 'Steady or fading',
    about: 'Whether the results behave the same all the way through, where they changed, and whether it is fading.',
    analyses: ['stability', 'edge_stability', 'breaks'],
  },
  {
    name: 'By kind of market',
    about: 'The result by what the market was like on each day.',
    analyses: ['conditioning', 'conditional', 'regimes_markov', 'regimes_hmm', 'regimes'],
  },
  {
    name: 'Volatility and where profit came from',
    about: 'Volatility sold and what came, and the profit split into time decay, direction, movement and volatility.',
    analyses: ['options', 'attribution', 'smile'],
  },
  {
    name: 'Margin',
    about:
      'What the exchange would have blocked for the trades held, from its latest published figures, with no broker add-ons.',
    analyses: ['margin'],
  },
  { name: 'Sizing', about: 'How much to trade, from the trades as they came.', analyses: ['sizing'] },
  { name: 'Charts', about: 'Other charts of the run.', analyses: ['charts'] },
]

const BOOTSTRAPPED: Record<string, string> = {
  gross_pnl: 'Gross profit',
  net_pnl: 'Net profit',
  trades: 'Trades',
  days_traded: 'Days traded',
  pi: 'Share of days traded',
  win_rate: 'Win rate',
  avg_win: 'Average win',
  avg_loss: 'Average loss',
  profit_factor: 'Profit factor',
  expectancy_trade: 'Average trade',
  best_day: 'Best day',
  worst_day: 'Worst day',
  es_95: 'Average of the worst 5% of days',
  max_drawdown: 'Biggest fall',
  max_drawdown_trading_days: 'Biggest fall, trading days',
  sharpe: 'Sharpe ratio',
  sortino: 'Sortino ratio',
  calmar: 'Calmar ratio',
  psr_0: 'Chance that the true Sharpe ratio is above zero',
  min_trl: 'Days needed to be sure of this Sharpe ratio',
}

const MOMENTS: Record<string, string> = { open: 'at the open', entry: 'at the entry', close: 'at the close' }
const SMILE: Record<string, string> = {
  risk_reversal: 'Volatility of calls less puts (risk reversal)',
  butterfly: 'Volatility of the wings over the middle (butterfly)',
  slope: 'Slope of volatility by strike',
}

function smileLabels() {
  return Object.fromEntries(
    Object.entries(SMILE).flatMap(([measure, name]) =>
      Object.entries(MOMENTS).map(([moment, when]) => [`smile.${measure}_${moment}`, `${name} ${when}, middle day`]),
    ),
  )
}

export const ITEM_LABELS: Record<string, string> = {
  'scorecard.net_pnl': 'Net profit',
  'scorecard.sharpe': 'Sharpe ratio',
  'scorecard.calmar': 'Calmar ratio',
  'scorecard.max_drawdown': 'Biggest fall',
  'scorecard.psr_0': 'Chance that the true Sharpe ratio is above zero',
  'scorecard.min_trl': 'Days needed to be sure of this Sharpe ratio',
  'scorecard.sessions': 'Trading days run',
  'scorecard.enough_data': 'Enough days',
  'permutation.p_value': 'Chance that luck alone does this well',
  'permutation.mean_daily_net_pnl': 'Average day',
  'sign_tests.wilcoxon': 'Average day above zero (Wilcoxon signed-rank)',
  'sign_tests.win_rate': 'Win rate above half (sign test)',
  ...Object.fromEntries(
    Object.entries(BOOTSTRAPPED).map(([key, name]) => [`bootstrap.${key}`, `${name}, days drawn again`]),
  ),
  'montecarlo.resampled.max_drawdown': 'Biggest fall, trades drawn again',
  'montecarlo.resampled.loss_streak': 'Longest losing run, trades drawn again',
  'montecarlo.resampled.final_pnl': 'Final profit, trades drawn again',
  'montecarlo.ruin': 'Chance of ruin, trades drawn again',
  'montecarlo.days.max_drawdown': 'Biggest fall, days drawn again',
  'montecarlo.days.loss_streak': 'Longest run of losing days, days drawn again',
  'montecarlo.days.final_pnl': 'Final profit, days drawn again',
  'montecarlo.days.ruin': 'Chance of ruin, days drawn again',
  'distribution.shapiro_wilk': 'Are the days spread normally? (Shapiro–Wilk)',
  'distribution.anderson_darling': 'Are the days spread normally? (Anderson–Darling)',
  'dependence.ljung_box': 'Do days follow one another? (Ljung–Box)',
  'dependence.acf_1': 'How closely a day follows the one before (autocorrelation)',
  'dependence.pacf_1': 'The same, taken alone (partial autocorrelation)',
  'dependence.loss_after_loss': 'Chance of a losing day after a losing day',
  'dependence.loss_after_win': 'Chance of a losing day after a winning day',
  'dependence.loss_follows_loss': 'How much likelier a loss is after a loss',
  'clustering.pnl.arch_lm': 'Do wild days of profit come together? (ARCH-LM)',
  'clustering.pnl.mcleod_li': 'Do wild days of profit come together? (McLeod–Li)',
  'clustering.underlying.arch_lm': 'Do wild days of the index come together? (ARCH-LM)',
  'clustering.underlying.mcleod_li': 'Do wild days of the index come together? (McLeod–Li)',
  'clustering.garch': 'The index’s expected move, GARCH(1,1)',
  'clustering.gjr': 'The index’s expected move, GJR-GARCH',
  'clustering.egarch': 'The index’s expected move, EGARCH',
  'stability.adf': 'Is the running total steady? (augmented Dickey–Fuller)',
  'stability.kpss': 'Is the running total steady? (KPSS)',
  'stability.cusum': 'Did the average day change? (CUSUM)',
  'edge_stability.mean_per_position_20': 'Average trade, last 20 trading days',
  'edge_stability.sharpe_20': 'Sharpe ratio, last 20 trading days',
  'edge_stability.sharpe_60': 'Sharpe ratio, last 60 trading days',
  'edge_stability.calmar_20': 'Calmar ratio, last 20 trading days',
  'edge_stability.calmar_60': 'Calmar ratio, last 60 trading days',
  'breaks.bocpd.pnl': 'Days since the results last shifted (Bayesian)',
  'breaks.bocpd.underlying': 'Days since the index last shifted (Bayesian)',
  'breaks.pelt': 'Days the results changed (PELT)',
  'breaks.binseg': 'Days the results changed (binary segmentation)',
  'conditioning.low': 'Average day in a calm market',
  'conditioning.mid': 'Average day in between',
  'conditioning.high': 'Average day in a wild market',
  'conditioning.raw': 'Net profit of the days with a forecast, size as run',
  'conditioning.targeted': 'Net profit of the days with a forecast, size following the market',
  'conditioning.har': 'The market’s expected move (HAR)',
  'conditional.regimes': 'Kinds of market compared',
  'regimes.markov': 'Kinds of market (Markov switching)',
  'regimes.hmm': 'Kinds of market (hidden Markov model)',
  'options.iv_minus_realised': 'Volatility sold less volatility that came',
  'options.variance_premium': 'Variance sold less variance that came',
  'options.iv_minus_realised_hold': 'Volatility sold less volatility that came, while held',
  'options.variance_premium_hold': 'Variance sold less variance that came, while held',
  'options.vix_rank': 'India VIX rank',
  'options.vix_percentile': 'India VIX percentile',
  'options.atm_iv_rank': 'Option volatility rank',
  'options.atm_iv_percentile': 'Option volatility percentile',
  'options.pnl_by_vix_rank': 'Trades placed by India VIX rank',
  'options.pnl_by_atm_iv_rank': 'Trades placed by option volatility rank',
  'attribution.delta': 'From direction (delta)',
  'attribution.gamma': 'From movement (gamma)',
  'attribution.theta': 'From time decay (theta)',
  'attribution.vega': 'From volatility (vega)',
  'attribution.execution': 'From the prices filled at',
  'attribution.residual': 'Not explained by these',
  'attribution.unread': 'On seconds with no price read',
  'attribution.pct_slippage': 'Slippage charged by the percentage',
  'attribution.charges': 'Charges',
  'attribution.net_pnl': 'Net profit',
  'attribution.residual_share': 'Share not explained',
  'attribution.coverage': 'Seconds read',
  ...smileLabels(),
  'margin.peak_margin': 'Most margin blocked',
  'margin.peak_margin_share_of_capital': 'Most margin blocked, share of the capital',
  'margin.mean_margin': 'Average margin blocked',
  'margin.return_on_peak_margin': 'Gain on the most margin blocked',
  'margin.return_on_peak_margin_annualised': 'Gain on the most margin blocked, a year',
  'margin.mean_daily_return_on_margin': 'Average day’s gain on margin',
  'margin.max_drawdown_on_peak_margin': 'Biggest fall, share of the most margin blocked',
  'margin.sharpe_on_peak_margin': 'Sharpe ratio on the most margin blocked',
  'margin.calmar_on_peak_margin': 'Calmar ratio on the most margin blocked',
  'margin.days_margin_above_capital': 'Days with more margin than capital',
  'margin.peak_margin_known_days': 'Most margin blocked, known days only',
  'margin.peak_margin_share_of_capital_known_days': 'Most margin blocked, known days only, share of the capital',
  'margin.return_on_peak_margin_known_days': 'Whole net profit on the known days’ most margin',
  'margin.days_held': 'Days held',
  'margin.days_unknown': 'Days with margin unknown',
  'sizing.kelly_discrete': 'Kelly fraction, from the win rate and payoff',
  'sizing.kelly_continuous': 'Kelly fraction, from the mean and variance',
  'sizing.kelly_empirical': 'Kelly fraction, from the trades as they came',
  'sizing.optimal_f': 'Optimal f',
  'sizing.ruin': 'Risk of ruin at the sizes',
  'charts.days': 'Days drawn',
  'charts.mae_mfe': 'Trades drawn by how far they went',
  ...DECISION_ITEMS,
}

const NEWER: Record<string, string> = {
  charts_mae_mfe: 'charts_mae_mfe_credit',
  charts_time_of_day: 'charts_time_of_day_mean',
  charts_leg: 'charts_leg_mean',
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

export const EDGE_GROUP = 'Is it more than luck?'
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
    return 'How far each figure could be, with the days drawn again; an older report also tests the average day.'
  }
  return ANALYSIS_GROUPS.find((group) => group.name === name)?.about ?? null
}

export const GROUP_ORDER = [EDGE_GROUP, ...ANALYSIS_GROUPS.map((group) => group.name), OTHER_GROUP]

import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { AnalysisItem } from '../../src/api/types/analyses'
import { ReportTable } from '../../src/results/ReportTable'
import { countedText, methodText } from '../../src/results/analysisValues'

const BOOTSTRAP = 'stationary bootstrap of the session days, Politis–White block length'
const UNKNOWN_DAY = { reason: 'a day of unknown P&L' }

function item(patch: Partial<AnalysisItem>): AnalysisItem {
  return { value: null, n: 57, ci: null, method: 'a method', params: {}, seed: null, unit: '', ...patch }
}

function cellsOf(name: string, patch: Partial<AnalysisItem>) {
  render(<ReportTable title="Numbers" items={[[name, item(patch)]]} />)
  const [, row] = within(screen.getByRole('table', { name: 'Numbers in numbers' })).getAllByRole('row')
  return within(row)
    .getAllByRole('cell')
    .map((cell) => cell.textContent)
}

describe("the report's values", () => {
  it.each<[name: string, unit: string, value: number, n: number, text: string]>([
    ['regimes.hmm', "share of the run's labelled days that were turbulent", 0.9411764705882353, 17, '94% of 17 labelled days turbulent'],
    ['options.vix_percentile', 'ratio', 0.9875, 61, '98.8%'],
    ['bootstrap.pi', 'ratio', 0.2631578947368421, 57, '26.3%'],
    ['bootstrap.calmar', 'ratio', 1.512, 57, '1.512'],
    ['bootstrap.profit_factor', 'ratio', 2.25, 57, '2.25'],
    ['bootstrap.trades', 'count', 72, 57, '72'],
    ['montecarlo.ruin', 'probability', 0.12, 57, '12%'],
    ['sizing.ruin', "probability at the curve's last multiple", 0.5, 57, "50% at the curve's last multiple"],
    ['sizing.kelly_discrete', 'fraction', 0.125, 57, '12.5%'],
    ['sizing.kelly_continuous', "multiple of the run's size", 1.2, 57, "1.2 times the run's size"],
    ['clustering.garch', 'persistence', 0.92528, 77, 'persistence 0.9253'],
    ['dependence.acf_1', 'correlation', -0.12, 57, 'correlation -0.12'],
    ['permutation.p_value', 'p-value', 0.03124, 57, 'p-value 0.03124'],
    ['breaks.bocpd.pnl', 'sessions since the likeliest break', 1, 57, '1 session since the likeliest break'],
    ['breaks.pelt', 'breaks', 2, 57, '2 breaks'],
    ['conditional.regimes', 'regimes', 1, 57, '1 regime'],
    ['bootstrap.min_trl', 'days', 171.4, 57, '171.4 days'],
    ['bootstrap.sharpe', 'annualised, π = 0.26', 1.84, 57, '1.84 annualised, π = 0.26'],
    ['bootstrap.net_pnl', 'paise', 123456, 57, '₹1,234.56'],
    ['attribution.vega', '₹', -6300.27, 57, '-₹6,300.27'],
    ['sweep_charts.best', 'net_pnl', 123456, 6, '₹1,234.56, Net P&L'],
    ['sweep_charts.best', 'sharpe', 1.5, 6, '1.5, Sharpe ratio'],
  ])('reads %s in %s well', (name, unit, value, n, text) => {
    expect(cellsOf(name, { unit, value, n })[1]).toBe(text)
  })

  it('gives an interval the words of its value', () => {
    expect(cellsOf('montecarlo.ruin', { unit: 'probability', value: 0.12, ci: [0.1, 0.145] })[3]).toBe('10% to 14.5%')
  })
})

describe("the report's intervals", () => {
  it('says why a known number has no interval, in place of a blank', () => {
    const cells = cellsOf('bootstrap.days_traded', { unit: 'count', value: 15, method: BOOTSTRAP, params: UNKNOWN_DAY })
    expect(cells.slice(1, 4)).toEqual(['15', '57', 'a day of unknown P&L'])
  })

  it('reads unknown where every figure drawn again has an interval and neither number came', () => {
    const cells = cellsOf('bootstrap.avg_win', { unit: 'paise', method: BOOTSTRAP, params: UNKNOWN_DAY })
    expect(cells[1]).toBe('unknown: a day of unknown P&L')
    expect(cells[3]).toBe('unknown')
  })

  it('reads unknown where a promised interval came with no reason', () => {
    expect(cellsOf('bootstrap.trades', { unit: 'count', value: 15 })[3]).toBe('unknown')
  })

  it("shows no range for the simulated profit, whose spread an older report kept as one", () => {
    const spread = { unit: 'paise', value: 5_400_000, ci: [-500_000, 11_000_000] as [number, number] }
    expect(cellsOf('montecarlo.days.final_pnl', spread)[3]).toBe('')
  })

  it('is blank where no interval is promised', () => {
    expect(cellsOf('options.vix_rank', { unit: 'ratio', value: 0.93 })[3]).toBe('')
  })

  it('reads an interval whose bound the resamples leave open as unbounded', () => {
    const params = { bounds: [6.43, null], unbounded: 'unbounded above: 31.2% of the resamples are at +∞' }
    const cells = cellsOf('bootstrap.profit_factor', { unit: 'ratio', value: 31, method: BOOTSTRAP, params })
    expect(cells[3]).toBe('6.43 to unbounded')
    expect(cells[4]).toContain('unbounded above: 31.2% of the resamples are at +∞')
  })

  it('reads an open lower bound in money as unbounded too', () => {
    const params = { bounds: [null, 250000], unbounded: 'unbounded below' }
    expect(cellsOf('bootstrap.net_pnl', { unit: 'paise', value: 1000, params })[3]).toBe('unbounded to ₹2,500.00')
  })
})

describe("the report's method and seed", () => {
  it.each(['montecarlo', 'breaks', 'conditioning', 'options', 'smile'])('never reads as the bare module name %s', (module) => {
    const [, , , , method] = cellsOf(`${module}.any`, { method: module, params: UNKNOWN_DAY })
    expect(method).not.toBe(module)
    expect(method).toMatch(/\s/)
  })

  it('shows the seed only where a number was drawn with one', () => {
    expect(cellsOf('options.vix_rank', { unit: 'ratio', value: 0.93 })).toHaveLength(5)
  })

  it('keeps the seed beside a number drawn with one', () => {
    expect(cellsOf('regimes.hmm', { unit: 'ratio', value: 0.93, seed: '15764452241539800639' })[5]).toBe('15764452241539800639')
  })
})

describe("the report's counted unit", () => {
  it('says a trade item counted by whole trade, and one kept before that counted by leg', () => {
    expect(countedText('montecarlo.resampled.max_drawdown', 'positions')).toBe('counted by whole trade')
    expect(countedText('montecarlo.resampled.max_drawdown', undefined)).toMatch(/^counted by leg: ask for this analysis again/)
    expect(countedText('sign_tests.win_rate', 'legs')).toMatch(/^counted by leg/)
    expect(countedText('sign_tests.wilcoxon', undefined)).toBe('')
    expect(methodText({ value: 1, method: 'm', params: { counted: 'positions' } }, 'sizing.optimal_f')).toBe(
      'm; counted by whole trade',
    )
  })

  it('names the clock a hold\'s variance premium was read on', () => {
    const params = { counted: 'positions', clock: 'trading time: a session carrying 0.750' }
    expect(methodText({ value: 1, method: 'm', params }, 'options.variance_premium_hold')).toBe(
      'm; trading time: a session carrying 0.750; counted by whole trade',
    )
  })

  it('says nothing of trades for a Monte Carlo of whole days', () => {
    expect(countedText('montecarlo.days.max_drawdown', undefined)).toBe('')
    expect(countedText('montecarlo.days.ruin', undefined)).toBe('')
    expect(countedText('montecarlo.ruin', undefined)).toMatch(/^counted by leg: ask for this analysis again/)
  })
})

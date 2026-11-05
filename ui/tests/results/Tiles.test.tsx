import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { Tiles, Unverified, valueText } from '../../src/results/Tiles'
import { MetricTable } from '../../src/results/MetricTable'
import { DAY, LOT, metrics } from './fixtures'

function tile(name: string) {
  return within(screen.getByRole('group', { name }))
}

describe('the headline tiles', () => {
  it('show each value with its sample size, the days covered and the drawdown episode', () => {
    render(<Tiles metrics={metrics(-346903, 13)} />)
    expect(screen.getByRole('group', { name: 'Net P&L' })).toHaveTextContent('Net P&L-₹3,469.037 days · excl. brokerage')
    expect(tile('Trades').getByText('13')).toBeInTheDocument()
    expect(tile('Win rate').getByText('69.2%')).toBeInTheDocument()
    expect(tile('Win rate').getByText('13 trades')).toBeInTheDocument()
    expect(tile('Average win').getByText('9 wins')).toBeInTheDocument()
    expect(tile('Charges').getByText('26 fills')).toBeInTheDocument()
    expect(tile('Days traded').getByText('7 days · of 7 days covered')).toBeInTheDocument()
    expect(tile('Best day').getByText('7 days · 2026-10-19')).toBeInTheDocument()
    expect(tile('Maximum drawdown').getByText('7 days · 2026-10-23 to 2026-10-28, not yet recovered')).toBeInTheDocument()
    expect(tile('Percentage slippage').getByText('₹1,229.76')).toBeInTheDocument()
  })

  it('say one of each unit in the singular', () => {
    const shown = metrics(100, 1)
    const one = {
      ...shown,
      net_pnl: { ...shown.net_pnl, n: 1 },
      charges: { ...shown.charges, n: 1 },
      win_rate: { ...shown.win_rate, n: 1 },
      avg_win: { ...shown.avg_win, n: 1 },
      avg_loss: { ...shown.avg_loss, n: 1 },
      days_total: { ...shown.days_total, value: 1 },
      max_drawdown_trading_days: { ...shown.max_drawdown_trading_days, value: 1, censored: false },
      max_drawdown_calendar_days: { ...shown.max_drawdown_calendar_days, value: 1, censored: false },
    }
    render(<Tiles metrics={one} basis={{ capitalPaise: null, days: [{ ...DAY, net_pnl_paise: -100 }], trials: { count: 1, exact: true } }} />)
    expect(tile('Net P&L').getByText('1 day · excl. brokerage')).toBeInTheDocument()
    expect(tile('Charges').getByText('1 fill')).toBeInTheDocument()
    expect(tile('Win rate').getByText('1 trade')).toBeInTheDocument()
    expect(tile('Win rate').getByText('1 win')).toBeInTheDocument()
    expect(tile('Average loss').getByText('1 loss')).toBeInTheDocument()
    expect(tile('Days traded').getByText('7 days · of 1 day covered')).toBeInTheDocument()
    expect(tile('Maximum drawdown').getByText('1 trading day, 1 calendar day')).toBeInTheDocument()
    expect(tile('Longest drawdown').getByText('1 trading day')).toBeInTheDocument()
    expect(tile('Family trials').getByText('trial of this strategy, range and mode')).toBeInTheDocument()
  })

  it('say one day beside a view with no drawdown', () => {
    render(<Tiles metrics={metrics(100, 1)} basis={{ capitalPaise: null, days: [DAY], trials: null }} />)
    expect(tile('Longest drawdown').getByText('1 day')).toBeInTheDocument()
  })

  it('say "unset" for an unset slippage percentage, "unknown" for an unknown value, and no brokerage label with a plan', () => {
    const unset = metrics(-346903, 13, ['slippage % not set'])
    unset.net_pnl = { ...unset.net_pnl, value: null }
    render(<Tiles metrics={unset} />)
    expect(tile('Percentage slippage').getByText('unset')).toBeInTheDocument()
    expect(tile('Net P&L').getByText('unknown')).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'Net P&L' })).not.toHaveTextContent('excl. brokerage')
  })

  it('name the unverified charge rows a run used, only when the metrics say so', () => {
    const rows = [
      { id: 3, exchange: 'NSE', instrument_kind: 'index_option', component: 'stt', side: 'sell', effective_from: '2026-04-01', verified: false },
      { id: 21, exchange: 'NSE', instrument_kind: 'index_option', component: 'sebi_fee', side: 'both', effective_from: '2019-04-01', verified: true },
    ]
    const { rerender } = render(<Unverified metrics={metrics(0, 1, ['charges from unverified rates'])} rows={rows} lots={[]} />)
    expect(screen.getByRole('note')).toHaveTextContent('Charged from unverified rates: stt (NSE index_option, sell, from 2026-04-01)')
    expect(screen.getByRole('note')).not.toHaveTextContent('sebi_fee')
    rerender(<Unverified metrics={metrics(0, 1, [])} rows={rows} lots={[]} />)
    expect(screen.queryByRole('note')).not.toBeInTheDocument()
  })

  it('name each unverified lot-size row a run traded, and none once the row is verified', () => {
    const { rerender } = render(<Unverified metrics={metrics(0, 1, [])} rows={[]} lots={[LOT]} />)
    expect(screen.queryByRole('note')?.textContent).toBe(
      'Lot size from an unverified row: 65, NIFTY index_option, from the expiry 2026-01-06',
    )
    const older = { ...LOT, id: 1, lot_size: 75, first_expiry: '2025-01-02' }
    rerender(<Unverified metrics={metrics(0, 1, ['charges from unverified rates'])} rows={[]} lots={[older, LOT]} />)
    expect(screen.queryByRole('note')?.textContent).toBe(
      'Lot sizes from unverified rows: 75, NIFTY index_option, from the expiry 2025-01-02; ' +
        '65, NIFTY index_option, from the expiry 2026-01-06. Charged from unverified rates',
    )
    rerender(<Unverified metrics={metrics(0, 1, [])} rows={[]} lots={[{ ...LOT, verified: true }]} />)
    expect(screen.queryByRole('note')).not.toBeInTheDocument()
  })

  it('shows every tile dashboard §8 lists, and "not computed yet" for what the server has not sent', () => {
    render(<Tiles metrics={metrics(0, 1)} />)
    const names = screen.getAllByRole('group').map((each) => each.getAttribute('aria-label'))
    expect(names).toEqual([
      'Net P&L',
      'Gross P&L',
      'Charges',
      'Spread slippage',
      'Percentage slippage',
      'Trades',
      'Days traded',
      'Days kept',
      'Win rate',
      'Average win',
      'Average loss',
      'Payoff ratio',
      'Expectancy',
      'Profit factor',
      'Best day',
      'Worst day',
      'Largest winning trade',
      'Largest losing trade',
      'Maximum drawdown',
      'Longest drawdown',
      'Win streak',
      'Loss streak',
      'Sharpe',
      'Sortino',
      'Calmar',
      'Family trials',
    ])
    expect(tile('Profit factor').getByText('not computed yet')).toBeInTheDocument()
    expect(tile('Win streak').getByText('not computed yet')).toBeInTheDocument()
  })

  it('says "needs capital" for a ratio of a run with none, whether the server says so or has not sent it', () => {
    const asked = { ...metrics(0, 1), sharpe: { value: null, n: 7, unit: 'number', needs: 'capital' } }
    render(<Tiles metrics={asked} basis={{ capitalPaise: null, days: null, trials: null }} />)
    expect(tile('Sharpe').getByText('needs capital')).toBeInTheDocument()
    expect(tile('Sharpe').getByText('7 days')).toBeInTheDocument()
    expect(tile('Sortino').getByText('needs capital')).toBeInTheDocument()
    expect(tile('Calmar').getByText('not computed yet')).toBeInTheDocument()
    expect(tile('Maximum drawdown').getByText('% needs capital')).toBeInTheDocument()
  })

  it('shows a ratio with its interval, π, and "track record too short" when the sample is below MinTRL', () => {
    const shown = {
      ...metrics(0, 1),
      sharpe: { value: 1.84, n: 61, unit: 'number', ci: [0.21, 3.4] },
      min_trl: { value: 171, n: 61, unit: 'days' },
    }
    render(<Tiles metrics={shown} basis={{ capitalPaise: 50000000, days: null, trials: null }} />)
    expect(tile('Sharpe').getByText('1.84')).toBeInTheDocument()
    expect(tile('Sharpe').getByText('interval 0.21 to 3.40')).toBeInTheDocument()
    expect(tile('Sharpe').getByText('π 85.7%')).toBeInTheDocument()
    expect(tile('Sharpe').getByText('track record too short')).toBeInTheDocument()
  })

  it('says "no rate entered" where the risk-free rate a value needs is missing', () => {
    const shown = { ...metrics(0, 1), sortino: { value: null, n: 7, unit: 'number', needs: 'rate' } }
    render(<Tiles metrics={shown} />)
    expect(tile('Sortino').getByText('no rate entered')).toBeInTheDocument()
  })

  it("shows the win count, the drawdown's share of capital and its length, and that it is still running", () => {
    render(<Tiles metrics={metrics(0, 13)} basis={{ capitalPaise: 50000000, days: null, trials: null }} />)
    expect(tile('Win rate').getByText('9 wins')).toBeInTheDocument()
    expect(tile('Maximum drawdown').getByText('2.08% of capital')).toBeInTheDocument()
    expect(tile('Maximum drawdown').getByText('2 trading days, 5 calendar days, not yet over')).toBeInTheDocument()
  })

  it('shows the days the filters kept, each filter by name, the gaps, and the longest drawdown from the daily rows', () => {
    const days = [
      { ...DAY, net_pnl_paise: -100 },
      { ...DAY, date: '2026-10-20', net_pnl_paise: 0, status: 'filtered', kept: false, removed_by: 'dte' },
      { ...DAY, date: '2026-10-21', net_pnl_paise: 0, status: 'filtered', kept: false, removed_by: 'dte' },
      { ...DAY, date: '2026-10-22', net_pnl_paise: 0, status: 'filtered', kept: false, removed_by: 'vix' },
      { ...DAY, date: '2026-10-23', net_pnl_paise: null, status: 'no_data', kept: false, removed_by: null },
    ]
    render(<Tiles metrics={metrics(0, 1)} basis={{ capitalPaise: null, days, trials: null }} />)
    expect(tile('Days kept').getByText('1 of 4')).toBeInTheDocument()
    expect(tile('Days kept').getByText('removed by dte 2, vix 1')).toBeInTheDocument()
    expect(tile('Days kept').getByText('1 gap day')).toBeInTheDocument()
    expect(tile('Longest drawdown').getByText('4 trading days')).toBeInTheDocument()
    expect(tile('Longest drawdown').getByText('from 2026-10-19 to 2026-10-22, not yet recovered')).toBeInTheDocument()
  })

  it("shows the family's trial count, exact or at least what the run itself shows", () => {
    const { rerender } = render(<Tiles metrics={metrics(0, 1)} basis={{ capitalPaise: null, days: null, trials: { count: 4, exact: true } }} />)
    expect(tile('Family trials').getByText('4')).toBeInTheDocument()
    rerender(<Tiles metrics={metrics(0, 1)} basis={{ capitalPaise: null, days: null, trials: { count: 2, exact: false } }} />)
    expect(tile('Family trials').getByText('at least 2')).toBeInTheDocument()
  })

  it('formats each unit, and keeps a plain number plain', () => {
    expect(valueText({ value: 123456, n: 1, unit: 'paise' })).toBe('₹1,234.56')
    expect(valueText({ value: 0.5, n: 1, unit: 'ratio' })).toBe('50.0%')
    expect(valueText({ value: 7, n: 1, unit: 'count' })).toBe('7')
    expect(valueText({ value: 1.234, n: 1, unit: 'number' })).toBe('1.23')
    expect(valueText({ value: null, n: 1, unit: 'number' })).toBe('unknown')
  })
})

describe('the table of every metric', () => {
  const psrRows = () => {
    const table = screen.getByRole('table', { name: 'Every metric' })
    return within(table)
      .getAllByRole('row', { name: /^Probabilistic Sharpe/ })
      .map((row) => within(row).getAllByRole('cell').map((cell) => cell.textContent))
  }

  it('shows the benchmark line beside the line against zero, saying it needs a benchmark', () => {
    const shown = {
      ...metrics(0, 7),
      psr_0: { value: 0.7478, n: 7, unit: 'ratio' },
      psr_benchmark: { value: null, n: 7, unit: 'ratio', needs: 'benchmark' as const },
    }
    render(<MetricTable metrics={shown} capitalPaise={500000} />)
    expect(psrRows()).toEqual([
      ['Probabilistic Sharpe against zero', '74.8%', '7 days', ''],
      ['Probabilistic Sharpe against your benchmark', 'needs benchmark', '7 days', ''],
    ])
  })

  it('reads a run kept before the benchmark, whose file has no such key, as needing one', () => {
    render(<MetricTable metrics={metrics(0, 7)} capitalPaise={500000} />)
    expect(psrRows()[1]).toEqual(['Probabilistic Sharpe against your benchmark', 'needs benchmark', '', ''])
  })

  it('names the benchmark on the line once the run has one', () => {
    const shown = {
      ...metrics(0, 7),
      psr_0: { value: 0.7478, n: 7, unit: 'ratio' },
      psr_benchmark: { value: 0.6798, n: 7, unit: 'ratio' },
    }
    render(<MetricTable metrics={shown} capitalPaise={500000} benchmarkSharpe={1.6} />)
    expect(psrRows()[1]).toEqual(['Probabilistic Sharpe against your benchmark of 1.6', '68.0%', '7 days', ''])
  })

  it('says a benchmark with no capital needs capital', () => {
    const shown = { ...metrics(0, 7), psr_benchmark: { value: null, n: 7, unit: 'ratio', needs: 'capital' as const } }
    render(<MetricTable metrics={shown} capitalPaise={null} benchmarkSharpe={1.6} />)
    expect(psrRows()[1]).toEqual(['Probabilistic Sharpe against your benchmark of 1.6', 'needs capital', '7 days', ''])
  })

  it('says one of its basis in the singular', () => {
    const shown = {
      ...metrics(0, 1),
      var_95: { value: -500000, n: 1, unit: 'paise' },
      win_days_share: { value: 1, n: 1, unit: 'ratio' },
    }
    render(<MetricTable metrics={shown} capitalPaise={null} />)
    const table = screen.getByRole('table', { name: 'Every metric' })
    const basisOf = (name: string) => within(within(table).getByRole('row', { name: new RegExp(`^${name}`) })).getAllByRole('cell')[2]
    expect(basisOf('Value at risk, 95%').textContent).toBe('1 day')
    expect(basisOf('Share of winning days').textContent).toBe('1 day traded')
  })

  it('lists analytics-plan §2 by group, with each value, its basis and its interval', () => {
    const shown = {
      ...metrics(0, 1),
      var_95: { value: -500000, n: 61, unit: 'paise', ci: [-600000, -400000] },
      charges_by_component: { value: { stt: 5000, gst: 1200 }, n: 26, unit: 'paise' },
      drawdowns_top5: { value: [{ depth: 100 }], n: 7, unit: 'paise' },
      win_rate_ci: { value: [0.4, 0.8], n: 13, unit: 'ratio' },
    }
    render(<MetricTable metrics={shown} capitalPaise={null} />)
    const table = screen.getByRole('table', { name: 'Every metric' })
    const row = (name: string) => within(table).getByRole('row', { name: new RegExp(`^${name}`) })
    expect(within(row('Value at risk, 95%')).getAllByRole('cell').map((cell) => cell.textContent)).toEqual([
      'Value at risk, 95%',
      '-₹5,000.00',
      '61 days',
      '-₹6,000.00 to -₹4,000.00',
    ])
    expect(within(row('Charges by component')).getAllByRole('cell')[1]).toHaveTextContent('stt ₹50.00, gst ₹12.00')
    expect(within(row('Win rate interval')).getAllByRole('cell')[1]).toHaveTextContent('40.0%, 80.0%')
    expect(within(row('Five deepest drawdowns')).getAllByRole('cell')[1]).toHaveTextContent('{"depth":100}')
    expect(within(row('Omega at zero')).getAllByRole('cell')[1]).toHaveTextContent('needs capital')
    expect(within(row('Skew')).getAllByRole('cell')[1]).toHaveTextContent('not computed yet')
    expect(within(table).getByRole('rowheader', { name: 'Tail' })).toBeInTheDocument()
  })
})

import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Metrics } from '../../src/api/types'
import { EDGE, HEADLINE, PERFORMANCE, RISK } from '../../src/results/categories'
import { TileGrid } from '../../src/results/Tiles'
import { NO_BASIS, type TileBasis, type TileLine, metricTiles } from '../../src/results/tileViews'
import { DAY, metrics } from './fixtures'

const BY_TRADE = [
  'trades',
  'win_rate',
  'win_rate_ci',
  'payoff_ratio',
  'profit_factor',
  'expectancy_trade',
  'sqn',
  'largest_win_trade',
  'largest_loss_trade',
  'streak_win_trades',
  'streak_loss_trades',
  'edge_ratio',
  'avg_holding_seconds',
  'runs_test_p',
  'cost_per_trade',
  'mc_max_drawdown_p50',
  'mc_max_drawdown_p95',
  'mc_loss_streak_p95',
]
const BY_FILL = ['charges', 'charges_by_component', 'cost_share_of_gross', 'slippage_measured', 'slippage_pct']
const EVERY = [...PERFORMANCE, ...RISK].flatMap((section) => section.lines).concat(EDGE, HEADLINE)
const LONGEST: TileLine = ['longest_drawdown', 'Longest drawdown', 'days']

function Tiles({ metrics: shown, basis = NO_BASIS, lines }: { metrics: Metrics; basis?: TileBasis; lines: readonly TileLine[] }) {
  return <TileGrid label="Tiles" views={metricTiles(lines, shown, basis)} />
}

function tile(name: string) {
  return within(screen.getByRole('group', { name }))
}

describe("a tile's basis", () => {
  it.each([
    ['profit_factor', 'Profit factor', 1.4897, '1.49'],
    ['payoff_ratio', 'Payoff ratio', 2.979, '2.98'],
  ])('reads %s as a plain number, never a percentage', (key, label, value, shown) => {
    const held = { ...metrics(0, 1), [key]: { value, n: 60, unit: 'ratio' } } as Metrics
    render(<Tiles metrics={held} lines={[[key, label, 'trades']]} />)
    expect(tile(label).getByText(shown).tagName).toBe('STRONG')
  })

  it('counts the sessions beside a view with no drawdown, the gap days left out', () => {
    const days = [
      { ...DAY, net_pnl_paise: 100 },
      { ...DAY, date: '2026-10-20', net_pnl_paise: 200 },
      { ...DAY, date: '2026-10-21', net_pnl_paise: null, status: 'axis_untrusted', kept: false },
    ]
    render(<Tiles metrics={metrics(0, 1)} lines={[LONGEST]} basis={{ capitalPaise: null, days, trials: null }} />)
    expect(tile('Longest drawdown').getByText('none')).toBeInTheDocument()
    expect(tile('Longest drawdown').getByText('2 days')).toBeInTheDocument()
  })

  it("shows the beta to the index as rupees for a 1% move, from the paise a day's P&L moves for the whole index", () => {
    const shown = { ...metrics(0, 1), beta_index: { value: -6997479.599546491, n: 48, unit: 'number' } }
    render(<Tiles metrics={shown} lines={[['beta_index', 'Beta to the index', 'days']]} />)
    expect(tile('Beta to the index').getByText('-₹699.75 per 1%')).toBeInTheDocument()
    expect(tile('Beta to the index').getByText('48 days')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'About Beta to the index' })).toHaveAccessibleDescription(
      "How much the daily P&L moved, in rupees, for each 1% of NIFTY's open to close.",
    )
  })

  it('counts each number in what the server counted it over', () => {
    const basis = { trades: BY_TRADE, fills: BY_FILL, 'days traded': ['win_days_share'], seconds: ['intraday_max_drawdown'], lots: ['net_pnl_per_lot'] }
    const named = { wins: ['avg_win'], losses: ['avg_loss'] }
    const drawn = new Set(['days_kept', 'longest_drawdown', 'family_trials'])
    const expected = new Map(Object.entries({ ...basis, ...named }).flatMap(([unit, keys]) => keys.map((key) => [key, unit])))
    for (const [key, , unit] of EVERY.filter(([each]) => !drawn.has(each))) {
      expect([key, unit]).toEqual([key, expected.get(key) ?? 'days'])
    }
  })
})

import type { Metric, Metrics } from '../../../src/api/types'
import { metrics } from '../fixtures'

export function paise(value: number | null, n = 141, extra: Partial<Metric> = {}): Metric {
  return { value, n, unit: 'paise', ...extra }
}

export function plain(value: number | null, n = 141): Metric {
  return { value, n, unit: 'number' }
}

export function keyed(value: Record<string, number | null>, n = 141) {
  return { value, n, unit: 'paise' } as unknown as Metric
}

export function straddle(extra: Record<string, unknown> = {}, labels: string[] = []): Metrics {
  return {
    ...metrics(5_453_213, 56, labels),
    days_total: { value: 141, n: 141, unit: 'count' },
    days_traded: { value: 56, n: 141, unit: 'count' },
    win_rate: { value: 38 / 56, n: 56, unit: 'ratio' },
    avg_win: paise(335_409.27, 38),
    avg_loss: paise(-405_128.25, 18),
    profit_factor: { value: 1.7478, n: 56, unit: 'ratio' },
    expectancy_trade: paise(97_379.35, 56),
    best_day: paise(3_282_228, 141, { date: '2026-07-14' }),
    worst_day: paise(-725_183, 141, { date: '2026-01-05' }),
    max_drawdown: paise(1_231_711, 141, {
      episode: { start: '2026-01-23', trough: '2026-02-24', recovery: '2026-03-23' },
    }),
    sharpe: plain(1.4483),
    calmar: plain(7.7745),
    min_trl: { value: 198.26, n: 141, unit: 'days' },
    streak_win_trades: { value: 9, n: 56, unit: 'count' },
    streak_loss_trades: { value: 3, n: 56, unit: 'count' },
    ...extra,
  } as unknown as Metrics
}

export const RANGE = { from: '2026-01-05', to: '2026-07-31' }
export const CAPITAL = 30_000_000

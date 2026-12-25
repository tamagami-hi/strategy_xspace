import { screen, within } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { resetCharts } from './plotting'
import { RUN } from './serveRun'
import { ANALYSIS, DONE, LISTED, REPORT, RUN_WITH, openAnalysis } from './statistics'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

function spread(value: number) {
  return { value, n: 70, ci: [value / 2, value * 2], method: 'Monte Carlo over the trade sequence', seed: '1', unit: 'paise' }
}

const OLD_REPORT = {
  ...REPORT,
  items: {
    ...REPORT.items,
    'montecarlo.resampled.max_drawdown': spread(530_700),
    'montecarlo.reshuffled.max_drawdown': spread(510_000),
    'montecarlo.reshuffled.loss_streak': { ...spread(6), unit: 'count' },
  },
}

describe("a report written before the worker left the reshuffled trades to the engine", () => {
  beforeEach(resetCharts)

  it('lists the resampled drawdown and never a second reshuffled one beside the engine', async () => {
    await openAnalysis({
      [`GET ${RUN}`]: RUN_WITH([LISTED]),
      [`GET ${ANALYSIS}`]: json({ ...DONE, figures: [], tables: [] }),
      [`GET ${ANALYSIS}/report`]: json(OLD_REPORT),
    })
    const table = within(await screen.findByRole('table', { name: 'Every figure' }))
    expect(await table.findByRole('cell', { name: 'Biggest fall, trades drawn again' })).toBeInTheDocument()
    expect(table.queryAllByRole('cell', { name: /reshuffled/ })).toEqual([])
    expect(table.getAllByRole('cell', { name: /^Biggest fall, trades/ }).map((cell) => cell.textContent)).toEqual([
      'Biggest fall, trades shuffled, the middle case',
      'Biggest fall, trades shuffled, 1 time in 20',
      'Biggest fall, trades drawn again',
    ])
  })
})

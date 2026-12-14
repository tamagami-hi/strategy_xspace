import { render } from '@testing-library/react'
import type { ReactNode } from 'react'
import { describe, expect, it } from 'vitest'
import type { Sweep, Trial } from '../../src/api/types/sweeps'
import type { Column } from '../../src/components/VirtualTable'
import { headlineColumns } from '../../src/pages/runs/runColumns'
import { metricsShown, trialColumns } from '../../src/pages/sweeps/TrialTable'
import { BROKERAGE_FLOOR } from '../../src/results/Tiles'
import { metrics } from './fixtures'

const SWEEP = { kind: 'grid', parameters: {}, objective: 'net_pnl' } as unknown as Sweep

function cellText<Row>(columns: Column<Row>[], key: string, row: Row) {
  const column = columns.find((each) => each.key === key)
  return render(<>{column?.cell(row) as ReactNode}</>).container.textContent
}

function trial(labels: string[]) {
  return { trial_index: 0, parameters: {}, metrics: metrics(-1041001, 7, labels), trades_counted: 'positions', run_id: 'r1' } as unknown as Trial
}

describe("a net P&L in a list names the brokerage it holds", () => {
  it("says excl. brokerage in a sweep's trials when the sweep charged none", () => {
    expect(cellText(trialColumns(SWEEP, metricsShown('net_pnl')), 'net_pnl', trial(['excl. brokerage']))).toBe(
      '-₹10,410.01 excl. brokerage, 7 days',
    )
  })

  it("says nothing more in a sweep's trials when brokerage was charged", () => {
    expect(cellText(trialColumns(SWEEP, metricsShown('net_pnl')), 'net_pnl', trial([]))).toBe('-₹10,410.01 7 days')
  })

  it('says the brokerage is a floor where no freeze quantity was in force', () => {
    const row = { metrics: metrics(-1041001, 7, [BROKERAGE_FLOOR]) }
    expect(cellText(headlineColumns(), 'net', row)).toBe('-₹10,410.01 with brokerage at least, 7 days')
    expect(cellText(trialColumns(SWEEP, metricsShown('net_pnl')), 'net_pnl', trial([BROKERAGE_FLOOR]))).toBe(
      '-₹10,410.01 with brokerage at least, 7 days',
    )
  })
})

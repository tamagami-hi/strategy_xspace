import { describe, expect, it } from 'vitest'
import type { Sweep } from '../../src/api/types/sweeps'
import type { Column } from '../../src/components/VirtualTable'
import { formatRupees } from '../../src/format/rupees'
import { metricsShown, trialColumns } from '../../src/pages/sweeps/TrialTable'
import { DAY_COLUMNS } from '../../src/results/DaysTab'
import { PINNED, tradeColumns } from '../../src/results/tradeColumns'

const MONO_REM_PER_CHARACTER = 0.6 * 0.8125
const CELL_PADDING_REM = 2 * 0.75
const SEVEN_FIGURES = formatRupees(-12_34_567_89)
const A_LONG_PARAMETER = '2026-11-03'

function fits(text: string) {
  return text.length * MONO_REM_PER_CHARACTER + CELL_PADDING_REM
}

function remOf<Row>(columns: Column<Row>[], key: string) {
  return columns.find((column) => column.key === key)?.rem ?? 0
}

describe('a column of money', () => {
  it.each(['net', 'gross', 'profit', 'loss'])("fits a seven-figure rupee value in the days' %s", (key) => {
    expect(remOf(DAY_COLUMNS, key)).toBeGreaterThanOrEqual(fits(SEVEN_FIGURES))
  })

  it.each(['net', 'gross', 'spread', 'mae', 'mfe'])("fits a seven-figure rupee value in the trades' %s", (key) => {
    expect(remOf(tradeColumns('run'), key)).toBeGreaterThanOrEqual(fits(SEVEN_FIGURES))
  })
})

describe("a sweep's parameter column", () => {
  it('fits a value as long as a date, whatever its name', () => {
    const sweep = { kind: 'grid', parameters: { k: [1, 2] }, objective: 'net_pnl' } as unknown as Sweep
    expect(remOf(trialColumns(sweep, metricsShown('net_pnl')), 'param-k')).toBeGreaterThanOrEqual(fits(A_LONG_PARAMETER))
  })
})

describe('the pinned columns of the trades', () => {
  it('come first, in the order PINNED names them, so each sits after the widths before it', () => {
    const keys = tradeColumns('run').map((column) => column.key)
    const pinned = tradeColumns('run').filter((column) => column.pinned).map((column) => column.key)
    expect(pinned).toEqual(PINNED)
    expect(keys.slice(0, pinned.length)).toEqual(pinned)
  })
})

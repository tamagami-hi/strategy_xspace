import { describe, expect, it } from 'vitest'
import type { Column } from '../../src/components/VirtualTable'
import { DAY_COLUMNS, dayColumns } from '../../src/results/DaysTab'
import { tradeColumns } from '../../src/results/tradeColumns'

const MONO_REM_PER_CHARACTER = 0.6 * 0.8125
const CELL_PADDING_REM = 2 * 0.75

function dteOf<Row>(columns: Column<Row>[]) {
  return columns.find((column) => column.key === 'dte')
}

describe("a run's DTE columns", () => {
  it('read Session DTE in the days and the trades of a session run', () => {
    expect(dteOf(dayColumns('session'))?.header).toBe('Session DTE')
    expect(dteOf(tradeColumns('run', false, 'session'))?.header).toBe('Session DTE')
  })

  it('read DTE for a calendar run and a reply that names no basis', () => {
    expect(dteOf(DAY_COLUMNS)?.header).toBe('DTE')
    expect(dteOf(dayColumns('calendar'))?.header).toBe('DTE')
    expect(dteOf(tradeColumns('run'))?.header).toBe('DTE')
  })

  it('fit their longer header', () => {
    const fits = 'Session DTE'.length * MONO_REM_PER_CHARACTER + CELL_PADDING_REM
    expect(dteOf(dayColumns('session'))?.rem ?? 0).toBeGreaterThanOrEqual(fits)
  })
})

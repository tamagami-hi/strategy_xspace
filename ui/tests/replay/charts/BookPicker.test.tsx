import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { LevelDef, ReplayLevels } from '../../../src/api/types/replay'
import { SPOT, drawn, lastClose, pane, watchedWithTheStraddle } from '../chartPage'
import { at, state } from '../fixtures'
import { resetCharts } from '../lightweightCharts'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const WHOLE_DAY = 'Strategy MTM, gross'
const CALL_BOOK = "Strategy MTM, gross, side 2's book"

function book(key: string, role: string, unit: LevelDef['unit'] = 'paise'): LevelDef {
  return { key, role, unit, chart: { type: 'strategy_mtm' }, label: key, condition: null, part: null, clock: 'step' }
}

const DEFS = [{ ...book('book:mtm', 'mtm'), clock: 'second' as const }, book('book:base', 'base'), book('book:stop', 'stop'), book('book:side', 'book_side', 'number')]

function levels(defs: LevelDef[]): ReplayLevels {
  const steps = [
    { ts: at(0), key: 'book:side', value: 0 },
    { ts: at(0), key: 'book:base', value: 0 },
    { ts: at(10), key: 'book:side', value: null },
    { ts: at(10), key: 'book:base', value: null },
    { ts: at(20), key: 'book:side', value: 1 },
    { ts: at(20), key: 'book:base', value: -89_050 },
    { ts: at(20), key: 'book:stop', value: -270_562.5 },
  ]
  return {
    from_start: true,
    defs,
    from_ts: at(0),
    after: [10, 10, 10],
    lines: { 'book:mtm': [0, -89_050, -89_050, -283_400] },
    steps: steps.filter((row) => defs.some((def) => def.key === row.key)),
    marks: [],
  }
}

async function onStrategyMtm(defs: LevelDef[]) {
  const watching = await watchedWithTheStraddle()
  watching.send(['levels', levels(defs)], ['state', state(30, { playing: false })])
  await drawn(SPOT)
  await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), screen.getByRole('option', { name: WHOLE_DAY }))
  await drawn(WHOLE_DAY)
}

describe("Strategy MTM with each side's own book", () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it("draws the whole day, or a side's book from 0 at its entry without the other side's loss", async () => {
    await onStrategyMtm(DEFS)
    expect(lastClose(WHOLE_DAY)).toBe(-2_834)
    await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Book' }), "Side 2's book")
    await waitFor(() => expect(lastClose(CALL_BOOK)).toBe(-1_943.5))
    expect(pane('1').getByRole('combobox', { name: 'Chart of' })).toHaveValue('strategy_mtm')
  })

  it('reads the change from the bar before in rupees alone', async () => {
    await onStrategyMtm(DEFS)
    await userEvent.click(pane('1').getByRole('button', { name: '5s' }))
    expect(await pane('1').findByText('-1,943.50')).toHaveAttribute('data-tone', 'loss')
  })

  it('offers no book when one book is shared', async () => {
    await onStrategyMtm(DEFS.filter((def) => def.key !== 'book:side'))
    expect(pane('1').queryByRole('combobox', { name: 'Book' })).toBeNull()
  })
})

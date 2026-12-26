import { renderHook } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { PictureAnswer, PivotLevels } from '../../src/api/types/whatif'
import { pivotNote, usePivotLines } from '../../src/whatif/pivots'
import { PICTURE } from './answers'

type Level = PivotLevels['levels'][number]

const HELD: readonly Level[] = [
  { name: 'S1', paise: 1_990_645, passed: true, reached_by: null },
  { name: 'low', paise: 1_990_285, passed: false, reached_by: 97 },
  { name: 'close', paise: 1_998_740, passed: null, reached_by: null },
  { name: 'central_lower', paise: 1_998_205, passed: false, reached_by: 1_204 },
  { name: 'P', paise: 1_998_380, passed: false, reached_by: 1_188 },
  { name: 'central_upper', paise: 1_998_560, passed: false, reached_by: 1_301 },
  { name: 'high', paise: 2_006_120, passed: false, reached_by: 803 },
  { name: 'R1', paise: 2_006_480, passed: false, reached_by: 764 },
]

function withPivots(pivots: PivotLevels | null, missing = {}): PictureAnswer {
  return { ...PICTURE, charts: PICTURE.charts.map((chart) => (chart.of === 'spot' ? { ...chart, pivots, missing } : chart)) }
}

function levels(held: readonly Level[]): PivotLevels {
  return { session: '2023-03-14', levels: held, missing: {} }
}

function lines(picture: PictureAnswer | null, { isShown = true, isJudged = false } = {}) {
  return renderHook(() => usePivotLines(picture, { isShown, isJudged })).result.current
}

const NAMES = [
  'S1, passed already',
  'Low of the day before',
  'Close of the day before',
  'Central range, lower end',
  'Pivot',
  'Central range, upper end',
  'High of the day before',
  'R1',
]
const NOT_HELD = withPivots(null, { pivots: 'day_before_not_held' })

describe('the pivot levels as lines of the chart of the index', () => {
  it('gives each level of the answer at its price, both ends of the central range among them', () => {
    const drawn = lines(withPivots(levels(HELD)))
    expect(drawn.map(({ paise }) => paise)).toEqual(HELD.map(({ paise }) => paise))
    expect(drawn.map(({ words }) => words)).toEqual(NAMES)
    expect(new Set(drawn.map(({ look }) => look))).toEqual(new Set(['pivot']))
    expect(new Set(drawn.map(({ id }) => id)).size).toBe(HELD.length)
  })

  it('finds no count before the paths have passed, not even one the answer holds', () => {
    const words = lines(withPivots(levels(HELD))).map((each) => each.words)
    expect(words.filter((each) => /\d{2,}|of 2,000/.test(each))).toEqual([])
  })

  it('gives the count of the answer once they have passed, and none at a level the index has passed', () => {
    expect(lines(withPivots(levels(HELD.map((each) => (each.name === 'S1' ? { ...each, reached_by: 2000 } : each)))), { isJudged: true }).map(({ words }) => words)).toEqual([
      'S1, passed already',
      'Low of the day before: 97 of 2,000 paths reach it',
      'Close of the day before',
      'Central range, lower end: 1,204 of 2,000 paths reach it',
      'Pivot: 1,188 of 2,000 paths reach it',
      'Central range, upper end: 1,301 of 2,000 paths reach it',
      'High of the day before: 803 of 2,000 paths reach it',
      'R1: 764 of 2,000 paths reach it',
    ])
  })

  it('leaves out a level whose price is unknown, and never draws it at 0', () => {
    expect(lines(withPivots(levels([{ name: 'P', paise: null, passed: null, reached_by: null }])))).toEqual([])
  })

  it('draws none where the day before is not held, and none without a picture', () => {
    expect(lines(NOT_HELD)).toEqual([])
    expect(lines(null)).toEqual([])
  })

  it('is empty with the switch off, leaves the picture as it was, and is one list while nothing changes', () => {
    const picture = withPivots(levels(HELD))
    const before = JSON.stringify(picture)
    const { result, rerender } = renderHook(({ isShown }) => usePivotLines(picture, { isShown, isJudged: false }), {
      initialProps: { isShown: true },
    })
    const first = result.current
    rerender({ isShown: true })
    expect(result.current).toBe(first)
    rerender({ isShown: false })
    expect(result.current).toEqual([])
    expect(JSON.stringify(picture)).toBe(before)
  })
})

describe('what is said of the levels, once, at their switch', () => {
  it('says that they are marks and no force, from which day they are, and why no count is there', () => {
    expect(pivotNote(withPivots(levels(HELD)), false)).toBe(
      'Marks from 14 March 2023 alone, and no force: no path knows a level. How many paths reach each is not shown: not tested yet.',
    )
  })

  it('says how the count is made once it is there', () => {
    expect(pivotNote(withPivots(levels(HELD)), true)).toBe(
      "Marks from 14 March 2023 alone, and no force: no path knows a level. How many paths reach each by the close is counted by the minutes' closes.",
    )
  })

  it('says why there are none', () => {
    expect(pivotNote(NOT_HELD, false)).toBe('No levels: the day before this one is not held.')
    expect(pivotNote(withPivots(null), false)).toBe('No levels came with this picture.')
    expect(pivotNote(null, false)).toBeNull()
  })
})

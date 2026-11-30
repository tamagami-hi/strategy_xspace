import { describe, expect, it } from 'vitest'
import type { LevelDef, ReplayLevels } from '../../src/api/types/replay'
import { EMPTY_BOOK, addLevels, cutBook, defOf, lineOf, stepsOf } from '../../src/replay/levelBook'

const T = 1_792_986_600_000
const S = 1_000

const STOP: LevelDef = {
  key: 'leg:0:stop',
  role: 'stop',
  unit: 'paise',
  chart: { type: 'leg', leg: 0 },
  label: 'ce_short stop',
  condition: null,
  part: null,
  clock: 'step',
}

function whole(over: Partial<ReplayLevels> = {}): ReplayLevels {
  return {
    from_start: true,
    defs: [STOP],
    from_ts: T,
    after: [1, 2],
    lines: { 'book:mtm': [null, -975, 5915] },
    steps: [{ ts: T + S, key: 'leg:0:stop', value: 13_140 }],
    marks: [],
    ...over,
  }
}

function later(over: Partial<ReplayLevels> = {}): ReplayLevels {
  return {
    from_start: false,
    from_ts: T + 4 * S,
    after: [1],
    lines: { 'book:mtm': [4875, 4876] },
    steps: [{ ts: T + 4 * S, key: 'leg:0:stop', value: 12_640 }],
    marks: [{ ts: T + 4 * S, kind: 'exit', index: 0 }],
    ...over,
  }
}

describe('the level book', () => {
  it('takes the whole record from a first event and appends what follows in order', () => {
    const book = addLevels(addLevels(EMPTY_BOOK, whole()), later())
    expect(book.seconds).toEqual([T, T + S, T + 3 * S, T + 4 * S, T + 5 * S])
    expect(lineOf(book, 'book:mtm')).toEqual([
      { ts: T + S, value: -975 },
      { ts: T + 3 * S, value: 5915 },
      { ts: T + 4 * S, value: 4875 },
      { ts: T + 5 * S, value: 4876 },
    ])
    expect(stepsOf(book, 'leg:0:stop').map((step) => step.value)).toEqual([13_140, 12_640])
    expect(book.marks).toEqual([{ ts: T + 4 * S, kind: 'exit', index: 0 }])
    expect(defOf(book, 'leg:0:stop')?.label).toBe('ce_short stop')
  })

  it('drops a second, a step or a mark it already holds', () => {
    const first = addLevels(EMPTY_BOOK, whole({ after: [1, 2, 1], lines: { 'book:mtm': [null, -975, 5915, 4875] } }))
    const again = addLevels(first, later())
    expect(again.seconds).toEqual([T, T + S, T + 3 * S, T + 4 * S, T + 5 * S])
    expect(again.lines['book:mtm']).toEqual([null, -975, 5915, 4875, 4876])
    const twice = addLevels(again, later({ from_ts: T + 5 * S, after: [], lines: { 'book:mtm': [4876] } }))
    expect(twice.seconds).toEqual(again.seconds)
    expect(twice.steps).toHaveLength(2)
    expect(twice.marks).toHaveLength(1)
    expect(addLevels(twice, later({ from_ts: null, after: [], lines: {}, steps: [], marks: [] }))).toBe(twice)
  })

  it('cuts its copy at the second a seek back rewound to', () => {
    const book = addLevels(addLevels(EMPTY_BOOK, whole()), later())
    const cut = cutBook(book, T + S)
    expect(cut.seconds).toEqual([T, T + S])
    expect(cut.lines['book:mtm']).toEqual([null, -975])
    expect(cut.steps).toEqual([{ ts: T + S, key: 'leg:0:stop', value: 13_140 }])
    expect(cut.marks).toEqual([])
    expect(cutBook(book, T + 9 * S)).toBe(book)
    const rewound = addLevels(book, later({ rewound_to_ts: T + S, from_ts: T + 2 * S, after: [], lines: { 'book:mtm': [77] }, steps: [], marks: [] }))
    expect(rewound.seconds).toEqual([T, T + S, T + 2 * S])
    expect(rewound.lines['book:mtm']).toEqual([null, -975, 77])
  })

  it('is replaced whole by a from_start event, as a reconnection or a restart sends', () => {
    const book = addLevels(addLevels(EMPTY_BOOK, whole()), later())
    const restarted = addLevels(book, whole({ rewound_to_ts: T + S, after: [1], lines: { 'book:mtm': [null, -975] } }))
    expect(restarted.seconds).toEqual([T, T + S])
    expect(restarted.steps).toHaveLength(1)
    expect(restarted.marks).toEqual([])
    expect(restarted.defs).toEqual([STOP])
  })
})

describe("the level book's sparse lines", () => {
  it('spreads a line sent only where it changed over the seconds of its event', () => {
    const book = addLevels(EMPTY_BOOK, whole({ changes: { 'exit:0:0:right:rung:0': [[1, 20_322]] } }))
    expect(book.lines['exit:0:0:right:rung:0']).toEqual([null, 20_322, null])
    const more = addLevels(book, later({ changes: { 'exit:0:0:right:rung:0': [[1, 20_400]] } }))
    expect(more.lines['exit:0:0:right:rung:0']).toEqual([null, 20_322, null, null, 20_400])
  })

  it('ignores a change sent for a second outside its event', () => {
    const book = addLevels(EMPTY_BOOK, whole({ changes: { 'exit:0:0:right:rung:0': [[1, 20_322], [3, 1], [-1, 2]] } }))
    expect(book.lines['exit:0:0:right:rung:0']).toEqual([null, 20_322, null])
  })
})
